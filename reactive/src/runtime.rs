use std::{
    any::{Any, TypeId},
    cmp::Reverse,
    collections::BinaryHeap,
    panic::{AssertUnwindSafe, catch_unwind},
};

use slotmap::{Key, KeyData, SlotMap};
use smallvec::SmallVec;

use crate::{
    EffectId, FlushError, Memo, ObserverPanic, ScopeId, Signal, Store,
    handles::{ObserverId, SignalId},
    scope::{Cleanup, ScopeSlot},
    util::live_list::push_live,
};

const MAX_FLUSH_PASSES: usize = 64;

/// Nothing reads an effect, so effects run once every memo of the pass has settled.
const EFFECT_HEIGHT: u32 = u32::MAX;

/// Structural effects run after the memos and before the other effects, outer scopes first.
const STRUCTURE_HEIGHT: u32 = 1 << 31;

type Compute = Box<dyn FnMut(&mut Runtime) -> bool>;

struct SignalSlot {
    value: Box<dyn Any>,
    subscribers: SmallVec<[ObserverId; 4]>,
    height: u32,
}

struct ObserverSlot {
    compute: Option<Compute>,
    sources: SmallVec<[SignalId; 4]>,
    output: Option<SignalId>,
    height: u32,
    scope: ScopeId,
    queued: bool,
    queued_for_next_pass: bool,
    quarantined: bool,
}

/// What a flush did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FlushStats {
    /// Observers run.
    pub observers_run: usize,
    /// Passes needed, counting writes made by effects as new passes.
    pub passes: usize,
}

/// Owns every reactive value, observer and scope.
pub struct Runtime {
    signals: SlotMap<SignalId, SignalSlot>,
    observers: SlotMap<ObserverId, ObserverSlot>,
    scopes: SlotMap<ScopeId, ScopeSlot>,
    root: ScopeId,
    current_scope: ScopeId,
    tracking: Option<SmallVec<[SignalId; 4]>>,
    running: SmallVec<[ObserverId; 4]>,
    dirty: BinaryHeap<Reverse<(u32, u64)>>,
    next_pass: Vec<ObserverId>,
    flushing: bool,
    panics: Vec<ObserverPanic>,
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}

fn observer_key(id: ObserverId) -> u64 {
    id.data().as_ffi()
}

fn observer_from_key(key: u64) -> ObserverId {
    ObserverId::from(KeyData::from_ffi(key))
}

impl Runtime {
    /// Creates a runtime with an empty root scope.
    pub fn new() -> Self {
        let mut scopes = SlotMap::with_key();
        let root = scopes.insert(ScopeSlot::default());
        Self {
            signals: SlotMap::with_key(),
            observers: SlotMap::with_key(),
            scopes,
            root,
            current_scope: root,
            tracking: None,
            running: SmallVec::new(),
            dirty: BinaryHeap::new(),
            next_pass: Vec::new(),
            flushing: false,
            panics: Vec::new(),
        }
    }

    /// The scope that lives as long as the runtime.
    pub fn root_scope(&self) -> ScopeId {
        self.root
    }

    /// The scope new nodes are created in.
    pub fn current_scope(&self) -> ScopeId {
        self.current_scope
    }

    /// Creates a child of the current scope.
    pub fn create_scope(&mut self) -> ScopeId {
        let parent = self.current_scope;
        self.create_child_scope(parent)
    }

    /// Creates a child of `parent`.
    pub fn create_child_scope(&mut self, parent: ScopeId) -> ScopeId {
        let child = self.scopes.insert(ScopeSlot {
            parent: Some(parent),
            ..ScopeSlot::default()
        });
        if let Some(slot) = self.scopes.get_mut(parent) {
            let mut children = std::mem::take(&mut slot.children);
            push_live(&mut children, child, |id| self.scopes.contains_key(id));
            if let Some(slot) = self.scopes.get_mut(parent) {
                slot.children = children;
            }
        }
        child
    }

    /// Makes `scope` current and returns the previous one; pair with another call to restore it.
    pub fn set_current_scope(&mut self, scope: ScopeId) -> ScopeId {
        std::mem::replace(&mut self.current_scope, scope)
    }

    /// Runs `build` with `scope` as the current scope.
    pub fn with_scope<R>(&mut self, scope: ScopeId, build: impl FnOnce(&mut Self) -> R) -> R {
        let previous = std::mem::replace(&mut self.current_scope, scope);
        let result = build(self);
        self.current_scope = previous;
        result
    }

    /// Whether `scope` has not been disposed.
    pub fn is_scope_alive(&self, scope: ScopeId) -> bool {
        self.scopes.contains_key(scope)
    }

    /// The parent of `scope`, if any.
    pub fn parent_scope(&self, scope: ScopeId) -> Option<ScopeId> {
        self.scopes.get(scope).and_then(|slot| slot.parent)
    }

    /// Frees `scope`, its children and everything created in them, running cleanups.
    pub fn dispose_scope(&mut self, scope: ScopeId) {
        if scope == self.root {
            return;
        }
        let Some(slot) = self.scopes.remove(scope) else {
            return;
        };
        for child in slot.children {
            self.dispose_scope(child);
        }
        for cleanup in slot.cleanups.into_iter().rev() {
            cleanup(self);
        }
        for observer in slot.observers {
            self.remove_observer(observer);
        }
        for signal in slot.signals {
            self.signals.remove(signal);
        }
    }

    /// Runs `cleanup` when the current scope is disposed.
    pub fn on_cleanup(&mut self, cleanup: impl FnOnce(&mut Self) + 'static) {
        let boxed: Cleanup = Box::new(cleanup);
        if let Some(scope) = self.scopes.get_mut(self.current_scope) {
            scope.cleanups.push(boxed);
        }
    }

    /// Creates a signal in the current scope.
    pub fn signal<T: 'static>(&mut self, value: T) -> Signal<T> {
        Signal::from_id(self.insert_value(Box::new(value), 0))
    }

    /// Creates untracked storage in the current scope.
    pub fn store<T: 'static>(&mut self, value: T) -> Store<T> {
        Store::from_id(self.insert_value(Box::new(value), 0))
    }

    /// Creates a memo and computes it once, now.
    pub fn memo<T: PartialEq + 'static>(
        &mut self,
        mut compute: impl FnMut(&mut Self) -> T + 'static,
    ) -> Memo<T> {
        let output = self.insert_value(Box::new(()), 0);
        let wrapped: Compute = Box::new(move |runtime: &mut Runtime| {
            let value = compute(runtime);
            let Some(slot) = runtime.signals.get_mut(output) else {
                return false;
            };
            match slot.value.downcast_mut::<T>() {
                Some(current) if *current == value => false,
                Some(current) => {
                    *current = value;
                    true
                }
                None => {
                    slot.value = Box::new(value);
                    true
                }
            }
        });
        let observer = self.insert_observer(wrapped, Some(output), 1);
        self.run_observer(observer);
        Memo::from_id(output)
    }

    /// Creates an effect and runs it once, now.
    pub fn effect(&mut self, run: impl FnMut(&mut Self) + 'static) -> EffectId {
        self.effect_at(EFFECT_HEIGHT, run)
    }

    /// Creates an effect that decides which scopes stay mounted, and runs it once, now. Later it
    /// runs before the other effects, and the flush pauses after it: the caller then disposes the
    /// scopes it gave up before any effect inside them runs on state they were not built for.
    pub fn structural_effect(&mut self, run: impl FnMut(&mut Self) + 'static) -> EffectId {
        let scopes = std::iter::successors(Some(self.current_scope), |id| self.parent_scope(*id));
        self.effect_at(STRUCTURE_HEIGHT + scopes.count() as u32, run)
    }

    fn effect_at(&mut self, height: u32, mut run: impl FnMut(&mut Self) + 'static) -> EffectId {
        let observer = self.insert_observer(
            Box::new(move |runtime: &mut Runtime| {
                run(runtime);
                false
            }),
            None,
            height,
        );
        self.run_observer(observer);
        EffectId(observer)
    }

    /// Stops an effect before its scope ends.
    pub fn dispose_effect(&mut self, effect: EffectId) {
        self.remove_observer(effect.0);
    }

    /// Runs `read` without subscribing the running observer to anything it reads.
    pub fn untrack<R>(&mut self, read: impl FnOnce(&mut Self) -> R) -> R {
        let saved = self.tracking.take();
        let result = read(self);
        self.tracking = saved;
        result
    }

    /// Lends two signals at once.
    pub fn with2<A: 'static, B: 'static, R>(
        &mut self,
        first: Signal<A>,
        second: Signal<B>,
        read: impl FnOnce(&A, &B) -> R,
    ) -> R {
        self.track(first.id);
        self.track(second.id);
        match (self.value::<A>(first.id), self.value::<B>(second.id)) {
            (Some(first), Some(second)) => read(first, second),
            _ => panic!("with2 on a disposed signal"),
        }
    }

    /// Provides `value` to the current scope and its descendants.
    pub fn provide<T: 'static>(&mut self, value: T) -> Signal<T> {
        let signal = self.signal(value);
        if let Some(scope) = self.scopes.get_mut(self.current_scope) {
            scope.environment.push((TypeId::of::<T>(), signal.id));
        }
        signal
    }

    /// The nearest value of type `T` provided by the current scope or an ancestor.
    pub fn environment<T: 'static>(&self) -> Option<Signal<T>> {
        let wanted = TypeId::of::<T>();
        let mut scope = Some(self.current_scope);
        while let Some(id) = scope {
            let slot = self.scopes.get(id)?;
            if let Some((_, signal)) = slot.environment.iter().find(|(kind, _)| *kind == wanted) {
                return Some(Signal::from_id(*signal));
            }
            scope = slot.parent;
        }
        None
    }

    /// Makes `scope` catch panics from observers inside it.
    pub fn set_error_boundary(
        &mut self,
        scope: ScopeId,
        handler: impl FnMut(&mut Self, &ObserverPanic) + 'static,
    ) {
        if let Some(slot) = self.scopes.get_mut(scope) {
            slot.error_handler = Some(Box::new(handler));
        }
    }

    /// Panics no error boundary handled since the last call.
    pub fn take_panics(&mut self) -> Vec<ObserverPanic> {
        std::mem::take(&mut self.panics)
    }

    /// Whether any observer waits to run.
    pub fn has_pending(&self) -> bool {
        !self.dirty.is_empty() || !self.next_pass.is_empty()
    }

    /// Forgets every waiting observer, to break a cycle; each runs again after the next write to
    /// something it reads.
    pub fn drop_pending(&mut self) {
        self.dirty.clear();
        self.next_pass.clear();
        for observer in self.observers.values_mut() {
            observer.queued = false;
            observer.queued_for_next_pass = false;
        }
    }

    /// Number of live signals, memos and stores.
    pub fn signal_count(&self) -> usize {
        self.signals.len()
    }

    /// Number of live effects and memos.
    pub fn observer_count(&self) -> usize {
        self.observers.len()
    }

    /// Number of live scopes, including the root.
    pub fn scope_count(&self) -> usize {
        self.scopes.len()
    }

    /// Runs dirty observers until everything is consistent, or until the structural effects of one
    /// scope depth have run and others still wait ([`has_pending`](Self::has_pending)).
    pub fn flush(&mut self) -> Result<FlushStats, FlushError> {
        if self.flushing {
            return Ok(FlushStats::default());
        }
        self.flushing = true;
        let mut stats = FlushStats::default();
        let result = 'passes: loop {
            let pending = std::mem::take(&mut self.next_pass);
            for observer in pending {
                if let Some(slot) = self.observers.get_mut(observer) {
                    slot.queued_for_next_pass = false;
                }
                self.enqueue(observer);
            }
            if self.dirty.is_empty() {
                break Ok(stats);
            }
            stats.passes += 1;
            if stats.passes > MAX_FLUSH_PASSES {
                self.drop_pending();
                break Err(FlushError::Cycle {
                    passes: MAX_FLUSH_PASSES,
                });
            }
            while let Some(observer) = self.pop_dirty(EFFECT_HEIGHT) {
                stats.observers_run += 1;
                let height = self.observers.get(observer).map_or(0, |slot| slot.height);
                self.run_dirty(observer);
                let is_structural = (STRUCTURE_HEIGHT..EFFECT_HEIGHT).contains(&height);
                let next = self.dirty.peek().map(|Reverse((height, _))| *height);
                if is_structural && next.is_some_and(|next| next != height) {
                    break 'passes Ok(stats);
                }
            }
        };
        self.flushing = false;
        result
    }

    /// Takes the lowest dirty observer, if it is no higher than `limit`.
    fn pop_dirty(&mut self, limit: u32) -> Option<ObserverId> {
        while let Some(&Reverse((height, key))) = self.dirty.peek() {
            if height > limit {
                return None;
            }
            self.dirty.pop();
            let observer = observer_from_key(key);
            let Some(slot) = self.observers.get_mut(observer) else {
                continue;
            };
            if slot.height > height {
                self.dirty.push(Reverse((slot.height, key)));
                continue;
            }
            slot.queued = false;
            return Some(observer);
        }
        None
    }

    fn run_dirty(&mut self, observer: ObserverId) {
        if self.run_observer(observer)
            && let Some(output) = self.observers.get(observer).and_then(|slot| slot.output)
        {
            self.notify(output, true);
        }
    }

    /// Runs the dirty memos `signal` may derive from, so nothing reads a stale memo.
    fn settle(&mut self, signal: SignalId) {
        let height = self.signals.get(signal).map_or(0, |slot| slot.height);
        if !matches!(self.dirty.peek(), Some(Reverse((lowest, _))) if *lowest <= height) {
            return;
        }
        for reader in self.running.clone() {
            self.lift(reader, height + 1);
        }
        while let Some(observer) = self.pop_dirty(height) {
            self.run_dirty(observer);
        }
    }

    pub(crate) fn track(&mut self, signal: SignalId) {
        self.settle(signal);
        if let Some(sources) = self.tracking.as_mut()
            && !sources.contains(&signal)
        {
            sources.push(signal);
        }
    }

    pub(crate) fn value<T: 'static>(&self, signal: SignalId) -> Option<&T> {
        self.signals.get(signal)?.value.downcast_ref::<T>()
    }

    pub(crate) fn value_mut<T: 'static>(&mut self, signal: SignalId) -> Option<&mut T> {
        self.signals.get_mut(signal)?.value.downcast_mut::<T>()
    }

    pub(crate) fn update_value<T: 'static>(
        &mut self,
        signal: SignalId,
        change: impl FnOnce(&mut T),
    ) -> bool {
        let Some(value) = self.value_mut::<T>(signal) else {
            return false;
        };
        change(value);
        self.notify(signal, false);
        true
    }

    pub(crate) fn update_from<T: 'static, S: 'static>(
        &mut self,
        target: SignalId,
        source: SignalId,
        change: impl FnOnce(&mut T, &S),
    ) -> bool {
        if target == source {
            return false;
        }
        let Some([target_slot, source_slot]) = self.signals.get_disjoint_mut([target, source])
        else {
            return false;
        };
        let (Some(target_value), Some(source_value)) = (
            target_slot.value.downcast_mut::<T>(),
            source_slot.value.downcast_ref::<S>(),
        ) else {
            return false;
        };
        change(target_value, source_value);
        self.notify(target, false);
        true
    }

    pub(crate) fn dead_handle_message(&self, signal: SignalId) -> String {
        format!(
            "CUI0001: reactive handle {signal:?} was used after its scope was disposed; \
             use try_get/try_set for values that may outlive their component"
        )
    }

    fn insert_value(&mut self, value: Box<dyn Any>, height: u32) -> SignalId {
        let scope = self.current_scope;
        let id = self.signals.insert(SignalSlot {
            value,
            subscribers: SmallVec::new(),
            height,
        });
        if let Some(slot) = self.scopes.get_mut(scope) {
            slot.signals.push(id);
        }
        id
    }

    fn insert_observer(
        &mut self,
        compute: Compute,
        output: Option<SignalId>,
        height: u32,
    ) -> ObserverId {
        let scope = self.current_scope;
        let id = self.observers.insert(ObserverSlot {
            compute: Some(compute),
            sources: SmallVec::new(),
            output,
            height,
            scope,
            queued: false,
            queued_for_next_pass: false,
            quarantined: false,
        });
        if let Some(slot) = self.scopes.get_mut(scope) {
            slot.observers.push(id);
        }
        id
    }

    fn enqueue(&mut self, observer: ObserverId) {
        let Some(slot) = self.observers.get_mut(observer) else {
            return;
        };
        if slot.queued || slot.quarantined {
            return;
        }
        slot.queued = true;
        self.dirty
            .push(Reverse((slot.height, observer_key(observer))));
    }

    fn notify(&mut self, signal: SignalId, from_memo: bool) {
        let Some(slot) = self.signals.get(signal) else {
            return;
        };
        let subscribers = slot.subscribers.clone();
        let from_running_effect = !self.running.is_empty() && !from_memo;
        for observer in subscribers {
            if from_running_effect {
                if let Some(slot) = self.observers.get_mut(observer)
                    && !std::mem::replace(&mut slot.queued_for_next_pass, true)
                {
                    self.next_pass.push(observer);
                }
            } else {
                self.enqueue(observer);
            }
        }
    }

    /// Runs one observer with tracking; returns whether its output changed.
    fn run_observer(&mut self, observer: ObserverId) -> bool {
        let Some(slot) = self.observers.get_mut(observer) else {
            return false;
        };
        if slot.quarantined {
            return false;
        }
        let Some(mut compute) = slot.compute.take() else {
            return false;
        };
        let scope = slot.scope;
        let saved_tracking = self.tracking.replace(SmallVec::new());
        self.running.push(observer);
        let saved_scope = std::mem::replace(&mut self.current_scope, scope);

        let outcome = catch_unwind(AssertUnwindSafe(|| compute(self)));

        self.current_scope = saved_scope;
        self.running.pop();
        let sources = std::mem::replace(&mut self.tracking, saved_tracking).unwrap_or_default();

        let Some(slot) = self.observers.get_mut(observer) else {
            return false;
        };
        slot.compute = Some(compute);
        match outcome {
            Ok(changed) => {
                self.resubscribe(observer, sources);
                changed
            }
            Err(payload) => {
                slot.quarantined = true;
                let message = payload
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_owned())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "non-string panic payload".to_owned());
                self.report_panic(ObserverPanic { scope, message });
                false
            }
        }
    }

    fn resubscribe(&mut self, observer: ObserverId, sources: SmallVec<[SignalId; 4]>) {
        let previous = self
            .observers
            .get_mut(observer)
            .map(|slot| std::mem::take(&mut slot.sources))
            .unwrap_or_default();
        for old in previous.iter().filter(|old| !sources.contains(old)) {
            if let Some(slot) = self.signals.get_mut(*old) {
                slot.subscribers
                    .retain(|subscriber| *subscriber != observer);
            }
        }
        let mut height = 1;
        for source in &sources {
            if let Some(slot) = self.signals.get_mut(*source) {
                if !previous.contains(source) {
                    push_live(&mut slot.subscribers, observer, |id| {
                        self.observers.contains_key(id)
                    });
                }
                height = height.max(slot.height + 1);
            }
        }
        let Some(slot) = self.observers.get_mut(observer) else {
            return;
        };
        slot.sources = sources;
        if let Some(output) = slot.output {
            slot.height = height;
            self.move_output(output, height);
        }
    }

    /// Moves a running memo up to `height`, so nothing that reads it runs before it is done.
    fn lift(&mut self, observer: ObserverId, height: u32) {
        if let Some(slot) = self.observers.get_mut(observer)
            && let Some(output) = slot.output
            && slot.height < height
        {
            slot.height = height;
            self.move_output(output, height);
        }
    }

    /// Puts a memo's output at `height` and lifts every memo that reads it above that.
    fn move_output(&mut self, output: SignalId, height: u32) {
        let mut moved = vec![(output, height)];
        while let Some((output, height)) = moved.pop() {
            let Some(slot) = self.signals.get_mut(output) else {
                continue;
            };
            let previous = std::mem::replace(&mut slot.height, height);
            let deepest_possible = self.observers.len() as u32;
            if height <= previous || height > deepest_possible {
                continue;
            }
            for reader in &slot.subscribers {
                if let Some(reader) = self.observers.get_mut(*reader)
                    && let Some(output) = reader.output
                    && reader.height <= height
                {
                    reader.height = height + 1;
                    moved.push((output, height + 1));
                }
            }
        }
    }

    fn remove_observer(&mut self, observer: ObserverId) {
        let Some(slot) = self.observers.remove(observer) else {
            return;
        };
        if let Some(scope) = self.scopes.get_mut(slot.scope) {
            scope.observers.retain(|id| *id != observer);
        }
    }

    fn report_panic(&mut self, panic: ObserverPanic) {
        let mut scope = Some(panic.scope);
        while let Some(id) = scope {
            let Some(slot) = self.scopes.get_mut(id) else {
                break;
            };
            if let Some(mut handler) = slot.error_handler.take() {
                handler(self, &panic);
                if let Some(slot) = self.scopes.get_mut(id) {
                    slot.error_handler.get_or_insert(handler);
                }
                return;
            }
            scope = slot.parent;
        }
        self.panics.push(panic);
    }
}

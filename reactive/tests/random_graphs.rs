//! A randomized graph checked against a model that recomputes everything from the base signals.
//!
//! After every flush each live memo and effect must hold what the model computes, an effect that
//! only reads must have run once and on settled inputs, and disposing every scope must free every
//! node.

use std::ops::Range;

use reactive::{Memo, Runtime, ScopeId, Signal, Store};

/// Enough to reach the rare graphs in which memos move while others read them.
const GRAPHS: u64 = 600;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

#[derive(Clone, Copy)]
enum Handle {
    Signal(Signal<i64>),
    Memo(Memo<i64>),
}

impl Handle {
    fn get(self, runtime: &mut Runtime) -> i64 {
        match self {
            Self::Signal(signal) => signal.get(runtime),
            Self::Memo(memo) => memo.get(runtime),
        }
    }
}

/// `if condition is even { sum(even) } else { sum(odd) }`, kept in a small range so memos often
/// stay equal.
#[derive(Clone)]
struct Formula {
    condition: usize,
    even: Vec<usize>,
    odd: Vec<usize>,
}

fn evaluate(formula: &Formula, mut value_of: impl FnMut(usize) -> i64) -> i64 {
    let (terms, offset) = if value_of(formula.condition) % 2 == 0 {
        (&formula.even, 0)
    } else {
        (&formula.odd, 1)
    };
    let sum: i64 = terms.iter().map(|term| value_of(*term)).sum();
    (sum + offset).rem_euclid(5)
}

enum Kind {
    Base(i64),
    Memo(Formula),
    /// Logs what it computes and may copy it into the signal it is read through.
    Effect(Formula, Store<Vec<i64>>),
}

struct Node {
    scope: usize,
    kind: Kind,
    handle: Option<Handle>,
}

struct Scope {
    id: ScopeId,
    parent: Option<usize>,
    alive: bool,
}

struct World {
    runtime: Runtime,
    random: Random,
    nodes: Vec<Node>,
    scopes: Vec<Scope>,
    effects_write: bool,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
struct Findings {
    stale: usize,
    glitches: usize,
    reruns: usize,
}

impl World {
    fn new(seed: u64, effects_write: bool) -> Self {
        let runtime = Runtime::new();
        let root = Scope {
            id: runtime.root_scope(),
            parent: None,
            alive: true,
        };
        Self {
            runtime,
            random: Random(seed),
            nodes: Vec::new(),
            scopes: vec![root],
            effects_write,
        }
    }

    fn encloses(&self, outer: usize, inner: usize) -> bool {
        std::iter::successors(Some(inner), |scope| self.scopes[*scope].parent)
            .any(|scope| scope == outer)
    }

    fn live_scope(&mut self) -> usize {
        let live: Vec<usize> = (0..self.scopes.len())
            .filter(|scope| self.scopes[*scope].alive)
            .collect();
        live[self.random.below(live.len())]
    }

    fn formula(&mut self, scope: usize) -> Option<Formula> {
        let readable: Vec<usize> = (0..self.nodes.len())
            .filter(|node| self.nodes[*node].handle.is_some())
            .filter(|node| self.encloses(self.nodes[*node].scope, scope))
            .collect();
        if readable.is_empty() {
            return None;
        }
        let mut pick = |count: usize| {
            (0..count)
                .map(|_| readable[self.random.below(readable.len())])
                .collect::<Vec<_>>()
        };
        Some(Formula {
            condition: pick(1)[0],
            even: pick(2),
            odd: pick(1),
        })
    }

    fn handles(&self, formula: &Formula) -> Vec<Option<Handle>> {
        let last = formula
            .even
            .iter()
            .chain(&formula.odd)
            .chain([&formula.condition])
            .max();
        self.nodes[..=last.copied().unwrap_or(0)]
            .iter()
            .map(|node| node.handle)
            .collect()
    }

    fn add_base(&mut self, scope: usize) {
        let value = self.random.below(10) as i64;
        let id = self.scopes[scope].id;
        let signal = self.runtime.with_scope(id, |runtime| runtime.signal(value));
        self.nodes.push(Node {
            scope,
            kind: Kind::Base(value),
            handle: Some(Handle::Signal(signal)),
        });
    }

    fn add_memo(&mut self, scope: usize) {
        let Some(formula) = self.formula(scope) else {
            return;
        };
        let handles = self.handles(&formula);
        let compute = formula.clone();
        let id = self.scopes[scope].id;
        let memo = self.runtime.with_scope(id, |runtime| {
            runtime.memo(move |runtime| {
                evaluate(&compute, |node| {
                    handles[node].map_or(0, |handle| handle.get(runtime))
                })
            })
        });
        self.nodes.push(Node {
            scope,
            kind: Kind::Memo(formula),
            handle: Some(Handle::Memo(memo)),
        });
    }

    fn add_effect(&mut self, scope: usize) {
        let Some(formula) = self.formula(scope) else {
            return;
        };
        let handles = self.handles(&formula);
        let compute = formula.clone();
        let writes = self.effects_write;
        let id = self.scopes[scope].id;
        let (log, mirror) = self.runtime.with_scope(id, |runtime| {
            let log = runtime.store(Vec::new());
            let mirror = runtime.signal(-1_i64);
            runtime.effect(move |runtime| {
                let value = evaluate(&compute, |node| {
                    handles[node].map_or(0, |handle| handle.get(runtime))
                });
                log.update(runtime, |log| log.push(value));
                if writes {
                    mirror.set(runtime, value);
                }
            });
            (log, mirror)
        });
        self.nodes.push(Node {
            scope,
            kind: Kind::Effect(formula, log),
            handle: writes.then_some(Handle::Signal(mirror)),
        });
    }

    fn write(&mut self) {
        let bases: Vec<usize> = (0..self.nodes.len())
            .filter(|node| matches!(self.nodes[*node].kind, Kind::Base(_)))
            .filter(|node| self.scopes[self.nodes[*node].scope].alive)
            .collect();
        if bases.is_empty() {
            return;
        }
        let node = bases[self.random.below(bases.len())];
        let value = self.random.below(10) as i64;
        if let Some(Handle::Signal(signal)) = self.nodes[node].handle {
            signal.set(&mut self.runtime, value);
            self.nodes[node].kind = Kind::Base(value);
        }
    }

    fn dispose(&mut self) {
        let doomed = self.live_scope();
        if doomed == 0 {
            return;
        }
        self.runtime.dispose_scope(self.scopes[doomed].id);
        for scope in 0..self.scopes.len() {
            if self.encloses(doomed, scope) {
                self.scopes[scope].alive = false;
            }
        }
    }

    fn model(&self) -> Vec<i64> {
        let mut values = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let value = match &node.kind {
                Kind::Base(value) => *value,
                Kind::Memo(formula) | Kind::Effect(formula, _) => {
                    evaluate(formula, |source| values[source])
                }
            };
            values.push(value);
        }
        values
    }

    fn clear_logs(&mut self) {
        for node in &self.nodes {
            if let Kind::Effect(_, log) = &node.kind {
                log.try_update(&mut self.runtime, Vec::clear);
            }
        }
    }

    fn flush_and_check(&mut self, last_seen: &mut Vec<Option<i64>>) -> Findings {
        self.clear_logs();
        assert!(self.runtime.flush().is_ok(), "the graph has no cycles");
        let expected = self.model();
        last_seen.resize(self.nodes.len(), None);
        let mut findings = Findings::default();
        for (index, node) in self.nodes.iter().enumerate() {
            if !self.scopes[node.scope].alive {
                continue;
            }
            match &node.kind {
                Kind::Base(_) => {}
                Kind::Memo(_) => {
                    let actual = node.handle.map(|handle| handle.get(&mut self.runtime));
                    findings.stale += usize::from(actual != Some(expected[index]));
                }
                Kind::Effect(_, log) => {
                    let runs = log.with(&self.runtime, Clone::clone);
                    if let Some(last) = runs.last() {
                        last_seen[index] = Some(*last);
                    }
                    findings.reruns += runs.len().saturating_sub(1);
                    findings.glitches += runs
                        .iter()
                        .filter(|value| **value != expected[index])
                        .count();
                    if let Some(last) = last_seen[index] {
                        findings.stale += usize::from(last != expected[index]);
                    }
                }
            }
        }
        findings
    }
}

fn explore(seed: u64, effects_write: bool) -> Findings {
    let mut world = World::new(seed, effects_write);
    let mut total = Findings::default();
    let mut last_seen = Vec::new();
    for _ in 0..3 {
        world.add_base(0);
    }
    let empty_counts = {
        let runtime = Runtime::new();
        (
            runtime.signal_count(),
            runtime.observer_count(),
            runtime.scope_count(),
        )
    };
    for _ in 0..120 {
        match world.random.below(100) {
            0..8 => {
                let parent = world.live_scope();
                let id = world.scopes[parent].id;
                let id = world.runtime.create_child_scope(id);
                world.scopes.push(Scope {
                    id,
                    parent: Some(parent),
                    alive: true,
                });
            }
            8..14 => {
                let scope = world.live_scope();
                world.add_base(scope);
            }
            14..34 => {
                let scope = world.live_scope();
                world.add_memo(scope);
            }
            34..44 => {
                let scope = world.live_scope();
                world.add_effect(scope);
            }
            44..47 => world.dispose(),
            47..75 => world.write(),
            _ => {
                if world.random.chance(50) {
                    world.write();
                }
                let found = world.flush_and_check(&mut last_seen);
                total.stale += found.stale;
                total.glitches += found.glitches;
                total.reruns += found.reruns;
            }
        }
    }
    for scope in 1..world.scopes.len() {
        world.runtime.dispose_scope(world.scopes[scope].id);
    }
    let root_nodes = world.nodes.iter().filter(|node| node.scope == 0);
    let (mut signals, mut observers) = (0, 0);
    for node in root_nodes {
        match node.kind {
            Kind::Base(_) => signals += 1,
            Kind::Memo(_) => {
                signals += 1;
                observers += 1;
            }
            Kind::Effect(..) => {
                signals += 2;
                observers += 1;
            }
        }
    }
    assert_eq!(
        world.runtime.signal_count(),
        empty_counts.0 + signals,
        "leaked signals, seed {seed}"
    );
    assert_eq!(
        world.runtime.observer_count(),
        empty_counts.1 + observers,
        "leaked observers, seed {seed}"
    );
    assert_eq!(
        world.runtime.scope_count(),
        empty_counts.2,
        "leaked scopes, seed {seed}"
    );
    total
}

fn assert_graphs_match_the_model(seeds: Range<u64>) {
    for seed in seeds {
        let found = explore(seed, false);
        assert_eq!(found, Findings::default(), "effects that read, seed {seed}");
        let found = explore(seed, true);
        assert_eq!(found.stale, 0, "effects that write, seed {seed}");
    }
}

#[test]
fn random_graphs_settle_on_the_values_of_the_model() {
    assert_graphs_match_the_model(0..GRAPHS);
}

#[test]
#[ignore = "takes long; run it by hand after a change to the flush"]
fn many_random_graphs_settle_on_the_values_of_the_model() {
    for start in [0, 1 << 20, 1 << 40, 1 << 60] {
        assert_graphs_match_the_model(start..start + 10_000);
    }
}

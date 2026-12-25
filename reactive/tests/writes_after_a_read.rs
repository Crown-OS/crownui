//! An observer that holds an outdated value runs again, also when it read the signal for the
//! first time in the same run.

use reactive::{Runtime, Signal, Store};

fn read_and_log(runtime: &mut Runtime, signal: Signal<bool>, seen: Store<Vec<bool>>) -> bool {
    let value = signal.get(runtime);
    seen.update(runtime, |seen| seen.push(value));
    value
}

#[test]
fn an_effect_that_writes_a_signal_it_just_started_reading_runs_again() {
    let mut runtime = Runtime::new();
    let ready = runtime.signal(false);
    let seen = runtime.store(Vec::new());
    runtime.effect(move |rt| {
        if !read_and_log(rt, ready, seen) {
            ready.set(rt, true);
        }
    });
    assert_eq!(runtime.flush().map(|stats| stats.passes), Ok(1));
    assert_eq!(seen.with(&runtime, Clone::clone), vec![false, true]);
}

#[test]
fn an_effect_that_writes_a_signal_it_reads_in_a_new_branch_runs_again() {
    let mut runtime = Runtime::new();
    let is_open = runtime.signal(false);
    let ready = runtime.signal(false);
    let seen = runtime.store(Vec::new());
    runtime.effect(move |rt| {
        if is_open.get(rt) && !read_and_log(rt, ready, seen) {
            ready.set(rt, true);
        }
    });
    is_open.set(&mut runtime, true);
    assert_eq!(runtime.flush().map(|stats| stats.passes), Ok(2));
    assert_eq!(seen.with(&runtime, Clone::clone), vec![false, true]);
}

#[test]
fn a_write_inside_untrack_reaches_the_effect_that_read_the_signal_before() {
    let mut runtime = Runtime::new();
    let ready = runtime.signal(false);
    let seen = runtime.store(Vec::new());
    runtime.effect(move |rt| {
        read_and_log(rt, ready, seen);
        rt.untrack(|rt| {
            if !ready.get(rt) {
                ready.set(rt, true);
            }
        });
    });
    assert!(runtime.flush().is_ok());
    assert_eq!(seen.with(&runtime, Clone::clone), vec![false, true]);
}

#[test]
fn a_write_by_a_nested_effect_reaches_the_outer_effect_that_read_the_signal_before() {
    let mut runtime = Runtime::new();
    let ready = runtime.signal(false);
    let seen = runtime.store(Vec::new());
    runtime.effect(move |rt| {
        if !read_and_log(rt, ready, seen) {
            rt.effect(move |rt| ready.set(rt, true));
        }
    });
    assert!(runtime.flush().is_ok());
    assert_eq!(seen.with(&runtime, Clone::clone), vec![false, true]);
}

#[test]
fn an_effect_that_reads_a_signal_only_after_it_wrote_it_runs_once() {
    let mut runtime = Runtime::new();
    let ready = runtime.signal(false);
    let seen = runtime.store(Vec::new());
    runtime.effect(move |rt| {
        ready.set(rt, true);
        read_and_log(rt, ready, seen);
    });
    assert!(!runtime.has_pending());
    assert_eq!(seen.with(&runtime, Clone::clone), vec![true]);
}

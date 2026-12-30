//! An observer that reads many signals subscribes to exactly the ones its last run read.

use std::ops::Range;

use reactive::{Runtime, Signal};

fn assert_only_these_rerun(runtime: &mut Runtime, signals: &[Signal<i32>], read: Range<usize>) {
    for (index, signal) in signals.iter().enumerate() {
        signal.set(runtime, 1);
        let runs = runtime.flush().map(|stats| stats.observers_run);
        assert_eq!(
            runs,
            Ok(usize::from(read.contains(&index))),
            "signal {index}"
        );
    }
}

#[test]
fn an_effect_follows_long_lists_of_signals_as_they_overlap_shrink_and_grow() {
    let mut runtime = Runtime::new();
    let signals: Vec<Signal<i32>> = (0..200).map(|_| runtime.signal(0)).collect();
    let window = runtime.signal(0..100);
    let sources = signals.clone();
    runtime.effect(move |rt| {
        let window = window.get(rt);
        for signal in sources[window.clone()].iter().chain(&sources[window]) {
            signal.get(rt);
        }
    });
    assert_only_these_rerun(&mut runtime, &signals, 0..100);
    for read in [50..150, 90..95, 60..200] {
        window.set(&mut runtime, read.clone());
        assert!(runtime.flush().is_ok());
        assert_only_these_rerun(&mut runtime, &signals, read);
    }
}

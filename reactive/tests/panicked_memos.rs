//! A memo whose first run panicked has no value. Reading it names that panic, not a disposed scope.

use std::panic::{AssertUnwindSafe, catch_unwind};

use reactive::Runtime;

fn assert_reports_the_first_run(message: &str) {
    assert!(message.starts_with("CUI0003"), "{message}");
    assert!(message.contains("panicked on its first run"), "{message}");
}

fn panic_message(run: impl FnOnce()) -> String {
    catch_unwind(AssertUnwindSafe(run))
        .err()
        .and_then(|payload| payload.downcast_ref::<String>().cloned())
        .unwrap_or_default()
}

#[test]
fn a_memo_that_panicked_on_its_first_run_says_so_when_read() {
    let mut runtime = Runtime::new();
    let broken = runtime.memo(|_| -> i32 { panic!("bad input") });
    let message = panic_message(|| {
        broken.get(&mut runtime);
    });
    assert_reports_the_first_run(&message);
    let message = panic_message(|| broken.with(&mut runtime, |_| ()));
    assert_reports_the_first_run(&message);
}

#[test]
fn an_observer_that_reads_a_panicked_memo_reports_both_panics() {
    let mut runtime = Runtime::new();
    let broken = runtime.memo(|_| -> i32 { panic!("bad input") });
    runtime.effect(move |rt| {
        broken.get(rt);
    });
    let panics = runtime.take_panics();
    assert_eq!(panics.len(), 2);
    assert_eq!(panics[0].message, "bad input");
    assert_reports_the_first_run(&panics[1].message);
}

#[test]
fn try_get_finds_no_value_after_a_panic_on_the_first_run() {
    let mut runtime = Runtime::new();
    let number = runtime.memo(|_| -> i32 { panic!("bad input") });
    let unit = runtime.memo(|_| panic!("bad input"));
    assert_eq!(number.try_get(&mut runtime), None);
    assert_eq!(unit.try_get(&mut runtime), None::<()>);
}

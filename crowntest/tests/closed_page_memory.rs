use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

use view::{Ui, View, component, show};
use widgets::{text, vstack};

const ROWS: usize = 3_000;

struct CountingAllocator;

static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller upholds the contract of `alloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE_BYTES.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller upholds the contract of `dealloc`.
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn live_bytes() -> usize {
    LIVE_BYTES.load(Ordering::Relaxed)
}

fn page() -> impl View {
    vstack((0..ROWS).map(|_| text("Row").boxed()).collect::<Vec<_>>())
}

#[test]
fn closing_a_page_frees_its_elements() {
    let (sender, receiver) = mpsc::channel();
    let mut ui = Ui::new(component(move |cx| {
        let open = cx.signal(false);
        let _ = sender.send(open);
        show(open, page, || text("Empty"))
    }));
    let open = receiver.recv().expect("the page's signal");
    let empty = live_bytes();
    let mut set_open = |shown| {
        open.set(ui.cx(), shown);
        ui.update(Duration::ZERO);
        drop(ui.take_frame());
        live_bytes().saturating_sub(empty)
    };
    let opened = set_open(true);
    let closed = set_open(false);
    assert!(
        closed * 3 < opened,
        "a page of {opened} bytes left {closed} bytes behind"
    );
}

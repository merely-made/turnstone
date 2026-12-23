use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;

const CLASS: usize = 16;
const CLASSES: usize = 64;
const LARGEST: usize = CLASS * CLASSES;
const ALIGN: usize = 8;
const MOST_SPARE_BYTES: usize = 256 * 1024;

/// Keeps freed blocks of up to 1 KiB ready for the next request of the same size, since a
/// frame frees and asks for tens of thousands of them. The system allocator serves the rest.
///
/// Only for one thread: the caller must never use one value from two threads.
pub struct SmallBlocks {
    spare: UnsafeCell<[Spare; CLASSES]>,
}

#[derive(Clone, Copy)]
struct Spare {
    first: *mut u8,
    count: usize,
}

fn class(layout: Layout) -> Option<usize> {
    (layout.align() <= ALIGN && (1..=LARGEST).contains(&layout.size()))
        .then(|| (layout.size() - 1) / CLASS)
}

fn whole(class: usize) -> Layout {
    Layout::from_size_align((class + 1) * CLASS, ALIGN).expect("a small power-of-two alignment")
}

impl SmallBlocks {
    pub const fn new() -> Self {
        const NONE: Spare = Spare {
            first: std::ptr::null_mut(),
            count: 0,
        };
        Self {
            spare: UnsafeCell::new([NONE; CLASSES]),
        }
    }

    fn take(&self, class: usize) -> Option<*mut u8> {
        let spare = unsafe { &mut (*self.spare.get())[class] };
        if spare.first.is_null() {
            return None;
        }
        let block = spare.first;
        spare.first = unsafe { block.cast::<*mut u8>().read() };
        spare.count -= 1;
        Some(block)
    }

    fn give(&self, class: usize, block: *mut u8) -> bool {
        let spare = unsafe { &mut (*self.spare.get())[class] };
        if spare.count >= MOST_SPARE_BYTES / whole(class).size() {
            return false;
        }
        unsafe { block.cast::<*mut u8>().write(spare.first) };
        spare.first = block;
        spare.count += 1;
        true
    }
}

unsafe impl GlobalAlloc for SmallBlocks {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        match class(layout) {
            Some(class) => self
                .take(class)
                .unwrap_or_else(|| unsafe { System.alloc(whole(class)) }),
            None => unsafe { System.alloc(layout) },
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if class(layout).is_none() {
            return unsafe { System.alloc_zeroed(layout) };
        }
        let block = unsafe { self.alloc(layout) };
        if !block.is_null() {
            unsafe { block.write_bytes(0, layout.size()) };
        }
        block
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        match class(layout) {
            Some(class) if self.give(class, block) => {},
            Some(class) => unsafe { System.dealloc(block, whole(class)) },
            None => unsafe { System.dealloc(block, layout) },
        }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let Ok(wanted) = Layout::from_size_align(size, layout.align()) else {
            return std::ptr::null_mut();
        };
        match (class(layout), class(wanted)) {
            (None, None) => unsafe { System.realloc(block, layout, size) },
            (from, to) if from == to => block,
            _ => {
                let moved = unsafe { self.alloc(wanted) };
                if !moved.is_null() {
                    unsafe {
                        moved.copy_from_nonoverlapping(block, layout.size().min(size));
                        self.dealloc(block, layout);
                    }
                }
                moved
            },
        }
    }
}

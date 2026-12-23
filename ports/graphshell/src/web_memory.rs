use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

mod small_blocks;
use small_blocks::SmallBlocks;

const PAGE: usize = 64 * 1024;
const LEAST: usize = 4 * 1024 * 1024;
const MOST: usize = 64 * 1024 * 1024;

pub(crate) struct SteppedMemory {
    held: AtomicUsize,
    blocks: SmallBlocks,
}

#[cfg(target_feature = "atomics")]
compile_error!("SmallBlocks serves one thread; give each thread its own before sharing memory");

unsafe impl Sync for SteppedMemory {}

impl SteppedMemory {
    pub(crate) const fn new() -> Self {
        Self {
            held: AtomicUsize::new(0),
            blocks: SmallBlocks::new(),
        }
    }

    #[cold]
    fn reserve_ahead(&self, held: usize) {
        let spare = Layout::from_size_align(step(held), 16).expect("a power-of-two alignment");
        unsafe {
            let ahead = System.alloc(spare);
            if !ahead.is_null() {
                System.dealloc(ahead, spare);
            }
        }
        self.held
            .store(core::arch::wasm32::memory_size(0), Ordering::Relaxed);
    }

    fn grown(&self) {
        let held = core::arch::wasm32::memory_size(0);
        if held != self.held.load(Ordering::Relaxed) {
            self.reserve_ahead(held * PAGE);
        }
    }
}

fn step(held: usize) -> usize {
    (held / 8).clamp(LEAST, MOST)
}

unsafe impl GlobalAlloc for SteppedMemory {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let block = unsafe { self.blocks.alloc(layout) };
        self.grown();
        block
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let block = unsafe { self.blocks.alloc_zeroed(layout) };
        self.grown();
        block
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        unsafe { self.blocks.dealloc(block, layout) }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let block = unsafe { self.blocks.realloc(block, layout, size) };
        self.grown();
        block
    }
}

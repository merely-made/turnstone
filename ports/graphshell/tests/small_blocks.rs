#[path = "../src/web_memory/small_blocks.rs"]
mod small_blocks;

use std::alloc::{GlobalAlloc, Layout};

use small_blocks::SmallBlocks;

struct Held {
    block: *mut u8,
    layout: Layout,
    mark: u8,
}

fn next(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 16) as usize
}

fn intact(held: &Held, bytes: usize) -> bool {
    (0..bytes).all(|at| unsafe { held.block.add(at).read() } == held.mark)
}

#[test]
fn blocks_keep_their_bytes_while_others_are_freed_grown_and_reused() {
    let memory = SmallBlocks::new();
    let mut seed = 0x9e37_79b9_7f4a_7c15;
    let mut held: Vec<Held> = Vec::new();
    for step in 0..200_000 {
        let size = 1 + next(&mut seed) % 1400;
        let align = 1 << (next(&mut seed) % 5);
        let mark = step as u8;
        match next(&mut seed) % 5 {
            0 | 1 if held.len() < 600 => {
                let layout = Layout::from_size_align(size, align).unwrap();
                let zeroed = step % 3 == 0;
                let block = unsafe {
                    if zeroed {
                        memory.alloc_zeroed(layout)
                    } else {
                        memory.alloc(layout)
                    }
                };
                assert!(!block.is_null() && block as usize % align == 0);
                let new = Held {
                    block,
                    layout,
                    mark: 0,
                };
                assert!(!zeroed || intact(&new, size));
                unsafe { block.write_bytes(mark, size) };
                held.push(Held { mark, ..new });
            },
            2 if !held.is_empty() => {
                let at = next(&mut seed) % held.len();
                let old = &mut held[at];
                let kept = old.layout.size().min(size);
                old.block = unsafe { memory.realloc(old.block, old.layout, size) };
                old.layout = Layout::from_size_align(size, old.layout.align()).unwrap();
                assert_eq!(old.block as usize % old.layout.align(), 0);
                assert!(intact(old, kept));
                unsafe { old.block.write_bytes(old.mark, size) };
            },
            _ if !held.is_empty() => {
                let at = next(&mut seed) % held.len();
                let old = held.swap_remove(at);
                assert!(intact(&old, old.layout.size()));
                unsafe { memory.dealloc(old.block, old.layout) };
            },
            _ => {},
        }
    }
    for old in held {
        assert!(intact(&old, old.layout.size()));
        unsafe { memory.dealloc(old.block, old.layout) };
    }
}

#[test]
fn a_freed_block_serves_the_next_request_of_its_size_class() {
    let memory = SmallBlocks::new();
    let layout = |size| Layout::from_size_align(size, 8).unwrap();
    unsafe {
        let first = memory.alloc(layout(40));
        memory.dealloc(first, layout(40));
        let second = memory.alloc(layout(33));
        assert_eq!(first, second);
        assert_eq!(memory.realloc(second, layout(33), 48), second);
        memory.dealloc(second, layout(48));
    }
}

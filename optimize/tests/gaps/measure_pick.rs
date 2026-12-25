use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
struct Count;
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Count = Count;
mod pick;
use pick::*;
fn main() {
    let x = black_box(T::Yes("first".repeat(256), "second".repeat(256)));
    let before = ALLOCS.load(Relaxed);
    let (first, t) = black_box(pick(x));
    let n = ALLOCS.load(Relaxed) - before;
    let T::Yes(a, b) = t else { panic!() };
    assert_eq!(first, a);
    assert_eq!(a, "first".repeat(256));
    assert_eq!(b, "second".repeat(256));
    println!("{n}");
}

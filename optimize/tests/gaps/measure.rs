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
use Gap::*;
fn tree(mut n: usize, b: bool) -> Tree {
    let mut v = Tree::Leaf(b);
    while n > 0 {
        v = Tree::Branch(Box::new(v));
        n -= 1;
    }
    v
}
fn check(t: &Tree, d: usize) -> bool {
    let mut p = t;
    for _ in 0..d {
        match p {
            Tree::Branch(x) => p = x,
            _ => panic!(),
        }
    }
    match p {
        Tree::Leaf(b) => *b,
        _ => panic!(),
    }
}
fn measure<T>(name: &str, d: usize, f: impl FnOnce() -> T) -> T {
    let a = ALLOCS.load(Relaxed);
    let v = black_box(f());
    let count = ALLOCS.load(Relaxed) - a;
    println!("{name}\t{d}\t{count}");
    v
}
fn main() {
    for d in [0, 8, 128, 512] {
        let p = black_box(Tray::Tray(true, false, tree(d, true)));
        let (a, Tray::Tray(v, w, t)) = measure("one", d, || one(p));
        assert!(a && v && !w && check(&t, d));
        let p = black_box(Tray::Tray(true, false, tree(d, true)));
        let (a, (b, Tray::Tray(v, w, t))) = measure("two", d, || two(p));
        assert!(a && !b && v && !w && check(&t, d));
        let p = black_box((true, (false, tree(d, true))));
        let (a, (b, (v, (w, t)))) = measure("twop", d, || twop(p));
        assert!(a && !b && v && !w && check(&t, d));
        let t = black_box(tree(d, true));
        let (a, (b, t)) = measure("twice", d, || twice(t));
        assert!(a && !b && check(&t, d));
        let t = black_box(tree(d, true));
        let u = black_box(tree(d, false));
        let (a, (b, (t, u))) = measure("twice2", d, || twice2(t, u));
        assert!(a && !b && check(&t, d) && !check(&u, d));
        let t = black_box(tree(d, true));
        let (f, t) = measure("escape", d, || gap_escape(t));
        drop(t);
        assert!(f(true) && !f(false));
    }
}

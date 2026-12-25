"""Run actual recursive reads with a counting Rust allocator outside tree construction."""
import argparse
from pathlib import Path
import json
import statistics
import subprocess

HARNESS = """
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
struct Count;
static N:AtomicUsize=AtomicUsize::new(0);
unsafe impl GlobalAlloc for Count {
 unsafe fn alloc(&self,l:Layout)->*mut u8 { N.fetch_add(1,Relaxed); unsafe{System.alloc(l)} }
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)}}
}
#[global_allocator] static A:Count=Count;
fn main(){
for n in [16,32,64,128,256,512]{
let mut t=Tree::A(7);
for _ in 0..n{t=Tree::B(Box::new(t));}
let t=std::hint::black_box(t);
N.store(0,Relaxed);
let start=std::time::Instant::now();
let y=std::hint::black_box(f(t));
let ns=start.elapsed().as_nanos();
let count=N.load(Relaxed);
println!("{n} {count} {y} {ns}");
}}
"""
SOURCE = """#[derive(Clone)] pub enum Tree { A(i32), B(Box<Tree>) }
fn read(t:Tree)->i32 {match t {Tree::A(n)=>n,Tree::B(t)=>STEP}}
pub fn f(t:Tree)->i32 {read(t)}"""
CARGO = '[package]\nname="recursive_cost"\nversion="0.1.0"\nedition="2024"\n'


def run(binary, folder, step):
    source = folder / "input"
    (source / "src").mkdir(parents=True)
    (source / "src/lib.rs").write_text(SOURCE.replace("STEP", step))
    (source / "Cargo.toml").write_text(CARGO)
    report = folder / "report.json"
    result = folder / "output"
    subprocess.run([binary, source, "--out-dir", result, "--analysis-report", report], check=True)
    coverage = json.loads(report.read_text())["files"]
    if len(coverage)!=1 or coverage[0]["original_fragments"]:
        raise RuntimeError("lost coverage")
    code = (result / "src/lib.rs").read_text()
    if "fn read(t: &Tree)" not in code:
        raise RuntimeError("recursive borrow was disabled")
    probe = folder / "probe.rs"
    probe.write_text(code + HARNESS)
    exe = folder / "probe"
    subprocess.run(["rustc", "+1.94.0", "--edition=2024", "-O", probe, "-o", exe], check=True)
    samples = []
    for _ in range(11):
        rows = subprocess.check_output([exe], text=True).splitlines()
        data = [list(map(int,row.split())) for row in rows]
        if [row[0] for row in data]!=[16,32,64,128,256,512] or any(row[2]!=7 for row in data):
            raise RuntimeError(data)
        samples.append(data)
    (folder/"samples.json").write_text(json.dumps(samples))
    print(folder.name, "depth 512 allocations", samples[0][-1][1],
          "median ns", statistics.median(sample[-1][3] for sample in samples), flush=True)
    return max(row[1] for sample in samples for row in sample)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--baseline", action="store_true", help="also allow historical regressions")
    args = parser.parse_args()
    for name,step in [("direct","read(*t)"),("bound","{let l=*t;read(l.clone())}")]:
        if run(args.binary.resolve(), args.work / name, step) and not args.baseline:
            raise SystemExit("unexpected allocation")

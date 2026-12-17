#!/usr/bin/env python3
"""Compile fixture packages and compare executable Rust before/after Stage 2.

For a generated failure, minimize the batch by deleting cases while preserving
the failure. The seed, minimized sources and the optimizer's report are saved.
"""
import argparse
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
WORKSPACE = ROOT.parent.parent
CARGO = ["cargo", "+1.94.0"]
SWITCHES = ["copy", "mut", "last-use", "borrow", "prefer-owned", "binding-cleanup",
            "closure", "match-cleanup"]
MANIFEST = '[package]\nname="ownership_probe"\nversion="0.1.0"\nedition="2021"\n'
HEADER = """
#[derive(Clone)]
pub enum Tree { Leaf(i32), Fork(Box<Tree>, Box<Tree>) }
pub struct Handle { pub tree: Tree }
pub fn weight(t: Tree) -> i32 {
    match t { Tree::Leaf(x) => x, Tree::Fork(l,r) => weight(*l) + weight(*r) }
}
pub fn step(t: Tree) -> Tree { Tree::Fork(Box::new(t.clone()), Box::new(t)) }
pub fn pass<T: Clone>(t:T) -> (T,T) { (t.clone(),t.clone()) }
pub fn first<A>(_: A, b: Tree) -> Tree { b }
pub fn explode(x: Tree) -> i32 { if weight(x.clone()) < 0 { panic!("negative weight") } else { weight(x) } }
pub fn indirect(f: std::rc::Rc<dyn Fn(std::rc::Rc<dyn Fn(i32)->i32>, i32)->i32>,
                g: std::rc::Rc<dyn Fn(i32)->i32>, x: i32)->i32 { (*f)(g.clone(),x) }
pub fn change_type(x:i32)->(i32,bool){let n=x; let na=(n,true); na}
pub fn keep_string(s:String)->String{s}
pub fn compare(s:String)->bool{s==keep_string(s.clone())}
pub fn offset(_:Vec<i32>)->usize{0}
pub fn indexed(v:Vec<i32>)->i32{v[offset(v.clone())]}
#[derive(Clone)] pub struct Conditional<T>(pub T);
impl Copy for Conditional<bool>{}
pub fn both(x:Conditional<i32>)->(Conditional<i32>,Conditional<i32>){(x.clone(),x)}
pub struct Count(pub i32);
pub fn observed_clone(c:Count)->Count{c.clone()}
pub fn unused_shadow(x:Tree)->Tree {
    let a=x.clone(); let aa=step(a.clone()); { let a=Tree::Leaf(999); aa.clone() }
}
pub fn block_cast(x:i32)->std::rc::Rc<dyn Fn(i32)->i32> {
    ({ std::rc::Rc::new(move |y:i32|x+y) }) as std::rc::Rc<dyn Fn(i32)->i32>
}
"""

# All templates accept a Tree and return a Tree. Composition exercises the
# lowering under different environments, call sites and continuation liveness.
FORMS = [
    "let xa = step(x.clone()); let xb = step(xa.clone()); xb",
    "let a = x.clone(); let x = x.clone(); first(weight(a), x)",
    "let (a,b) = pass(x.clone()); if k % 2 == 0 { a } else { b }",
    "let b = &x; let a = x.clone(); first(weight(b.clone()), a)",
    "match x { Tree::Leaf(v) if v > k => Tree::Leaf(v-k), v => v.clone() }",
    "let x = match x { Tree::Fork(a,_) => *a, y => y }; x.clone()",
    "let mut y = x.clone(); if k == 0 { y = step(y.clone()); } y",
    "let f = |v: Tree| -> Tree { v.clone() }; f(x.clone())",
    "let cap = x.clone(); let f = move |b: bool| if b { cap.clone() } else { Tree::Leaf(1) }; f(k == 1)",
    "let h = Handle { tree: x }; h.tree",
    "let (_,t) = (x.clone(), x.clone()); t",
    "match (k == 0, x.clone()) { (true, y) => y, (false, y) => step(y) }",
    "let a = [x.clone(), x.clone()]; a[(k as usize) % 2].clone()",
    "let x = { let x = x.clone(); x }; x.clone()",
    "let y = Box::new(x); *y",
    "if k < 0 { return x.clone(); } x",
    "let mut y = x; loop { if k != 9 { break; } y = step(y.clone()); break; } y",
    "first(weight(x.clone()), x.clone())",
    "let x = x.clone(); let xa = (x, true); xa.0",
    "let f = std::rc::Rc::new(move |v: Tree| -> Tree { v }); (*f)(x)",
    "match (k,x) { (0,y) | (1,y) => step(y.clone()), (_,y) => y }",
    "let h=Handle{tree:x}; let Handle{tree:y}=h; y.clone()",
    "let p=Box::new(x.clone()); if k > 0 { *p } else { x }",
    "let mut i=0; loop { i=i+1; if i < 2 {continue;} break; } x",
    "let f=|x:Tree| x.clone(); if k==1 {f(x)} else {x}",
    "let t=(k,x); match t { (_,y) if k==0 => y.clone(), (_,y)=>y }",
    "let a=x.clone(); let aa=step(a.clone()); { let a=Tree::Leaf(999); aa.clone() }",
    "let x = if k<0 {step(x.clone())} else {x}; first(k,x)",
    "let mut a=x.clone(); let r=&a; let z=weight(r.clone()); a=Tree::Leaf(z); a",
    "let a=std::convert::identity::<Tree>(x); a.clone()",
]
def run(cmd, **kwargs):
    result = subprocess.run([str(v) for v in cmd], capture_output=True, timeout=300, **kwargs)
    if result.returncode:
        raise RuntimeError(result.stderr.decode(errors="replace")[-4500:])
    return result.stdout

def optimized(binary, src, dest, flags=()):
    report = dest.parent / (dest.name + ".json")
    run([binary, src, "--out-dir", dest, "--analysis-report", report, *flags])
    return json.loads(report.read_text())

def check(src, target):
    run([*CARGO, "check", "--quiet", "--offline", "--manifest-path", src/"Cargo.toml"],
        env=dict(os.environ, CARGO_TARGET_DIR=str(target)))

def check_local_exports(binary, root):
    repo = ROOT.parent
    manifests = sorted((repo / "test").rglob("stage1/*/export1/Cargo.toml"))
    archive = repo / "artifact/runs/fpp-final-paper-20261112/baselines"
    manifests += sorted(archive.glob("*/build/rust-export/exported/export1/Cargo.toml"))
    if not manifests:
        raise RuntimeError("no locally generated or archived Stage 1 Cargo crates found")
    passed = 0
    for i, manifest in enumerate(manifests):
        work = root / str(i)
        source = work / "baseline"
        shutil.copytree(manifest.parent, source, dirs_exist_ok=True,
                        ignore=shutil.ignore_patterns("target", "opt"))
        try:
            check(source, work / "target")
        except RuntimeError as failure:
            exceptions = (("fpp-insort-", "BigInt: Linorder"),
                          ("fpp-tree-delete-", "BigInt: Candidate::Equal"))
            if any(prefix in str(manifest) and trait in str(failure) for prefix, trait in exceptions):
                print(f"BASELINE FAIL {manifest.relative_to(repo)}: {str(failure).splitlines()[0]}", flush=True)
                continue
            raise
        optimized(binary, source, work / "roundtrip", ["--roundtrip"])
        check(work / "roundtrip", work / "target")
        report = optimized(binary, source, work / "output")
        check(work / "output", work / "target")
        print(f"PASS {manifest.relative_to(repo)}: {len(report['files'])} files", flush=True)
        passed += 1
    print(f"{passed}/{len(manifests)} inputs compiled; all {passed} optimized outputs compiled", flush=True)

def generated(root, cases):
    src = root/"input"
    (src/"src").mkdir(parents=True, exist_ok=True)
    (src/"Cargo.toml").write_text(MANIFEST)
    (src/"src/lib.rs").write_text("pub mod ops; pub mod opaque;")
    (src/"src/opaque.rs").write_text("""// @isabelle2rust:raw_code_module
use crate::ops::{self, Tree};
impl Clone for crate::ops::Count { fn clone(&self)->Self { Self(self.0+1) } }
pub fn observe(t: Tree) -> String {
    match t {Tree::Leaf(i) => format!("L{i}"), Tree::Fork(l,r) => format!("({},{})",observe(*l),observe(*r))}
}
pub fn public_weight(t:Tree)->i32 {ops::weight(t)}
""")
    functions=[]
    for i, forms in enumerate(cases):
        steps = "".join("let x = { " + FORMS[n] + " }; " for n in forms[:-1])
        functions.append(f"pub fn f{i}(x: Tree,k:i32)->Tree {{ {steps}{FORMS[forms[-1]]} }}")
    (src/"src/ops.rs").write_text(HEADER+"\n".join(functions))
    body = ["use ownership_probe::{ops::*,opaque::{observe,public_weight}}; fn main(){",
            "for k in [-3,0,1,2,5]{", "let t=Tree::Fork(Box::new(Tree::Leaf(k)),Box::new(Tree::Leaf(4)));",
            'println!("{:?} {:?} {} {} {}", std::panic::catch_unwind(||explode(Tree::Leaf(k))).map_err(|p|p.downcast_ref::<&str>().copied().unwrap_or("?").to_owned()), change_type(k), public_weight(t.clone()),block_cast(k)(2), observe(unused_shadow(t.clone())));']
    body += ['println!("{:?}", (compare(k.to_string()), indexed(vec![k]), both(Conditional(k)).0.0, observed_clone(Count(k)).0));']
    body += [f'println!("{{}}", observe(f{i}(t.clone(),k)));' for i in range(len(cases))]
    body += ["}}"]
    return src,"\n".join(body)

def behavior(src, probe, target):
    example = src/"examples"
    example.mkdir(exist_ok=True)
    (example/"oracle.rs").write_text(probe)
    return run([*CARGO,"run","--quiet","--offline","--manifest-path",src/"Cargo.toml","--example","oracle"],
               env=dict(os.environ,CARGO_TARGET_DIR=str(target)))

def differential(binary, root, cases, flags):
    src, probe = generated(root,cases)
    expected=behavior(src,probe,root/"target")
    report=optimized(binary,src,root/"out",flags)
    module = next((row for row in report["files"] if row["module"] == "crate::ops"), None)
    if not module or not module["parsed_fragments"] or module["original_fragments"]:
        raise RuntimeError("a generated test was passed through unparsed")
    if behavior(root/"out",probe,root/"target") != expected:
        raise RuntimeError("observable output differs")
    return report

def checked_differential(binary, work, cases, flags):
    try:
        return differential(binary, work, cases, flags)
    except RuntimeError as original:
        reduced = cases[:]
        size = max(1, len(reduced) // 2)
        while size:
            for start in range(0, len(reduced), size):
                subset = reduced[:start] + reduced[start + size:]
                if not subset:
                    continue
                try:
                    differential(binary, work.parent / "minimize", subset, flags)
                except RuntimeError as failure:
                    if str(original).splitlines()[-1:] == str(failure).splitlines()[-1:]:
                        reduced = subset
                        break
            else:
                size //= 2
        failure_dir = work.parent / "failure"
        try:
            differential(binary, failure_dir, reduced, flags)
        except RuntimeError as failure:
            (failure_dir / "failure.json").write_text(json.dumps(
                {"flags": flags, "cases": reduced, "diagnostic": str(failure)}, indent=2
            ))
        raise RuntimeError(f"flags={flags}, reduced cases={reduced}, source={failure_dir}\n{original}") from original

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary",type=Path,help="test a specific bootstrap binary without rebuilding it")
    parser.add_argument("--seed",type=int,default=7649)
    parser.add_argument("--cases",type=int,default=80)
    parser.add_argument("--work",type=Path)
    parser.add_argument("--local-exports", action="store_true",
                        help="check locally generated and archived Stage 1 crates only")
    args=parser.parse_args()
    root=args.work or Path(tempfile.mkdtemp(prefix="rustlight-acceptance-"))
    root.mkdir(parents=True,exist_ok=True)
    print(f"work={root} seed={args.seed}",flush=True)
    if args.binary:
        binary=args.binary.resolve(strict=True)
        print(f"binary={binary}",flush=True)
    else:
        run([*CARGO,"build","--release","--locked","--offline","--manifest-path",ROOT/"Cargo.toml"])
        meta=json.loads(run([*CARGO,"metadata","--no-deps","--format-version","1","--manifest-path",ROOT/"Cargo.toml"]))
        binary=Path(meta["target_directory"])/"release/cargo-opt"
    if args.local_exports:
        check_local_exports(binary, root)
        return
    counts=[0,0,0]
    before_clones = after_clones = 0
    for case in sorted((WORKSPACE/"RustLightOA/tests/fixtures").glob("*/Cargo.toml")):
        # Cargo writes a lockfile on check, so test a temporary copy of the input.
        src=root/"fixtures"/case.parent.name/"input"
        shutil.copytree(case.parent,src,dirs_exist_ok=True,ignore=shutil.ignore_patterns("target","opt"))
        check(src,root/"fixture-target")
        plain=src.parent/"roundtrip"
        coverage=optimized(binary,src,plain,["--roundtrip"])
        if any(row["original_fragments"] for row in coverage["files"]):
            raise RuntimeError(f"roundtrip skipped part of {src}")
        check(plain,root/"fixture-target")
        dest=src.parent/"output"
        report=optimized(binary,src,dest)
        check(dest,root/"fixture-target")
        counts[0]+=1
        counts[1]+=len(report["files"])
        counts[2]+=sum(r["original_fragments"] for r in report["files"])
        before_clones += sum(p.read_text().count(".clone()") for p in (src / "src").rglob("*.rs"))
        after_clones += sum(p.read_text().count(".clone()") for p in (dest / "src").rglob("*.rs"))
    print(f"fixtures packages={counts[0]} files={counts[1]} original_fragments={counts[2]}",flush=True)
    print(f"literal .clone() sites: {before_clones} before, {after_clones} after", flush=True)
    if counts[0] < 20 or counts[2] != 0:
        raise RuntimeError(f"fixture coverage regression: {counts}")
    rng=random.Random(args.seed)
    cases=[(i%len(FORMS),rng.randrange(len(FORMS))) for i in range(args.cases)]
    # Keep one parent for each observed set of LastUse decisions. Append a new
    # construct to those parents and rerun the cross-product of feature switches.
    checked_differential(binary,root/"roundtrip",cases,["--roundtrip"])
    print(f"roundtrip: {len(cases)} generated functions, {len(cases)*5} outputs",flush=True)
    discovery=checked_differential(binary,root/"discovery",cases,[])
    parents={}
    for row in discovery["last_use"]:
        name=row["function"].split("::")[-1]
        if name.startswith("f") and name[1:].isdigit():
            signature=tuple(sorted({site["decision"] for site in row["clone_sites_reverse_order"]}))
            parents.setdefault(signature,cases[int(name[1:])])
    cases.extend((*parent,rng.randrange(len(FORMS))) for parent in parents.values())
    print(f"feedback decision sets={len(parents)}, expanded functions={len(cases)}",flush=True)
    for flags in [[], *[["--disable-"+switch] for switch in SWITCHES]]:
        work=root/("full" if not flags else flags[0][2:])
        report=checked_differential(binary,work,cases,flags)
        print(f"{work.name}: {len(cases)} generated functions, {len(cases)*5} outputs; moves/copies removed={report['clones_removed']}",flush=True)
    print("PASS",flush=True)
if __name__=="__main__":
    main()

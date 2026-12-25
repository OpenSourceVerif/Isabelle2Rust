#!/usr/bin/env python3
"""Rebuild the default R1 frontend from Stage 1 and verify O0, O1 and O2."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
CARGO = ["cargo", "+1.94.0"]
LOCKED = ["--locked", "--offline"]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree(path):
    return {str(f.relative_to(path)): digest(f) for f in sorted((path/"src").rglob("*.rs"))}


def require(ok, detail):
    if not ok:
        raise RuntimeError(detail)


def run(name, command, target=None, cwd=None):
    env = dict(os.environ, CARGO_NET_OFFLINE="true")
    if target:
        env["CARGO_TARGET_DIR"] = str(target)
    start = time.monotonic()
    print(name, flush=True)
    with (work/f"{name}.log").open("wb") as log:
        result = subprocess.run(command, cwd=cwd, env=env, stdout=log, stderr=subprocess.STDOUT)
    record = dict(name=name, command=list(map(str,command)), cwd=str(cwd or Path.cwd()),
                  target=env.get("CARGO_TARGET_DIR"), seconds=time.monotonic()-start, exit=result.returncode)
    with (work/"commands.jsonl").open("a") as fp:
        print(json.dumps(record), file=fp)
    require(result.returncode == 0, f"see {work}/{name}.log")


def copy_package(src, dest, generated=False):
    dest.mkdir(parents=True, exist_ok=generated)
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copy(src/name,dest)
    for folder in ("tests","examples") if generated else ("src","tests","examples"):
        if (src/folder).exists():
            shutil.copytree(src/folder,dest/folder)


def build(label, generated=False):
    root = work/label
    pkg = root/"Isabelle2Rust/optimize"
    front = root/"RustLightAST"
    target = root/"target"
    copy_package(ROOT/"optimize",pkg,generated)
    require(not generated or set(tree(pkg))==set(tree(ROOT/"optimize")), "lost source file")
    run(label+"-metadata",CARGO+["metadata","--no-deps","--format-version","1",*LOCKED],target,pkg)
    data = json.loads((work/f"{label}-metadata.log").read_text())
    deps = [Path(p["path"]) for p in data["packages"][0]["dependencies"] if p["name"]=="isabelle_exported"]
    require(deps==[front.resolve()] and Path(data["target_directory"])==target, deps)
    run(label+"-build",CARGO+["build","--release","--bins",*LOCKED],target,pkg)
    run(label+"-tests",CARGO+["test","--release","--all-targets",*LOCKED],target,pkg)
    exe = target/"release/cargo-opt"
    compiled = exe.with_suffix(".d").read_text().replace("\\ ", " ")
    require(all(str(front/f) in compiled for f in tree(front)), "compiled dependency drift")
    (root/"hashes.json").write_text(json.dumps(dict(binary=digest(exe),frontend=tree(front),
            optimizer=tree(pkg),lock=digest(pkg/"Cargo.lock"),manifest=digest(pkg/"Cargo.toml")), indent=2))
    return exe


def optimize(label,binary,src,dest,*flags):
    report = work/f"{label}.json"
    run(label,[binary,src,"--out-dir",dest,"--analysis-report",report,*flags])
    data = json.loads(report.read_text())
    require(set(tree(src))==set(tree(dest)), f"{label} lost sources")
    rows = data["files"]
    # Report clone counts independently of the bootstrap checks.
    print(label, *(sum(r[key] for r in rows) for key in ("parsed_fragments","original_fragments")),
          data.get("clone_audit",{}).get("before"), data.get("clone_audit",{}).get("after"),flush=True)
    return rows


def frontend(label,binary,dest):
    rows = optimize(label,binary,r0,dest,"--preserve-api")
    require(sum(r["original_fragments"] for r in rows)<=9, "unexpected opaque fragments")
    for f in (r0/"src/runtime").glob("*.rs"):
        require(digest(f)==digest(dest/"src/runtime"/f.name),f)
    # Lock data layout to the exported definitions, including whitespace.
    copy_package(r0,dest,True)
    shutil.copy(r0/"src/ast.rs",dest/"src")
    require(digest(r0/"src/lib.rs")==digest(dest/"src/lib.rs"),"module exports changed")
    run(label+"-api",[api,r0,dest])
    return rows


def package_hashes(package):
    files = ["Cargo.toml", "Cargo.lock", *tree(package)]
    return "".join(f"{digest(package / path)}  {path}\n" for path in files)


def prepare_seed():
    seed = source / "stage1"
    if args.from_theories:
        fresh = work / "export"
        run("export", [sys.executable, source / "tools/export_frontend.py",
                       "--backend", ROOT, "--output", fresh], work / "export-target")
        if not args.candidate:
            require(package_hashes(fresh) == package_hashes(seed)
                    and digest(fresh / "ORIGIN.tsv") == digest(seed / "ORIGIN.tsv")
                    and digest(fresh / "SHA256SUMS") == digest(seed / "SHA256SUMS"),
                    "Stage 1 differs from the Isabelle export")
        seed = fresh
    run("verify-seed", ["shasum", "-a", "256", "-c", "SHA256SUMS"], cwd=seed)
    copy_package(seed, r0)
    shutil.copytree(source / "tests", r0 / "tests")
    run("R0-tests", CARGO + ["test", *LOCKED], work / "seed-target", r0)


def check_release():
    manifest = package_hashes(r1)
    (r1 / "SHA256SUMS").write_text(manifest)
    if args.candidate:
        return
    require(tree(source) == tree(r1), "published src differs from the bootstrapped frontend")
    require(manifest == package_hashes(source) == (source / "SHA256SUMS").read_text(),
            "published frontend manifest differs from O1/RustLightAST")
    print("Verified published RustLightAST against O1/RustLightAST", flush=True)


def main():
    work.mkdir(parents=True)
    prepare_seed()
    o0 = build("O0")
    run("api-tool",CARGO+["build","--release","--example","frontend_api",*LOCKED],
        work/"O0/target",work/"O0/Isabelle2Rust/optimize")
    rows = frontend("R1",o0,r1)
    check_release()
    run("R1-tests",CARGO+["test",*LOCKED],work/"frontend-target",r1)
    run("driver",[sys.executable,source/"tools/check_driver.py",r1],work/"frontend-target")
    o1 = build("O1")
    require(tree(work/"O0/Isabelle2Rust/optimize")==tree(work/"O1/Isabelle2Rust/optimize"),"optimizer drift")
    r2 = work/"replay"
    require(rows==frontend("replay",o1,r2) and tree(r1)==tree(r2),"frontend replay mismatch")
    corpora = sorted(p.parent for p in args.fixtures.glob("*/Cargo.toml")) + args.package
    require(len(corpora)>=20,"missing corpus")
    run("compare",[sys.executable,source/"tools/compare_frontends.py",r0,r1,work/"compare",*corpora],
        work/"compare-target")
    hand = work/"O1/Isabelle2Rust/optimize"
    new = work/"O2/Isabelle2Rust/optimize"
    optimize("self-plain",o1,hand,work/"self-plain","--roundtrip")
    optimize("self",o1,hand,new)
    plain_hashes = tree(work/"self-plain")
    changed = [p for p,h in tree(new).items() if plain_hashes[p]!=h]
    print("self changes beyond roundtrip",changed,flush=True)
    copy_package(r1,work/"O2/RustLightAST")
    o2 = build("O2",True)
    # The default CLI omits diagnostic snapshots. Verify that code too.
    run("quiet",[o1,r0,"--preserve-api","--out-dir",work/"quiet"])
    shutil.copy(r0/"src/ast.rs",work/"quiet/src")
    require(tree(work/"quiet")==tree(r1),"report-dependent output")
    r3 = work/"self-replay"
    require(rows==frontend("self-replay",o2,r3) and tree(r1)==tree(r3),"self replay mismatch")
    checks = []
    for i,src in enumerate(corpora):
        key = f"case-{i:03d}"
        original = work/"cases"/key/"input"
        shutil.copytree(src/"src",original/"src")
        for name in ("Cargo.toml","Cargo.lock"):
            if (src/name).exists():
                shutil.copy(src/name,original)
        def check(mode,package):
            run(key+"-"+mode+"-check",CARGO+["check","--offline"],work/"case-target"/key/mode,package)
        check("input",original)
        for name,exe in (("roundtrip",o0),("O0",o0),("O1",o1),("O2",o2)):
            dest = original.parent/name
            flags = ["--roundtrip"] if name=="roundtrip" else []
            coverage = optimize(key+"-"+name,exe,original,dest,*flags)
            if name=="roundtrip":
                plain = coverage
            elif name=="O0":
                reference = coverage
                require(plain==coverage,"coverage changed")
            else:
                require(coverage==reference and tree(dest)==tree(original.parent/"O0"),key)
            check(name,dest)
        checks.append(dict(source=str(src),files=len(tree(original)),coverage=reference,
                           input=tree(original),output=tree(dest)))
    (work/"verified.json").write_text(json.dumps(dict(cases=checks,self_changes=changed,
        published_checked=not args.candidate,from_theories=args.from_theories,
        seed=tree(r0),frontend=tree(r1)),indent=2))
    print("PASS",len(checks),"packages",sum(c["files"] for c in checks),"files",flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work",type=Path)
    parser.add_argument("--frontend",type=Path,default=ROOT.parent/"RustLightAST")
    parser.add_argument("--fixtures",type=Path,default=ROOT.parent/"RustLightOA/tests/fixtures")
    parser.add_argument("--package",type=Path,action="append",default=[])
    parser.add_argument("--from-theories", action="store_true",
                        help="export a fresh Stage 1 package using Isabelle before building O0")
    parser.add_argument("--candidate", action="store_true",
                        help="build a new release in WORK without requiring existing generated sources to match")
    args = parser.parse_args()
    work = args.work.resolve()
    source = args.frontend.resolve()
    r0,r1 = [work/name/"RustLightAST" for name in ("O0","O1")]
    api = work/"O0/target/release/examples/frontend_api"
    main()

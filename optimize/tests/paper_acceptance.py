"""Check the §5 regressions against fixtures or fresh independent Isabelle exports."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess as sp

HERE = Path(__file__).resolve().parent
FIXTURES = HERE / "gaps"
REPO = HERE.parents[1]
THEORIES = ["Gap", "Gap_Copy", "Gap_Trait"]
MODES = {
    "plain": ["--roundtrip"],
    "open": [],
    "full": ["--hol-values"],
    "preserved": ["--preserve-api"],
}
for flag in ["copy", "mut", "last-use", "borrow", "prefer-owned", "closure",
             "match-cleanup", "binding-cleanup", "literal-packing"]:
    MODES["no-" + flag] = ["--hol-values", "--disable-" + flag]
for first, second in [("copy", "last-use"), ("borrow", "closure"),
                      ("borrow", "prefer-owned"), ("borrow", "match-cleanup")]:
    MODES[first + "+" + second] = ["--hol-values", "--disable-" + first, "--disable-" + second]


def run(args, log, **kwargs):
    with log.open("w") as out:
        sp.run(args, stdout=out, stderr=sp.STDOUT, check=True, **kwargs)


def export(work):
    repo = work / "repo"
    repo.mkdir()
    shutil.copytree(REPO / "translate", repo / "translate")
    root = (REPO / "ROOT").read_text().split('\nsession ', 1)[0]
    sessions = []
    for name in THEORIES:
        (repo / name).mkdir()
        shutil.copy(FIXTURES / (name + ".thy"), repo / name)
        session = "Stage2_" + name
        sessions.append(session)
        root += f'''
session {session} in "{name}" = Rust +
  options [document=false]
  theories {name}
  export_files (in "out") [2] "{session}.{name}:code/**"
'''
    (repo / "ROOT").write_text(root)
    env = dict(os.environ, USER_HOME=str(work / "home"), ISABELLE_CARGO=shutil.which("cargo"))
    env.pop("RUSTC_BOOTSTRAP", None)
    (work / "home").mkdir()
    run(["isabelle", "build", "-v", "-e", "-j", "2", "-o", "threads=4", "-d", ".", *sessions],
        work / "isabelle.log", cwd=repo, env=env)
    for name in THEORIES:
        module = name + ".rs"
        generated = repo / name / "out/export1/src" / module
        if generated.read_bytes() != (FIXTURES / module).read_bytes():
            raise RuntimeError(f"Stage 1 fixture differs from {generated}")
        print("export", name, "PASS", sep="\t")


def measure(folder, name, mode):
    driver = folder / f"driver_{name}.rs"
    if name == "Gap":
        driver.write_text("mod Gap;\n" + (FIXTURES / "measure.rs").read_text())
    else:
        shutil.copy(FIXTURES / "measure_pick.rs", driver)
    # Without PreferOwned even a returned owner may be borrowed. Adapt
    # the independent caller to the actual ABI, never edit the output.
    if mode == "no-prefer-owned":
        text = driver.read_text()
        if name == "Gap":
            for key, arg in (("one","p"), ("two","p"), ("twop","p"), ("twice","t"),
                             ("twice2","t, u"), ("gap_escape","t")):
                text = text.replace(key + "(" + arg + ")", key + "(&" + arg.replace(", ", ", &") + ")")
        else:
            text = text.replace("pick(x)", "pick(&x)")
        driver.write_text(text)
    exe = folder / f"probe_{name}"
    run(["rustc", "-O", "--edition=2024", driver, "-o", exe], folder / f"driver_{name}.log")
    values = [sp.check_output([exe], text=True) for _ in range(3)]
    if len(set(values)) != 1:
        raise RuntimeError(f"Allocation counts differ in {folder}")
    (folder / f"allocations_{name}.tsv").write_text("".join(values))
    if name == "pick":
        if mode == "full" and int(values[0]) != 1:
            raise RuntimeError("pick must clone exactly one String")
        print(mode, name, int(values[0]), sep="\t")
        return
    for line in values[0].splitlines():
        key, depth, count = line.split("\t")
        print(mode, line, sep="\t")
        if mode == "full":
            target = {"twice": 1, "twice2": 1, "escape": int(depth) + 1}.get(key, 0)
            if int(count) != target:
                raise RuntimeError(f"{line} expected {target} allocations")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--isabelle", action="store_true")
    args = parser.parse_args()
    work = args.work.resolve()
    work.mkdir(parents=True)
    if args.isabelle:
        export(work)
    else:
        print("export\tSKIPPED (using frozen Stage 1)")
    source = work / "input"
    (source / "src").mkdir(parents=True)
    (source / "Cargo.toml").write_text('[package]\nname="paper_probes"\nversion="0.1.0"\nedition="2024"\n')
    names = [*THEORIES, "pick"]
    (source / "src/lib.rs").write_text("".join(f"pub mod {n};\n" for n in names))
    for name in names:
        base = work/"repo"/name/"out/export1/src" if args.isabelle and name in THEORIES else FIXTURES
        shutil.copy(base / (name + ".rs"), source / "src")
    for mode, flags in MODES.items():
        out = work / mode
        run([args.binary, source, "--out-dir", out, *flags], work / (mode + ".log"))
        run(["rustc", "--crate-type=lib", "--edition=2024", out/"src/lib.rs",
             "-o", out/"lib.rlib"], out/"compile.log")
        print(mode, "PASS", sep="\t")
        if mode in ("full", "plain", "no-closure", "no-borrow", "no-prefer-owned", "no-match-cleanup"):
            measure(out / "src", "Gap", mode)
        if mode in ("full", "no-prefer-owned"):
            measure(out / "src", "pick", mode)
    print("PASS", len(MODES), "modes")


if __name__ == "__main__":
    main()

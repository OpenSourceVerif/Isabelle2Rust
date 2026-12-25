"""Compare release cargo-opt executables on a completed acceptance run."""
import argparse
import hashlib
import os
from pathlib import Path
from statistics import median
import subprocess
import time


def timed(cmd):
    start = time.perf_counter_ns()
    data = subprocess.check_output(cmd)
    return (time.perf_counter_ns() - start) / 1e6, data


def measure(commands, rounds):
    samples = {name: [] for name in commands}
    outputs = {}
    names = list(commands)
    for i in range(rounds + 1):
        for name in names if i % 2 else reversed(names):
            elapsed, data = timed(commands[name])
            outputs[name] = data
            if i:
                samples[name].append(elapsed)
    for name, values in samples.items():
        print(name, "median ms", round(median(values), 3), "samples", [round(v, 3) for v in values])
    return outputs


def sources(package):
    return {str(f.relative_to(package)): f.read_bytes() for f in (package / "src").rglob("*.rs")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("before", "after", "acceptance", "work"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--rounds", type=int, default=11)
    args = parser.parse_args()
    root = args.work.resolve()
    root.mkdir(parents=True, exist_ok=False)
    src = args.acceptance / "full/input"
    print("input", src, "bytes", sum(map(len, sources(src).values())))
    commands = {
        "before": [args.before, src, "--out-dir", root / "before"],
        "after": [args.after, src, "--out-dir", root / "after"],
        "roundtrip": [args.after, src, "--out-dir", root / "roundtrip", "--roundtrip"],
    }
    measure(commands, args.rounds)
    print("identical optimized Rust sources", sources(root / "before") == sources(root / "after"))
    oracle = (src / "examples/oracle.rs").read_bytes()
    probes = {}
    for name, package in [("input", src), *((n, root / n) for n in commands)]:
        if name != "input":
            (package / "examples").mkdir(exist_ok=True)
            (package / "examples/oracle.rs").write_bytes(oracle)
        target = root / ("target-" + name)
        subprocess.run(["cargo", "+1.94.0", "build", "--offline", "--quiet", "--release",
                        "--example", "oracle", "--manifest-path", package / "Cargo.toml"],
                       env=dict(os.environ, CARGO_TARGET_DIR=str(target)), check=True)
        probes["oracle-" + name] = [target / "release/examples/oracle"]
    results = measure(probes, args.rounds)
    if len(set(results.values())) != 1:
        raise RuntimeError("release oracle outputs differ")
    data = results["oracle-input"]
    print("identical release output", len(data.splitlines()), "lines", hashlib.sha256(data).hexdigest())


if __name__ == "__main__":
    main()

"""Review changes to the production setup graph alongside the mapping tests."""

from pathlib import Path
import re

# Only setup-to-setup edges are listed. HOL and Rust_Target are not profiles.
PARENTS = {
    "Base": set(),
    "Numeric": {"Base"},
    "BigInt": {"Numeric"},
    "BigUint": {"Numeric"},
    "Checked128": {"Numeric"},
    "Dashu": {"Numeric"},
    "Source_Integer_BigInt": {"Base"},
    "Source_BigInt": {"Source_Integer_BigInt"},
    "Word": {"Numeric"},
    "BigInt_WordU128": {"BigUint", "Word"},
    "Checked128_WordU128": {"Checked128", "Word"},
}


def check(translate: Path) -> None:
    files = {p.stem: p for p in translate.glob("*_Setup.thy")}
    expected = {f"Rust_{name}_Setup" for name in PARENTS}
    if files.keys() != expected:
        raise SystemExit(f"Review setup changes: added {sorted(files.keys() - expected)}, "
                         f"missing {sorted(expected - files.keys())}")
    for name, parents in PARENTS.items():
        path = files[f"Rust_{name}_Setup"]
        text = re.sub(r"\(\*.*?\*\)", "", path.read_text(), flags=re.S)
        header = re.search(r"\bimports\b(.*?)\bbegin\b", text, re.S)
        if not header:
            raise SystemExit(f"Missing imports in {path.name}")
        actual = set(re.findall(r"\bRust_(\w+)_Setup\b", header[1]))
        if actual != parents:
            raise SystemExit(f"{path.name} has setup parents {sorted(actual)}, "
                             f"expected {sorted(parents)}")


if __name__ == "__main__":
    check(Path(__file__).resolve().parents[3] / "translate")

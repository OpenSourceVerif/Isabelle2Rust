#!/usr/bin/env python3
"""Run the existing profile-dependent exports and their Rust assertions."""

import os
from pathlib import Path
import shlex
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
CASES = {
    "example": ("Code_Adaption_Raw", "Code_Adaption_BigInt"),
    "unit/mapping": (
        "ArithmeticInt", "ArithmeticNat", "ArithmeticDashu", "ArithmeticChecked128",
        "Checked128_Divmod", "WordBigInt", "WordChecked128",
    ),
    "regression/classes": (
        "Mapped_Arithmetic_Instance", "Mapped_Comparison_Instance", "Mapped_Subtraction_Semantics",
    ),
    "regression/printing": (
        "Raw_Tuple_If", "Runtime_Sign_Collision", "Runtime_Type_Names",
        "Empty_Case", "Case_Operand", "Conditional_Operand",
    ),
    "regression/functions": ("Abort_Native_Operand",),
    "regression/numerics": (
        "AFP_Divmod_Checked128", "AFP_Divmod_Equations", "AFP_Field_Modulus",
        "AFP_Integer_Checked128", "AFP_Integer_Equations",
        "PAC_Character_Equations", "PAC_Literal_Equations",
    ),
    "regression/types": ("ADS_List_Equations", "MFOTL_String_Equations"),
}


# Every listed multi-export theory must provide all its numbered crates.
EXPORT_COUNTS = {
    "Mapped_Arithmetic_Instance": 4,
    "Mapped_Comparison_Instance": 4,
    "Mapped_Subtraction_Semantics": 3,
    "Raw_Tuple_If": 2,
    "Runtime_Type_Names": 6,
    "MFOTL_String_Equations": 2,
}


def companions(name, export):
    """Follow the export order documented in the theories and runtime fragments."""
    if name in ("Mapped_Arithmetic_Instance", "Mapped_Comparison_Instance"):
        return {"export1": ("", "_Signed"), "export2": ("",),
                "export3": ("", "_Signed"), "export4": ("_Multi",)}[export]
    if name == "Mapped_Subtraction_Semantics":
        return ("", {"export1": "_Nat", "export2": "_Int", "export3": "_Integer"}[export])
    if name == "Runtime_Type_Names":
        return ("",) if export == "export6" else ()
    if name in ("Runtime_Sign_Collision", "Raw_Tuple_If", "PAC_Literal_Equations"):
        return ()
    if name == "MFOTL_String_Equations" and export == "export2":
        return ()
    return ("",)


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def main():
    os.environ.pop("RUSTC_BOOTSTRAP", None)
    cargo = shlex.split(os.environ.get("CARGO", "cargo +1.94.0"))
    make = os.environ.get("MAKE", "make")
    crates = 0
    for group, names in CASES.items():
        directory = ROOT / "test" / group
        for name in names:
            theory = name + "_Test"
            run(make, "gen", f"DIR=test/{group}", f"Name={theory}")
            output = directory / "stage1" / theory
            expected = EXPORT_COUNTS.get(name, 1)
            exports = {m.parent.name for m in output.glob("*/Cargo.toml")}
            if len(exports) != expected:
                raise RuntimeError(f"{theory} produced {sorted(exports)}, expected {expected} crates")
            for export in sorted(exports):
                package = output / export
                manifest = package / "Cargo.toml"
                parts = companions(name, export) if group.startswith("regression/") else ()
                if parts:
                    tests = package / "tests"
                    tests.mkdir(exist_ok=True)
                    fragments = [directory / f"{name}{part}_Runtime.rs" for part in parts]
                    (tests / "runtime.rs").write_text(
                        "\n".join(p.read_text(encoding="utf-8") for p in fragments),
                        encoding="utf-8",
                    )
                run(*cargo, "test", "--locked", "--quiet", "--manifest-path", manifest)
                crates += 1
    printing = ROOT / "test/regression/printing"
    run(sys.executable, printing / "check_operand_parentheses.py",
        printing / "stage1/Conditional_Operand_Test/export1/src/Conditional_Operand_Test.rs",
        printing / "stage1/Case_Operand_Test/export1/src/CaseOperand.rs")
    print(f"Passed {crates} mapping crates.")


if __name__ == "__main__":
    main()

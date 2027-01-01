# Rust code generation for Isabelle/HOL

The `Rust` session adds `export_code … in Rust`. It produces an independent
Rust 2024 Cargo library from executable HOL equations. Loading the target
and exporting source require only Isabelle.

## Version and status

This contribution targets [Isabelle2026](https://isabelle.in.tum.de/)
(`096842708b28`) with the separate `Code_Target.get_printings` change
(`105e21e`). The change exposes inherited printing declarations through
a read-only ML query. Apply it to Isabelle and rebuild HOL before loading
this entry. An unmodified Isabelle2026 installation lacks that interface.
The entry contains no installation scripts or patched Isabelle sources.

The validation environment uses [AFP](https://isa-afp.org/download/)
2026-12-30 and Rust 1.94.0 on Linux. The three sessions import only
Isabelle distribution theories. A TeX installation is needed for the PDF.

## First export

From this directory, run `isabelle build -d . Rust`. A client session can
use `Rust` as its parent or list it under `sessions`. Import one setup in
the client theory.

```isabelle
theory Example
  imports "Rust.Rust_Base_Setup"
begin

definition distance :: "nat \<Rightarrow> nat \<Rightarrow> nat" where
  "distance x y = (if x < y then y - x else x - y)"

export_code distance in Rust module_name Distance

end
```

[The manual](document/Rust_Overview.thy) builds this example in session
`Rust`. Extract its first export and optionally compile it with Cargo.

```sh
isabelle export -d . -x 'Rust.Rust_Overview:code/export1/**' -p 3 -O distance Rust
cargo build --manifest-path distance/Cargo.toml
```

Each export contains `Cargo.toml`, `src/lib.rs` and the generated modules.
The public path in this example is `isabelle_exported::Distance::distance`.
A `file_prefix` overrides the default `export1`, `export2`, etc.
Cargo resolves the dependencies listed in each manifest.

## Representations

| Import from `Rust` | `nat` | `int` and `integer` |
| --- | --- | --- |
| `Rust_Base_Setup` | Peano constructors | Structural arithmetic |
| `Rust_BigInt_Setup` | BigInt with truncated subtraction | Both direct BigInt |
| `Rust_Source_BigInt_Setup` | Nat wrapper | Separate Int and Integer wrappers |
| `Rust_BigUint_Setup` | BigUint | Int wrapper and BigInt |
| `Rust_Checked128_Setup` | u128 | Int wrapper and i128 |
| `Rust_Dashu_Setup` | UBig | Int wrapper and IBig |

`Rust_Source_Integer_BigInt_Setup` supplies just the signed portion of
the wrapped family. It works with `HOL-Library.Code_Binary_Nat`.
`Rust_Numeric_Setup` shares operations between the other mapped profiles.
`Rust_Word_Setup` supports word widths from 1 to 128 bits. Select
`Rust_BigInt_WordU128_Setup` for BigUint or
`Rust_Checked128_WordU128_Setup` for Checked128.

Direct BigInt cannot supply distinct implementations of one Rust trait
for HOL types mapped to the same receiver. Select a profile with separate
receivers when exporting such instances. Checked128 requires all intermediate
values to fit. Strictly self-referential nullary values are rejected.
Aborting equations can panic. Recursive code may exhaust the Rust stack.
The generator does not certify the generated program or foreign mappings.

## Tests

Run the complete checks from this directory. With rustup, the following
commands select the tested toolchain for temporary builds as well.

```sh
export RUSTUP_TOOLCHAIN=1.94.0
export ISABELLE_CARGO="$(command -v cargo)"
isabelle build -D .
```

Run one session with `isabelle build -d . SESSION`. Use `-c` to rebuild the
test sessions after changing the Cargo environment. A cached session can
otherwise hide whether an external check ran.

* `Rust` loads all setups and exports the manual example.
* `Rust_Test_Quick` checks the actual crate names, required files, an
  overlapping-instance rejection and isolation of the other targets.
  It compiles nine crates and runs fourteen Rust tests for red-black
  trees, arithmetic, class constraints and panic behaviour.
* `Rust_Test_Slow` generates all candidates from
  `HOL-Codegenerator_Test` with ordinary and binary naturals and runs
  `checking Rust` on both. The candidate theory follows the
  [Isabelle2026 sources](https://isabelle.in.tum.de/repos/isabelle/file/Isabelle2026/src/HOL/Codegenerator_Test/Candidates.thy).

Without `ISABELLE_CARGO`, both test sessions still export code. Quick
reports each skipped crate and Slow reports each skipped compiler check.
Use the build log to distinguish skipped checks from completed ones.

```sh
isabelle build_log -v -M 'Cargo passed|Skipped Cargo|test result' Rust_Test_Quick
isabelle build_log -v -M 'Compiling isabelle_exported|skipped checking' Rust_Test_Slow
```

For [AFP document validation](https://isa-afp.org/submission/) run

```sh
isabelle build -v -o browser_info -o "document=pdf" -o "document_variants=document:outline=/proof,/ML" -D .
```

## Maintenance and license

Report issues to the [Isabelle2Rust project](https://github.com/OpenSourceVerif/Isabelle2Rust/issues).
The designated AFP maintainer is pending confirmation.

The Rust backend, tests and documentation are distributed under the
[BSD 3-Clause License](LICENSE). The same file includes the original
Isabelle copyright notice and terms for the material adapted in
[Candidates.thy](test/slow/Candidates.thy).

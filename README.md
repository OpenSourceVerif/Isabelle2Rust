# Isabelle2Rust

Isabelle2Rust generates safe Rust from executable Isabelle/HOL specifications.
Stage-1 translates Thingol into baseline Rust, and Stage-2 applies
ownership-aware source-to-source optimizations.

## 1. Environment

The project was tested with:

**Hardware and operating systems**

- Linux: Ubuntu 22.04 under WSL2, Intel Core Ultra 9 185H, 15 GiB memory
- macOS: macOS 26.5.1, Apple M5 (arm64), 16 GiB memory

**Software dependencies**

- Isabelle/HOL 2025 with the [read-only Code_Target interface](test/afp-Isabelle2025/tools/native_patch.py)
- Rust 1.94.0
- Python 3 (3.9.6 on the macOS test machine)
- OCaml: 4.11.2 on Linux; 4.14.2 on macOS (Apple Silicon)

The Rust backend uses `Code_Target.get_printings` to associate metadata with
the active Isabelle syntax registration. The [AFP installer](test/afp-Isabelle2025/setup/install.py)
applies this interface. For an existing installation, use the repository's
[patch and heap rebuild script](test/afp-Isabelle2025/setup/patch_isabelle.py)
with the [AFP configuration](test/afp-Isabelle2025/README.md) before loading Rust_Target.

## 2. Repository Structure

```text
Isabelle2Rust/
├── translate/              # Stage-1 Rust backend for Isabelle/HOL code generation
├── optimize/               # Stage-2 Rust ownership-aware code optimizer
├── test/
│   ├── HOL_Codegenerator/  # Official library-scale stress tests
│   ├── unit/               # Rule-level unit test suite
│   ├── fpp/                # Program-level test suite
│   ├── sbpf/               # Solana eBPF case study
│   └── x64/                # x86-64 semantics case study
├── evaluation/
│   ├── scripts/            # Generation, validation, and optimization scripts
│   └── results/            # Evaluation results
└── ROOT                    # Isabelle session definitions

RustLightAST/               # Generated RustLight frontend from rustlight-theories
```

The Stage 2 optimizer on `main` uses the root package of the sibling
RustLightAST checkout on `rustlight-theories` (tested at `f70ad8af`).
The earlier optimizer `d7f32a17` on `refactor/stage2` requires its matching
RustLightAST `f15c33a5`. See [Stage 2](optimize/README.md)
for the build, API and bootstrap commands. For the historical RustModule
pipeline, use Isabelle2Rust `8a0722a9` with RustLightAST `897fec38` in
a separate directory.

## 3. Installation

#### Install the system packages:

**Linux (Ubuntu / WSL2)**

```bash
sudo apt update
sudo apt install -y \
  build-essential curl git make python3 perl util-linux \
  pkg-config libjansson-dev libgmp-dev opam m4 \
  cloc time libxi6 libxtst6 libxrender1 fontconfig
```

**macOS**

#### Install the Xcode Command Line Tools and the packages through [Homebrew](https://brew.sh/):

```bash
xcode-select --install
brew install python git make perl pkg-config jansson gmp opam m4 cloc gnu-time
```

#### Install [Isabelle/HOL 2025](https://isabelle.in.tum.de/website-Isabelle2025/index.html) and add its `bin` directory to `PATH`:

**Linux**

```bash
tar -xzf Isabelle2025_linux.tar.gz -C /YOUR/PATH
echo 'export PATH="/YOUR/PATH/Isabelle2025/bin:$PATH"' >> ~/.bashrc
source ~/.bashrc
isabelle version  # Isabelle2025
```

**macOS**

```bash
tar -xzf Isabelle2025_macos.tar.gz -C /Applications
echo 'export PATH="/Applications/Isabelle2025.app/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
isabelle version  # Isabelle2025
```

#### Install the [complete AFP release for Isabelle2025](https://isa-afp.org/release/afp-2025-03-17.tar.gz), then register its theories directory on either platform:

Extract the archive and rename its directory to `afp-Isabelle2025`.

```bash
isabelle components -u /YOUR/PATH/afp-Isabelle2025/thys
```

#### Install [Rust](https://rust-lang.org/tools/install/):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
rustup toolchain install 1.94.0 --profile minimal
rustup component add clippy rustfmt --toolchain 1.94.0
rustc +1.94.0 --version         # rustc 1.94.0
cargo +1.94.0 --version         # cargo 1.94.0
cargo +1.94.0 clippy --version  # clippy 0.1.94
rustfmt +1.94.0 --version       # rustfmt 1.8.0
```

#### Install OCaml for the SBPF and x86-64 experiments:

**Linux**

```bash
opam init -y --bare
opam switch create isabelle2rust ocaml-base-compiler.4.11.2
```

**macOS**

```bash
opam init -y --bare
opam switch create isabelle2rust ocaml-base-compiler.4.14.2
```

On both platforms, activate the switch and install the libraries:

```bash
eval "$(opam env --switch=isabelle2rust)"
opam install -y ocamlfind zarith yojson

ocamlopt -version             # Linux: 4.11.2; macOS: 4.14.2
ocamlfind query zarith        # path ending in /zarith
ocamlfind query yojson        # path ending in /yojson
pkg-config --libs jansson     # contains -ljansson
export OCAML_VERSION="$(ocamlopt -version)"
```

`OCAML_VERSION` selects the version expected by the SBPF test runners.

Clone both repositories into a new workspace with the current RustLight frontend.

```bash
mkdir Isabelle2Rust-workspace
cd Isabelle2Rust-workspace
git clone -b rustlight-theories https://github.com/OpenSourceVerif/RustLightAST.git
git clone -b main https://github.com/OpenSourceVerif/Isabelle2Rust.git
cd Isabelle2Rust
make oa-frontend
make -C optimize test
```

## 4. Quick Start

Run the complete two-stage pipeline on one Isabelle theory:

```bash
make test DIR=test/example Name=RBT_Test
```

`RBT_Test` demonstrates code generation and optimization for a red-black tree.

Here, `DIR` contains the theory and `Name` is its filename without `.thy`. The command
generates and compiles the Stage-1 crate, applies Stage-2 optimization, and then
compiles the Stage-2 crate. The generated crates are written to:

```text
<DIR>/stage1/<Name>/export*/
<DIR>/stage2/<Name>/export*/
```
Omitting `Name` processes the test theories with Rust exports under `DIR`.
Run `make test-core` for Unit, FPP, the HOL smoke theory and both complete
HOL wildcard exports. This uses each theory's checked-in imports. Cargo
builds the Stage 2 optimizer in release mode and checks both generated
crates with lockfiles. The optimizer logs how many fragments it preserved
as source in each file. Compilation alone gives no semantic guarantee.

## 5. Stage-1: Code Translation

Stage-1 performs a syntax-directed translation from Thingol to baseline Rust.

```bash
make gen DIR=test/example Name=RBT_Test
```

### 5.1 Choosing a setup

Import one entry for the desired representation. [Rust_Base_Setup](translate/Rust_Base_Setup.thy)
is the default and the shared parent of every numeric family. It imports the
[Rust target](translate/Rust_Target.thy), whose [Thingol translator](translate/code_rust.ML)
handles the Rust syntax. Base supplies module placement, booleans, conditionals,
pairs and the abort protocol. It keeps Peano naturals and structural integer arithmetic.

| Entry | Natural numbers | Signed numbers |
| --- | --- | --- |
| [Rust_Base_Setup](translate/Rust_Base_Setup.thy) | Zero and successor | Structural integer constructors |
| [Rust_BigInt_Setup](translate/Rust_BigInt_Setup.thy) | BigInt with saturating subtraction | Direct BigInt for both int and integer |
| [Rust_Source_BigInt_Setup](translate/Rust_Source_BigInt_Setup.thy) | Nat wrapper | Distinct Int and Integer wrappers for separate trait implementations |
| [Rust_BigUint_Setup](translate/Rust_BigUint_Setup.thy) | BigUint | BigInt with a distinct Int wrapper |
| [Rust_Checked128_Setup](translate/Rust_Checked128_Setup.thy) | u128 | i128 with a distinct Int wrapper |
| [Rust_Dashu_Setup](translate/Rust_Dashu_Setup.thy) | UBig | IBig with a distinct Int wrapper |

**Shared numeric rules.** [Rust_Numeric_Setup](translate/Rust_Numeric_Setup.thy)
collects the mappings used by the direct BigInt, BigUint, Checked128 and
Dashu entries. [Rust_Source_Integer_BigInt_Setup](translate/Rust_Source_Integer_BigInt_Setup.thy)
provides only the signed portion of the wrapped family. It also supports
[the binary natural number export](test/HOL_Codegenerator/Generate_Binary_Nat.thy),
which supplies its own natural number representation.

**Machine words.** [Rust_Word_Setup](translate/Rust_Word_Setup.thy) extends
the numeric mappings with widths from 1 to 128 bits. Two entry theories
combine those operations with an implementation. The historical
[Rust_BigInt_WordU128_Setup](translate/Rust_BigInt_WordU128_Setup.thy) name
selects the BigUint profile. [Rust_Checked128_WordU128_Setup](translate/Rust_Checked128_WordU128_Setup.thy)
selects Checked128.

**Extending the hierarchy.** Put universally valid rules in Base. Enable a
representation-specific code equation only in the family that implements
its target operations. For example, structural integer subtraction calls
`Code_Numeral.sub`, so the reverse rewrite via integer subtraction is
enabled only by the mapped families. Extend an existing family for a
shared operation. Keep application-specific choices in the importing
theory. A new setup should correspond to a distinct reusable representation
or composition with a demonstrated caller and a regression test. The
[mapping tests](test/unit/mapping/check_setup_hierarchy.py) check the
production setup files and their direct parents. Review those edges when
changing the hierarchy. Local adapters under `test/` stay outside it.

### 5.2 Stage-1 validation

```bash
make mapping-tests
make hol-stress STAGE1_ONLY=1
make macro_sbpf STAGE1_ONLY=1
make micro_sbpf STAGE1_ONLY=1 X=10000
make x64 STAGE1_ONLY=1 X=10000
```

`mapping-tests` runs `make gen` for each mapping example and regression, then runs
the existing Rust assertions and operand checks. Run one directory with
`make mapping-tests DIR=test/regression/classes`. Each directory's `tests.mk`
lists its theories in `MAPPING_TESTS`. Use `EXPORTS.<theory>` for crates other
than the default single `export1`, `RUNTIME.<theory>.<export>` for ordered Rust
test fragments, and `PARENT.<theory>` for an AFP parent session. The same
parent selection applies to `make gen`.

The [class regression](test/regression/classes/Marker_Constraint_Test.thy)
checks classes that add laws without adding methods. Stage 1 emits instances
with their HOL constraints. For example, implementing `One` and `Zero` alone
leaves a type ineligible for `ZeroNeqOne`. A Rust provider that supplies an
instance via `code_printing` is responsible for its laws. Run the regression
with `make check-Marker_Constraint_Test DIR=test/regression/classes`.

AFP-specific code equations live
alongside their tests in [numerics](test/regression/numerics) and [types](test/regression/types).
The first run may build the required AFP parent sessions and fetch Cargo dependencies.
Set `CARGO_NET_OFFLINE=true` to use a populated Cargo cache.

`hol-stress` compiles both the standard and binary-natural wildcard exports.
By default it also optimizes and compiles both crates. The standard export
uses wrapped BigInt. The binary export keeps the HOL binary representation
of naturals. The differential tests use the BigUint profile for unbounded
naturals. SBPF runs the OCaml and Rust
exports on the same programs and instruction inputs. x64 checks both exports
against a native x86-64 CPU. Set `OCAML_VERSION` to match `ocamlopt -version`.
The x64 build accepts `X64_ISABELLE_THREADS`, `X64_ISABELLE_MAX_HEAP` and
`X64_ISABELLE_JAVA_HEAP` (heap sizes in MiB).

## 6. Stage-2: Code Optimization

Stage-2 applies ownership-aware source-to-source optimizations to the generated baseline
Rust program.

```bash
make opt DIR=test/example Name=RBT_Test
```

This command applies the complete Stage-2 pipeline to an existing Stage-1
export.

### 6.1 Implementation

| Component | Implementation |
| --- | --- |
| Code Optimization | Complete pipeline: [`cargo-opt.rs`](optimize/src/bin/cargo-opt.rs); analyses and cleanup passes: [`optimize/src/`](optimize/src/) |

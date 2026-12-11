# Change History

Major updates and significant bug fixes are recorded here, newest first.

## 2026-12-04 — Stage 2 precision on recursive data and the checked-word runtime

- Recover generic constructor arguments for last-use analysis. Keep owned accumulators on the move path, carry shared access through tuple columns and boxed matches, and expose borrowed entries at the original visibility.
- Recover unconditional copy-by-dereference evidence from raw runtime modules without modifying their contents. Preserve user-defined clone behavior and the original callable entry points.
- Validate the typed enum qualifiers supported by the companion RustLight frontend on the x64 and sBPF exports. [Acceptance and performance](optimize/ACCEPTANCE.md)

## 2026-12-03 — Stage 2 on the exported RustLight AST

- Run the default cargo-opt pipeline on the split Isabelle Parser, RL_Syntax and Printer. Resolve module and binding identities across the package. Keep source fragments outside the parser's coverage at their original positions.
- Run mutation recovery and a single last-use pass before borrow inference. Preserve callable signatures for opaque callers and function values. Include decisions and input coverage in the JSON analysis report.
- Add executable differential tests with feedback from last-use decisions and self-host checks for the optimized frontend. [Execution and dependencies](optimize/README.md) · [Acceptance and paper review](optimize/ACCEPTANCE.md)

## 2026-12-02 — Short names for explicit result annotations

- Route all three Stage 1 result annotations through module import resolution.
  Emit one import of `std::convert::identity` where its name is available.
  If a module item, another import or a local binder occupies the name, use
  the absolute path at the affected calls.
- Verified module collisions and parameter shadowing, empty-case and abort
  operands, and the syntax-only export. In the full RustLight frontend all
  1,401 annotations use the short name. Both stages round-tripped and compiled
  the 19-file corpus with the same output as the preceding frontend revision.

## 2026-12-02 — RustLight byte-text export support

- Let custom syntax printers resolve runtime type paths with the same
  collision checks used for registered mappings. The RustLight byte-string
  printer uses this for both static literals and dynamic cons operations.
- Preserve literals passed to parameters already declared as references. This
  allows Rust to coerce a byte string to a slice without an extra borrow.
  The borrow regression covers both escaped and raw byte string syntax.

## 2026-12-02 — Runtime type names and aggregate borrow analysis

- Resolve mapped runtime types and their constructors in the module that uses
  them. Emit short names for unambiguous types, including standard-library
  `Box`, and retain qualified paths when a name collides.
- Cover local and imported type collisions in the Stage 1 regression suite.
- Skip the aggregate return payload scan when no payload can contribute or
  that ownership demand has already been recorded.

## 2026-12-02 — Stage 1 translation fixes

- Use Thingol instance declarations to distinguish trait methods from standalone functions.
- Propagate required trait bounds through function and instance method calls,
  including bounds on compound types.
- Respect active code mappings when printing pairs and conditionals.
- Avoid variable capture when eta-expanding instance methods.
- Add a BigInt setup with distinct Rust types for `int` and `integer`,
  leaving `nat` independently configurable.
- Preserve hand-written `code_module` sources during Stage 2 optimization.

## 2026-11-24 — Stage 1 translation

- Preserve contextual function representations in constructors, mapped
  expressions, function bodies, closures, and case applications.
- Infer mapped argument representations from declared types.
- Resolve class instances from registered metadata and reject incompatible
  implementations mapped to the same Rust type.
- Restore mapped class methods from dictionary metadata.
- Memoize shared dictionary shape reconstruction and type comparisons.
- Indent generated Rust by block structure and print match arm bodies after `=>`.
- Retain Cargo dependency detection for optional Dashu mappings.

## 2026-11-23 — Expression parentheses

- Select parentheses for conditionals, matches, and binding blocks by Rust
  expression position.

## 2026-11-23 — Pattern variable names

- Allocate distinct names across equations and case alternatives in shared
  matches, retaining source names when available.

## 2026-11-22 — Stage-1 numeric profiles

- Add `Rust_Source_BigInt_Setup` with distinct arbitrary-precision Rust types
  for HOL `nat`, `int`, and `integer`.
- Fix intermediate overflows when computing both quotient and remainder in Checked128.
- Add `Rust_Dashu_Setup` with `dashu_int::UBig` for HOL `nat` and
  `dashu_int::IBig` for `int` and `integer`.

## 2026-10-09 — Shared RustLight parser

- Use the parser in `rustlightast` for Stage-2 parsing.

## 2026-10-01 — macOS compatibility

- Support the shared Linux/macOS build workflow with portable file locking,
  stack-limit handling, and shell commands.
- Allow configuring the Isabelle executable and additional test sessions.
- Add macOS environment and installation instructions, including OCaml 4.14.2
  for Apple Silicon.

## 2026-09-30 — Rust code generation scope and pattern fixes

- Bind all function parameters simultaneously when destructuring is required,
  preventing source bindings from shadowing pending input parameters.
- Reserve source variable names before eta expansion to avoid collisions with
  generated parameters, including lambda and case-pattern bindings.
- Preserve occupied temporary names across recursive Box pattern matching,
  including pending sibling fields and bindings from other match rows.
- Recognize adapted boolean literals in nested patterns to avoid incorrect
  fallthrough to the non-exhaustive-match fallback.
- Add `Name_Hygiene_Test.thy` with HOL expectations and six embedded Rust
  regression tests covering parameter binding, eta expansion, nested Box
  matching, boolean patterns, and existing scope behavior.

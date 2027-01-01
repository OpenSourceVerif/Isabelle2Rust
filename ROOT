chapter AFP

session Rust = HOL +
  description "Rust code generation for Isabelle/HOL"
  options [timeout = 600]
  sessions
    "HOL-Library"
  directories
    translate
    document
  theories [document = false]
    Rust_Base_Setup
    Rust_BigInt_Setup
    Rust_Source_BigInt_Setup
    Rust_BigInt_WordU128_Setup
    Rust_Checked128_WordU128_Setup
    Rust_Dashu_Setup
  theories
    Rust_Overview
  document_files
    "root.tex"

session Rust_Test_Quick in "test/quick" = Rust +
  description "Check Cargo exports, runtime semantics and rejection diagnostics"
  options [timeout = 600, document = false]
  sessions
    "HOL-Library"
  theories
    RBT_Test
    ArithmeticInt_Test
    Mapped_Subtraction_Semantics_Test
    Marker_Constraint_Test
    Exception_Generic_Order_Test
    Rejection_Test
    Target_Isolation

session Rust_Test_Slow in "test/slow" = "HOL-Library" +
  description "Check the HOL code generator candidates with both natural number representations"
  options [timeout = 1800, document = false]
  sessions
    Rust
    "HOL-Codegenerator_Test"
    "HOL-Number_Theory"
    "HOL-Data_Structures"
    "HOL-Examples"
  theories
    Candidates
    Generate
    Generate_Binary_Nat

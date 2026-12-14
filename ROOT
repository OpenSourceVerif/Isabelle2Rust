session Rust = Main +
  options [timeout = 600]
  sessions
    "HOL-Library"
  directories
    "translate"
  theories
    "translate/Rust_Base_Setup"

session "Rust-HOL-Codegenerator_Test" in "test/HOL_Codegenerator" = "HOL-Library" +
  description "Rust stress test session for a broad HOL code-generator export"
  options [timeout = 1200]
  sessions
    Rust
    "HOL-Number_Theory"
    "HOL-Data_Structures"
    "HOL-Examples"
  theories [document = false, condition = ISABELLE_CARGO]
    Candidates
    Generate
  export_files (in "stage1/Generate") [2]
    "Rust-HOL-Codegenerator_Test.Generate:code/**"

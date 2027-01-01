theory Generate
  imports
    Candidates
    "HOL-Library.AList_Mapping"
    "HOL-Library.Finite_Lattice"
    "Rust.Rust_Source_BigInt_Setup"
begin

text \<open>
  Generating and compiling all candidate equations can take several minutes.
  Keep the logical export available even without Cargo.
\<close>

export_code _ in Rust
export_code _ checking Rust?

end

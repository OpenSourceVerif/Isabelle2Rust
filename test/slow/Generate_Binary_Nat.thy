theory Generate_Binary_Nat
  imports
    Candidates
    "HOL-Library.AList_Mapping"
    "HOL-Library.Finite_Lattice"
    "HOL-Library.Code_Binary_Nat"
    "Rust.Rust_Source_Integer_BigInt_Setup"
begin

text \<open>
  Generating and compiling all candidate equations can take several minutes.
  Keep the logical export available even without Cargo.
\<close>

export_code _ in Rust
export_code _ checking Rust?

end

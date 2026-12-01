(* Author: Florian Haftmann, TU Muenchen *)

section \<open>Pervasive Rust test of the code generator with binary naturals\<close>

theory Generate_Binary_Nat
imports
  Candidates
  "HOL-Library.AList_Mapping"
  "HOL-Library.Finite_Lattice"
  "HOL-Library.Code_Binary_Nat"
  "Rust.Rust_Source_Integer_BigInt_Setup"
begin

text \<open>
  Binary-nat Rust stress-test entry point.  \<^theory>\<open>HOL-Library.Code_Binary_Nat\<close>
  changes the HOL \<^typ>\<open>nat\<close> code representation to zero-or-binary-numeral
  constructors. The signed integer setup provides distinct Rust receivers for
  HOL \<^typ>\<open>integer\<close> and \<^typ>\<open>int\<close> while preserving that representation.


  The session exports this binary-nat variant of the complete generated crate
  to the persistent Stage-1 experiment directory, where the stress target
  checks it with Cargo.
\<close>

export_code _ in Rust

end

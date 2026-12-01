theory Rust_Source_BigInt_Setup
  imports
    Rust_Source_Integer_BigInt_Setup
    "HOL-Library.Code_Target_Nat"
begin

text \<open>
  Optional arbitrary-precision profile with one Rust newtype per HOL source
  type: nat, int and integer. Distinct receiver types preserve type-class
  instance identity, including truncated natural and signed subtraction.
  Rust_BigInt_Setup remains the separate direct-BigInt profile.
\<close>

code_identifier
  code_module Code_Target_Nat \<rightharpoonup> (Rust) Arith

code_printing
  type_constructor nat \<rightharpoonup> (Rust) "crate::Rust'_Source'_BigInt::Nat"
| constant "0 :: nat" \<rightharpoonup> (Rust) "crate::Rust'_Source'_BigInt::Nat::ZERO"
| constant Code_Target_Nat.Nat \<rightharpoonup> (Rust) "!crate::Rust'_Source'_BigInt::nat'_of'_integer'(_')"
| constant Code_Numeral.nat_of_integer \<rightharpoonup> (Rust) "!crate::Rust'_Source'_BigInt::nat'_of'_integer'(_')"
| constant integer_of_nat \<rightharpoonup> (Rust) "!crate::Rust'_Source'_BigInt::integer'_of'_nat'(_')"
| constant "plus :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "+"
| constant "minus :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "-"
| constant "times :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 10 "*"
| constant "HOL.equal :: nat \<Rightarrow> _ \<Rightarrow> bool" \<rightharpoonup> (Rust) infix 4 "=="
| constant "less_eq :: nat \<Rightarrow> _ \<Rightarrow> bool" \<rightharpoonup> (Rust) infix 4 "<="
| constant "less :: nat \<Rightarrow> _ \<Rightarrow> bool" \<rightharpoonup> (Rust) infix 4 "<"

end

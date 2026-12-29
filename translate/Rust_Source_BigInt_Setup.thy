theory Rust_Source_BigInt_Setup
  imports Rust_Source_Integer_BigInt_Setup "HOL-Library.Code_Target_Nat"
begin

(* Select the third BigInt receiver, with subtraction truncated at zero. *)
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

setup \<open>
  Rust_Mapping.declare (Code_Symbol.Type_Constructor \<^type_name>\<open>nat\<close>)
    (Rust_Mapping.Carrier (Rust_Mapping.path "crate::Rust_Source_BigInt::Nat"))
  #> Rust_Mapping.zero_pattern \<^type_name>\<open>nat\<close>
\<close>

end

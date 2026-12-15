theory Rust_Numeric_Setup
  imports Rust_Common_Setup "HOL-Library.Code_Target_Nat"
begin

(* These profiles identify int with integer. Their natural types may differ.
   Register only operations whose calling convention is common to all three. *)
code_printing
  constant int_of_integer \<rightharpoonup> (Rust) "!_"
| constant integer_of_int \<rightharpoonup> (Rust) "!_"
| constant Code_Target_Nat.Nat \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::natural'(_')"
| constant Code_Numeral.nat_of_integer \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::natural'(_')"
| constant integer_of_nat \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::signed'(_')"
| constant Code_Numeral.divmod_abs \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::magnitudes'(_, _')"
| constant Code_Numeral.divmod_integer \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::floor'(_, _')"
| constant Euclidean_Rings.divmod_nat \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::unsigned'(_, _')"
| constant Code_Numeral.dup \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::double'(_')"
| constant "Bit_Operations.and :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 7 "&"
| constant "Bit_Operations.xor :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 6 "^"
| constant "Bit_Operations.or :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 5 "|"
| constant "Bit_Operations.not :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "'! _"

code_reserved (Rust) Rust_Numbers

ML \<open>
structure Rust_Numeric =
struct
  fun literals render =
    Numeral.add_code \<^const_name>\<open>Code_Numeral.Pos\<close> I render Code_Rust.target
    #> Numeral.add_code \<^const_name>\<open>Code_Numeral.Neg\<close> (~) render Code_Rust.target
end
\<close>

code_printing
  constant "HOL.equal :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infix 4 "=="
| constant "less :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infix 4 "<"
| constant "less_eq :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infix 4 "<="
| constant "divide :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::floor'(_, _').0"
| constant "modulo :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::floor'(_, _').1"

code_printing
  constant "HOL.equal :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infix 4 "=="
| constant "less :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infix 4 "<"
| constant "less_eq :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infix 4 "<="
| constant "divide :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::floor'(_, _').0"
| constant "modulo :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::floor'(_, _').1"

code_printing
  constant "HOL.equal :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infix 4 "=="
| constant "less :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infix 4 "<"
| constant "less_eq :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infix 4 "<="
| constant "divide :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::unsigned'(_, _').0"
| constant "modulo :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::unsigned'(_, _').1"

end

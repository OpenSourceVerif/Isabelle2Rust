theory Rust_BigInt_Setup
  imports Rust_Numeric_Setup
begin

(* Direct BigInt representation for all three numeric types. Use
   Rust_Source_BigInt_Setup when distinct trait receivers are needed. *)

code_printing code_module Rust_Numbers \<rightharpoonup> (Rust) \<open>
use num_bigint::BigInt;
use num_traits::Signed;

pub type Integer = BigInt;
pub type Nat = BigInt;

pub fn natural(x: Integer) -> Nat { x.max(BigInt::ZERO) }
pub fn subtract(x: Nat, y: Nat) -> Nat { if x >= y { x - y } else { Nat::ZERO } }
pub fn absolute(x: Integer) -> Integer { x.abs() }
pub fn double(x: Integer) -> Integer { x << 1usize }

pub fn unsigned(x: Nat, y: Nat) -> (Nat, Nat) {
    if y == Nat::ZERO { (Nat::ZERO, x) } else { (&x / &y, x % y) }
}
pub fn magnitudes(x: Integer, y: Integer) -> (Integer, Integer) { floor(x.abs(), y.abs()) }
pub fn floor(x: Integer, y: Integer) -> (Integer, Integer) {
    if y == BigInt::ZERO { return (BigInt::ZERO, x); }
    let q = &x / &y;
    let r = x % &y;
    if r != BigInt::ZERO && r.sign() != y.sign() { (q - 1, r + y) } else { (q, r) }
}
\<close>

setup \<open>Rust_Numeric.literals Code_Printer.literal_numeral\<close>

code_printing
  type_constructor int \<rightharpoonup> (Rust) "num'_bigint::BigInt"
| constant int_of_integer \<rightharpoonup> (Rust) "_"
| constant integer_of_int \<rightharpoonup> (Rust) "_"
| constant integer_of_nat \<rightharpoonup> (Rust) "_"
| type_constructor integer \<rightharpoonup> (Rust) "num'_bigint::BigInt"
| type_constructor nat \<rightharpoonup> (Rust) "num'_bigint::BigInt"
| constant "0 :: integer" \<rightharpoonup> (Rust) "num'_bigint::BigInt::ZERO"
| constant "1 :: integer" \<rightharpoonup> (Rust) "!num'_bigint::BigInt::from'(1u8')"
| constant "plus :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "+"
| constant "times :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 10 "*"
| constant "minus :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "-"
| constant "uminus :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "!(- _)"
| constant "abs :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::absolute'(_')"
| constant "0 :: nat" \<rightharpoonup> (Rust) "num'_bigint::BigInt::ZERO"
| constant "1 :: nat" \<rightharpoonup> (Rust) "!num'_bigint::BigInt::from'(1u8')"
| constant "plus :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "+"
| constant "times :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 10 "*"
| constant "minus :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::subtract'(_, _')"

setup \<open>
  Rust_Mapping.numeric [Rust_Mapping.BigInt] "num_bigint::BigInt" "num_bigint::BigInt"
  #> Rust_Mapping.declare (Code_Symbol.Type_Constructor \<^type_name>\<open>int\<close>)
    (Rust_Mapping.Carrier (Rust_Mapping.path "num_bigint::BigInt"))
  #> Rust_Mapping.zero_pattern \<^type_name>\<open>integer\<close>
  #> Rust_Mapping.zero_pattern \<^type_name>\<open>nat\<close>
\<close>

end

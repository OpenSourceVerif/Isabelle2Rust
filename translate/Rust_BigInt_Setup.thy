theory Rust_BigInt_Setup
  imports Rust_Numeric_Setup
begin

code_printing code_module Rust_Numbers \<rightharpoonup> (Rust) \<open>
use num_bigint::BigInt;
use num_traits::Signed;

pub type Int = BigInt;
pub type Nat = BigInt;
pub fn low(x: Int) -> u128 {
    use num_traits::ToPrimitive;
    (x & BigInt::from(u128::MAX)).to_u128().unwrap()
}
pub fn unsigned_low(x: Nat) -> u128 { low(x) }
pub fn from_bits(x: u128) -> Int { x.into() }
pub fn amount(n: Nat) -> u32 {
    use num_traits::ToPrimitive;
    n.to_u32().unwrap_or(u32::MAX)
}
pub fn natural(x: Int) -> Nat { x.max(BigInt::ZERO) }
pub fn signed(n: Nat) -> Int { n }
pub fn subtract(x: Nat, y: Nat) -> Nat { natural(x - y) }
pub fn absolute(x: Int) -> Int { x.abs() }
pub fn double(x: Int) -> Int { x << 1usize }

pub fn unsigned(x: Nat, y: Nat) -> (Nat, Nat) {
    if y == BigInt::ZERO { (BigInt::ZERO, x) } else { (&x / &y, x % y) }
}
pub fn magnitudes(x: Int, y: Int) -> (Int, Int) { unsigned(x.abs(), y.abs()) }
pub fn floor(x: Int, y: Int) -> (Int, Int) {
    if y == BigInt::ZERO { return (BigInt::ZERO, x); }
    let q = &x / &y;
    let r = x % &y;
    if r != BigInt::ZERO && r.sign() != y.sign() { (q - 1, r + y) } else { (q, r) }
}
\<close>

setup \<open>Rust_Numeric.literals Code_Printer.literal_numeral\<close>

code_printing
  type_constructor integer \<rightharpoonup> (Rust) "num'_bigint::BigInt"
| type_constructor int \<rightharpoonup> (Rust) "num'_bigint::BigInt"
| type_constructor nat \<rightharpoonup> (Rust) "num'_bigint::BigInt"
| constant "0 :: integer" \<rightharpoonup> (Rust) "num'_bigint::BigInt::ZERO"
| constant "1 :: integer" \<rightharpoonup> (Rust) "!num'_bigint::BigInt::from'(1u8')"
| constant "plus :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "+"
| constant "times :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 10 "*"
| constant "minus :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "-"
| constant "uminus :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "!(- _)"
| constant "abs :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::absolute'(_')"
| constant "0 :: int" \<rightharpoonup> (Rust) "num'_bigint::BigInt::ZERO"
| constant "1 :: int" \<rightharpoonup> (Rust) "!num'_bigint::BigInt::from'(1u8')"
| constant "plus :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "+"
| constant "times :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 10 "*"
| constant "minus :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "-"
| constant "uminus :: int \<Rightarrow> _" \<rightharpoonup> (Rust) "!(- _)"
| constant "abs :: int \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::absolute'(_')"
| constant "0 :: nat" \<rightharpoonup> (Rust) "num'_bigint::BigInt::ZERO"
| constant "1 :: nat" \<rightharpoonup> (Rust) "!num'_bigint::BigInt::from'(1u8')"
| constant "plus :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "+"
| constant "times :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 10 "*"
| constant "minus :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::subtract'(_, _')"

end

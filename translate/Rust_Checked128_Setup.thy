theory Rust_Checked128_Setup
  imports Rust_Numeric_Setup
begin

code_printing code_module Rust_Numbers \<rightharpoonup> (Rust) \<open>
pub type Int = i128;
pub type Nat = u128;
pub fn low(x: Int) -> u128 { x as u128 }
pub fn unsigned_low(n: Nat) -> u128 { n }
pub fn from_bits(n: u128) -> Int { n.try_into().expect("word exceeds i128") }
pub fn amount(n: Nat) -> u32 { n.try_into().unwrap_or(u32::MAX) }
pub fn natural(x: Int) -> Nat { x.max(0) as u128 }
pub fn signed(n: Nat) -> Int { n.try_into().expect("natural exceeds i128") }
pub fn double(x: Int) -> Int { x.checked_mul(2).unwrap() }
pub fn absolute(x: Int) -> Int { x.checked_abs().unwrap() }

pub fn unsigned(x: Nat, y: Nat) -> (Nat, Nat) {
    match x.checked_div(y) {
        None => (0, x),
        Some(q) => (q, x % y),
    }
}
pub fn magnitudes(x: Int, y: Int) -> (Int, Int) {
    let (q, r) = unsigned(x.unsigned_abs(), y.unsigned_abs());
    (signed(q), signed(r))
}

// Adjust Rust's truncating quotient only for a nonzero remainder
// opposite in sign to the divisor. This also works with MIN as divisor.
pub fn floor(x: Int, y: Int) -> (Int, Int) {
    if y == 0 { return (0, x); }
    let q = x.checked_div(y).expect("quotient exceeds i128");
    let r = x % y;
    if r != 0 && (r < 0) != (y < 0) { (q - 1, r + y) } else { (q, r) }
}
\<close>

setup \<open>Rust_Numeric.literals (fn _ => fn n =>
  let val _ = if n < ~(Integer.pow 127 2) orelse n >= Integer.pow 127 2
    then error "Rust integer literal exceeds i128" else ()
  in "(" ^ (if n < 0 then "-" else "") ^ string_of_int (abs n) ^ "i128)" end)\<close>

code_printing
  type_constructor integer \<rightharpoonup> (Rust) "i128"
| type_constructor int \<rightharpoonup> (Rust) "i128"
| type_constructor nat \<rightharpoonup> (Rust) "u128"
| constant "0 :: integer" \<rightharpoonup> (Rust) "0i128"
| constant "1 :: integer" \<rightharpoonup> (Rust) "1i128"
| constant "plus :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!i128::checked'_add'(_, _').unwrap'(')"
| constant "times :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!i128::checked'_mul'(_, _').unwrap'(')"
| constant "minus :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!i128::checked'_sub'(_, _').unwrap'(')"
| constant "uminus :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "!i128::checked'_neg'(_').unwrap'(')"
| constant "abs :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::absolute'(_')"
| constant "0 :: int" \<rightharpoonup> (Rust) "0i128"
| constant "1 :: int" \<rightharpoonup> (Rust) "1i128"
| constant "plus :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!i128::checked'_add'(_, _').unwrap'(')"
| constant "times :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!i128::checked'_mul'(_, _').unwrap'(')"
| constant "minus :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!i128::checked'_sub'(_, _').unwrap'(')"
| constant "uminus :: int \<Rightarrow> _" \<rightharpoonup> (Rust) "!i128::checked'_neg'(_').unwrap'(')"
| constant "abs :: int \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::absolute'(_')"
| constant "0 :: nat" \<rightharpoonup> (Rust) "0u128"
| constant "1 :: nat" \<rightharpoonup> (Rust) "1u128"
| constant "plus :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!u128::checked'_add'(_, _').unwrap'(')"
| constant "times :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!u128::checked'_mul'(_, _').unwrap'(')"
| constant "minus :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!u128::saturating'_sub'(_, _')"

end

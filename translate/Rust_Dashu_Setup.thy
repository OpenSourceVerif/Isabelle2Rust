theory Rust_Dashu_Setup
  imports Rust_Numeric_Setup
begin

code_printing code_module Rust_Numbers \<rightharpoonup> (Rust) \<open>
use dashu_int::{IBig, UBig};
pub fn natural(x: IBig) -> UBig { UBig::try_from(x).unwrap_or(UBig::ZERO) }
pub fn signed(x: UBig) -> IBig { x.into() }
pub fn subtract(x: UBig, y: UBig) -> UBig { if x >= y { x - y } else { UBig::ZERO } }
pub fn absolute(x: IBig) -> IBig { if x < IBig::ZERO { -x } else { x } }
pub fn double(x: IBig) -> IBig { x << 1usize }
pub fn unsigned(x: UBig, y: UBig) -> (UBig, UBig) {
    if y == UBig::ZERO { (UBig::ZERO, x) } else { (&x / &y, x % y) }
}
pub fn magnitudes(x: IBig, y: IBig) -> (IBig, IBig) {
    let (q, r) = unsigned(natural(absolute(x)), natural(absolute(y)));
    (signed(q), signed(r))
}
pub fn floor(x: IBig, y: IBig) -> (IBig, IBig) {
    if y == IBig::ZERO { return (IBig::ZERO, x); }
    let q = &x / &y;
    let r = x % &y;
    if r != IBig::ZERO && (r < IBig::ZERO) != (y < IBig::ZERO) {
        (q - IBig::ONE, r + y)
    } else { (q, r) }
}
\<close>

setup \<open>Rust_Numeric.literals (fn _ => fn n =>
  "dashu_int::IBig::from_str_radix(\"" ^ (if n < 0 then "-" else "") ^
    string_of_int (abs n) ^ "\", 10).unwrap()")\<close>

code_printing
  type_constructor integer \<rightharpoonup> (Rust) "dashu'_int::IBig"
| type_constructor int \<rightharpoonup> (Rust) "dashu'_int::IBig"
| type_constructor nat \<rightharpoonup> (Rust) "dashu'_int::UBig"
| constant "0 :: integer" \<rightharpoonup> (Rust) "dashu'_int::IBig::ZERO"
| constant "1 :: integer" \<rightharpoonup> (Rust) "dashu'_int::IBig::ONE"
| constant "plus :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "+"
| constant "times :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 10 "*"
| constant "minus :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "-"
| constant "uminus :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "!(- _)"
| constant "abs :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::absolute'(_')"
| constant "0 :: int" \<rightharpoonup> (Rust) "dashu'_int::IBig::ZERO"
| constant "1 :: int" \<rightharpoonup> (Rust) "dashu'_int::IBig::ONE"
| constant "plus :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "+"
| constant "times :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 10 "*"
| constant "minus :: int \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "-"
| constant "uminus :: int \<Rightarrow> _" \<rightharpoonup> (Rust) "!(- _)"
| constant "abs :: int \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::absolute'(_')"
| constant "0 :: nat" \<rightharpoonup> (Rust) "dashu'_int::UBig::ZERO"
| constant "1 :: nat" \<rightharpoonup> (Rust) "dashu'_int::UBig::ONE"
| constant "plus :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "+"
| constant "times :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 10 "*"
| constant "minus :: nat \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Numbers::subtract'(_, _')"

end

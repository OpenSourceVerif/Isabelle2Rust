theory Rust_Word_Setup
  imports Rust_Numeric_Setup "HOL-Library.Word"
begin

(* Width is part of the type. Reduce modulo 2^width after each operation;
   signed casts extend the high bit of the source, unsigned casts do not. *)
code_printing code_module Rust_Word \<rightharpoonup> (Rust) \<open>
use std::marker::PhantomData;
use crate::Rust_Numbers::{Int, Nat, amount, low, unsigned_low, from_bits};

pub trait WordWidth {
    const BITS: u32;
    fn len_of(_: PhantomData<Self>) -> Nat where Self: Sized { Self::BITS.into() }
}

#[derive(Clone)]
pub struct Num0;
#[derive(Clone)]
pub struct Num1;
impl WordWidth for Num0 { const BITS: u32 = 0; }
impl WordWidth for Num1 { const BITS: u32 = 1; }
macro_rules! width {
    ($name:ident, $bits:expr) => {
        #[derive(Clone)]
        pub struct $name<W>(PhantomData<W>);
        impl<W: WordWidth> WordWidth for $name<W> { const BITS: u32 = $bits; }
    }
}
width!(Bit0, W::BITS * 2);
width!(Bit1, W::BITS * 2 + 1);
width!(Signed, W::BITS);

#[repr(transparent)]
pub struct RustWord<W>(u128, PhantomData<W>);
impl<W> Copy for RustWord<W> {}
impl<W> Clone for RustWord<W> { fn clone(&self) -> Self { *self } }

fn mask(n: u32) -> u128 { u128::MAX.checked_shr(128u32.saturating_sub(n)).unwrap_or(0) }
impl<W: WordWidth> RustWord<W> {
    fn new(value: u128) -> Self {
        assert!((1..=128).contains(&W::BITS), "unsupported word width");
        Self(value & mask(W::BITS), PhantomData)
    }
    pub fn from_bigint(x: Int) -> Self { Self::new(low(x.0)) }
    fn signed(self) -> i128 {
        let s = 128 - W::BITS;
        ((self.0 << s) as i128) >> s
    }
}
pub fn to_bigint<W>(x: RustWord<W>) -> Int { Int(from_bits(x.0)) }
pub fn length<W: WordWidth>(w: PhantomData<W>) -> Nat { W::len_of(w) }
pub fn nat<W>(x: RustWord<W>) -> Nat { x.0.into() }
pub fn sint<W: WordWidth>(x: RustWord<W>) -> Int { Int(x.signed().into()) }
pub fn of_nat<W: WordWidth>(n: Nat) -> RustWord<W> { RustWord::new(unsigned_low(n)) }
pub fn cast<W, V: WordWidth>(x: RustWord<W>) -> RustWord<V> { RustWord::new(x.0) }
pub fn scast<W: WordWidth, V: WordWidth>(x: RustWord<W>) -> RustWord<V> {
    RustWord::new(x.signed() as u128)
}
pub fn zero<W: WordWidth>() -> RustWord<W> { RustWord::new(0) }
pub fn one<W: WordWidth>() -> RustWord<W> { RustWord::new(1) }
pub fn neg<W: WordWidth>(x: RustWord<W>) -> RustWord<W> { RustWord::new(x.0.wrapping_neg()) }
pub fn inv<W: WordWidth>(x: RustWord<W>) -> RustWord<W> { RustWord::new(!x.0) }
pub fn bits<W: WordWidth>(n: Nat) -> RustWord<W> { RustWord::new(mask(amount(n))) }
pub fn bit<W>(x: RustWord<W>, n: Nat) -> bool { x.0.checked_shr(amount(n)).unwrap_or(0) & 1 != 0 }

macro_rules! binary {
    ($name:ident, |$x:ident, $y:ident| $body:expr) => {
        pub fn $name<W: WordWidth>(a: RustWord<W>, b: RustWord<W>) -> RustWord<W> {
            let ($x, $y) = (a.0, b.0);
            RustWord::new($body)
        }
    }
}
binary!(add, |x, y| x.wrapping_add(y));
binary!(sub, |x, y| x.wrapping_sub(y));
binary!(mul, |x, y| x.wrapping_mul(y));
binary!(div, |x, y| x.checked_div(y).unwrap_or(0));
binary!(modulo, |x, y| x.checked_rem(y).unwrap_or(x));
binary!(and, |x, y| x & y);
binary!(or, |x, y| x | y);
binary!(xor, |x, y| x ^ y);

macro_rules! indexed {
    ($name:ident, |$n:ident, $x:ident| $body:expr) => {
        pub fn $name<W: WordWidth>(index: Nat, value: RustWord<W>) -> RustWord<W> {
            let ($n, $x) = (amount(index), value.0);
            RustWord::new($body)
        }
    }
}
indexed!(push, |n, x| x.checked_shl(n).unwrap_or(0));
indexed!(drop, |n, x| x.checked_shr(n).unwrap_or(0));
indexed!(take, |n, x| x & mask(n));
indexed!(set, |n, x| x | 1u128.checked_shl(n).unwrap_or(0));
indexed!(unset, |n, x| x & !1u128.checked_shl(n).unwrap_or(0));
indexed!(flip, |n, x| x ^ 1u128.checked_shl(n).unwrap_or(0));

pub fn eq<W>(a: RustWord<W>, b: RustWord<W>) -> bool { a.0 == b.0 }
pub fn lt<W>(a: RustWord<W>, b: RustWord<W>) -> bool { a.0 < b.0 }
pub fn le<W>(a: RustWord<W>, b: RustWord<W>) -> bool { a.0 <= b.0 }
pub fn slt<W: WordWidth>(a: RustWord<W>, b: RustWord<W>) -> bool { a.signed() < b.signed() }
pub fn sle<W: WordWidth>(a: RustWord<W>, b: RustWord<W>) -> bool { a.signed() <= b.signed() }
\<close>

code_reserved (Rust) Rust_Word

code_printing
  type_constructor word \<rightharpoonup> (Rust) "crate::Rust'_Word::RustWord<_>"
| type_constructor num0 \<rightharpoonup> (Rust) "crate::Rust'_Word::Num0"
| type_constructor num1 \<rightharpoonup> (Rust) "crate::Rust'_Word::Num1"
| type_constructor bit0 \<rightharpoonup> (Rust) "crate::Rust'_Word::Bit0<_>"
| type_constructor bit1 \<rightharpoonup> (Rust) "crate::Rust'_Word::Bit1<_>"
| type_constructor itself \<rightharpoonup> (Rust) "::std::marker::PhantomData<_>"
| constant len_of \<rightharpoonup> (Rust) "!crate::Rust'_Word::length'(_')"
| constant Pure.type \<rightharpoonup> (Rust) "::std::marker::PhantomData"
| type_class len0 \<rightharpoonup> (Rust) "crate::Rust_Word::WordWidth"

code_printing
  constant Word.Word \<rightharpoonup> (Rust) "!crate::Rust'_Word::RustWord::from'_bigint'(_')"
| constant Word.of_int \<rightharpoonup> (Rust) "!crate::Rust'_Word::RustWord::from'_bigint'(_')"
| constant Word.of_nat \<rightharpoonup> (Rust) "!crate::Rust'_Word::of'_nat'(_')"
| constant Word.the_int \<rightharpoonup> (Rust) "!crate::Rust'_Word::to'_bigint'(_')"
| constant Word.the_signed_int \<rightharpoonup> (Rust) "!crate::Rust'_Word::sint'(_')"
| constant Word.the_nat \<rightharpoonup> (Rust) "!crate::Rust'_Word::nat'(_')"
| constant Word.cast \<rightharpoonup> (Rust) "!crate::Rust'_Word::cast'(_')"
| constant Word.signed_cast \<rightharpoonup> (Rust) "!crate::Rust'_Word::scast'(_')"
| constant word_sle \<rightharpoonup> (Rust) "!crate::Rust'_Word::sle'(_, _')"
| constant word_sless \<rightharpoonup> (Rust) "!crate::Rust'_Word::slt'(_, _')"
| constant "0 :: ('a::len) word" \<rightharpoonup> (Rust) "!crate::Rust'_Word::zero'(')"
| constant "1 :: ('a::len) word" \<rightharpoonup> (Rust) "!crate::Rust'_Word::one'(')"
| constant "plus :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::add'(_, _')"
| constant "minus :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::sub'(_, _')"
| constant "times :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::mul'(_, _')"
| constant "divide :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::div'(_, _')"
| constant "modulo :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::modulo'(_, _')"
| constant "uminus :: ('a::len) word \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::neg'(_')"
| constant "HOL.equal :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::eq'(_, _')"
| constant "less :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::lt'(_, _')"
| constant "less_eq :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::le'(_, _')"
| constant "Bit_Operations.and :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::and'(_, _')"
| constant "Bit_Operations.or :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::or'(_, _')"
| constant "Bit_Operations.xor :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::xor'(_, _')"
| constant "Bit_Operations.not :: ('a::len) word \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::inv'(_')"
| constant "Bit_Operations.bit :: ('a::len) word \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::bit'(_, _')"
| constant "Bit_Operations.push_bit :: nat \<Rightarrow> ('a::len) word \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::push'(_, _')"
| constant "Bit_Operations.drop_bit :: nat \<Rightarrow> ('a::len) word \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::drop'(_, _')"
| constant "Bit_Operations.take_bit :: nat \<Rightarrow> ('a::len) word \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::take'(_, _')"
| constant "Bit_Operations.set_bit :: nat \<Rightarrow> ('a::len) word \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::set'(_, _')"
| constant "Bit_Operations.unset_bit :: nat \<Rightarrow> ('a::len) word \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::unset'(_, _')"
| constant "Bit_Operations.flip_bit :: nat \<Rightarrow> ('a::len) word \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Word::flip'(_, _')"
| constant "Bit_Operations.mask :: nat \<Rightarrow> ('a::len) word" \<rightharpoonup> (Rust) "!crate::Rust'_Word::bits'(_')"

setup \<open>
  fold (fn (k, path) => Rust_Mapping.declare (Code_Symbol.Type_Constructor k)
    (Rust_Mapping.Carrier (Rust_Mapping.path path)))
    [(\<^type_name>\<open>word\<close>, "crate::Rust_Word::RustWord"),
     (\<^type_name>\<open>num0\<close>, "crate::Rust_Word::Num0"),
     (\<^type_name>\<open>num1\<close>, "crate::Rust_Word::Num1"),
     (\<^type_name>\<open>bit0\<close>, "crate::Rust_Word::Bit0"),
     (\<^type_name>\<open>bit1\<close>, "crate::Rust_Word::Bit1"),
     (\<^type_name>\<open>itself\<close>, "::std::marker::PhantomData")]
\<close>

end

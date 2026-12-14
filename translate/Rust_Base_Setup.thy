theory Rust_Base_Setup
  imports
    Main
    "HOL-Library.Code_Target_Int"
    "HOL-Library.Code_Target_Nat"
begin

ML_file \<open>code_rust.ML\<close>

(* Keep arithmetic dependencies in one Rust module. *)
code_identifier
  code_module Nat \<rightharpoonup> (Rust) Arith
| code_module Num \<rightharpoonup> (Rust) Arith
| code_module Groups \<rightharpoonup> (Rust) Arith
| code_module Power \<rightharpoonup> (Rust) Arith
| code_module Code_Numeral \<rightharpoonup> (Rust) Arith
| code_module Int \<rightharpoonup> (Rust) Arith
| code_module Code_Target_Int \<rightharpoonup> (Rust) Arith
| code_module Code_Target_Nat \<rightharpoonup> (Rust) Arith

(* Code.abort is a primitive with two protocol arguments. Its Rust printing
   is handled in Code_Rust: dynamic literal messages need decoding, the delayed
   argument must stay unevaluated, and the result may have a function type.
   A generic mixfix printer cannot express those evaluation/typing boundaries.
   Keep a registration for target projection, and reject accidental fallback to
   the generic syntax path instead of silently printing an incomplete macro. *)
setup \<open>
  Code_Target.set_printings (Code_Symbol.Constant
    (\<^const_name>\<open>Code.abort\<close>,
      [(Code_Rust.target, SOME (Code_Printer.complex_const_syntax
        (2, fn _ => fn _ => fn _ => fn _ => fn _ => fn _ =>
          error "Code.abort must use the Rust protocol printer")))]))
\<close>

(* Booleans and conditionals *)
code_printing
  type_constructor bool \<rightharpoonup>
    (Rust) "bool"
| constant False \<rightharpoonup>
    (Rust) "false"
| constant True \<rightharpoonup>
    (Rust) "true"

code_printing
  constant Not \<rightharpoonup>
    (Rust) "'! _"
| constant HOL.conj \<rightharpoonup>
    (Rust) infixl 3 "&&"
| constant HOL.disj \<rightharpoonup>
    (Rust) infixl 2 "||"
| constant HOL.If \<rightharpoonup>
    (Rust) "!if _ { _ } else { _ }"

code_reserved (Rust) bool

(* Products *)
code_printing
  type_constructor "Product_Type.prod" \<rightharpoonup>
    (Rust) "!(_, _)"
| constant "Product_Type.Pair" \<rightharpoonup>
    (Rust) "!(_, _)"

(* Distinct receivers preserve type-class instances for nat, int and integer.
   Nat subtraction truncates at zero. Int and Integer retain signed subtraction. *)

code_printing code_module Rust_Source_BigInt \<rightharpoonup> (Rust) \<open>
use num_bigint::BigInt;
use num_traits::Signed as _;

// Fields stay private so external clients cannot violate Nat's invariant.
#[repr(transparent)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Nat(pub(crate) BigInt);

#[repr(transparent)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Integer(pub(crate) BigInt);

// Code_Target_Int uses Int as a code constructor and in patterns.
#[repr(transparent)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Int(pub(crate) Integer);

macro_rules! wrapper_operations {
    ($name:ident, $payload:ty, $normalize:expr) => {
        impl $name {
            pub const ZERO: Self = Self(<$payload>::ZERO);
            pub fn from_bigint(value: BigInt) -> Self { Self(($normalize)(value)) }
            pub fn into_bigint(self) -> BigInt { self.0.into() }
        }
        impl std::ops::Add for $name {
            type Output = Self;
            fn add(self, rhs: Self) -> Self { Self(self.0 + rhs.0) }
        }
        impl std::ops::Mul for $name {
            type Output = Self;
            fn mul(self, rhs: Self) -> Self { Self(self.0 * rhs.0) }
        }
    };
}
wrapper_operations!(Nat, BigInt, |x: BigInt| if x < BigInt::ZERO { BigInt::ZERO } else { x });
wrapper_operations!(Integer, BigInt, |x: BigInt| x);
wrapper_operations!(Int, Integer, |x: BigInt| Integer::from_bigint(x));
impl From<Integer> for BigInt {
    fn from(value: Integer) -> BigInt { value.0 }
}

impl std::ops::Sub for Nat {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        if self.0 <= rhs.0 { Self::ZERO } else { Self(self.0 - rhs.0) }
    }
}
macro_rules! signed_operations {
    ($name:ident) => {
        impl std::ops::Sub for $name {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self { Self(self.0 - rhs.0) }
        }
        impl std::ops::Neg for $name {
            type Output = Self;
            fn neg(self) -> Self { Self(-self.0) }
        }
        impl std::ops::BitAnd for $name {
            type Output = Self;
            fn bitand(self, rhs: Self) -> Self { Self(self.0 & rhs.0) }
        }
        impl std::ops::BitOr for $name {
            type Output = Self;
            fn bitor(self, rhs: Self) -> Self { Self(self.0 | rhs.0) }
        }
        impl std::ops::BitXor for $name {
            type Output = Self;
            fn bitxor(self, rhs: Self) -> Self { Self(self.0 ^ rhs.0) }
        }
        impl std::ops::Not for $name {
            type Output = Self;
            fn not(self) -> Self { Self(!self.0) }
        }
    };
}
signed_operations!(Int);
signed_operations!(Integer);

pub fn integer_of_int(value: Int) -> Integer { value.0 }
pub fn nat_of_integer(value: Integer) -> Nat { Nat::from_bigint(value.0) }
pub fn integer_of_nat(value: Nat) -> Integer { Integer(value.0) }
pub fn duplicate(value: Integer) -> Integer { Integer(value.0 << 1usize) }
pub fn abs_integer(value: Integer) -> Integer { Integer(value.0.abs()) }
pub fn divmod_abs(a: Integer, b: Integer) -> (Integer, Integer) {
    let a = a.0.abs();
    let b = b.0.abs();
    if b == BigInt::ZERO {
        (Integer::ZERO, Integer(a))
    } else {
        (Integer(&a / &b), Integer(a % b))
    }
}
\<close>

code_reserved (Rust) Rust_Source_BigInt

code_printing
  type_constructor int \<rightharpoonup> (Rust) "crate::Rust'_Source'_BigInt::Int"
| type_constructor integer \<rightharpoonup> (Rust) "crate::Rust'_Source'_BigInt::Integer"

code_printing
  constant "0 :: integer" \<rightharpoonup> (Rust) "crate::Rust'_Source'_BigInt::Integer::ZERO"
| constant int_of_integer \<rightharpoonup> (Rust) "crate::Rust'_Source'_BigInt::Int"
| constant integer_of_int \<rightharpoonup> (Rust) "!crate::Rust'_Source'_BigInt::integer'_of'_int'(_')"

setup \<open>
let
  fun print_source_integer literals k =
    "crate::Rust_Source_BigInt::Integer::from_bigint(" ^
      Code_Printer.literal_numeral literals k ^ ")"
in
  Numeral.add_code \<^const_name>\<open>Code_Numeral.Pos\<close> I print_source_integer "Rust"
  #> Numeral.add_code \<^const_name>\<open>Code_Numeral.Neg\<close> (~) print_source_integer "Rust"
end
\<close>

code_printing
  constant "plus :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "+"
| constant "minus :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 9 "-"
| constant "times :: integer \<Rightarrow> _ \<Rightarrow> _" \<rightharpoonup> (Rust) infixl 10 "*"
| constant "uminus :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "!(- _)"
| constant "HOL.equal :: integer \<Rightarrow> _ \<Rightarrow> bool" \<rightharpoonup> (Rust) infix 4 "=="
| constant "less_eq :: integer \<Rightarrow> _ \<Rightarrow> bool" \<rightharpoonup> (Rust) infix 4 "<="
| constant "less :: integer \<Rightarrow> _ \<Rightarrow> bool" \<rightharpoonup> (Rust) infix 4 "<"
| constant Code_Numeral.dup \<rightharpoonup> (Rust) "!crate::Rust'_Source'_BigInt::duplicate'(_')"
| constant Code_Numeral.divmod_abs \<rightharpoonup> (Rust) "!crate::Rust'_Source'_BigInt::divmod'_abs'(_, _')"
| constant "abs :: integer \<Rightarrow> _" \<rightharpoonup> (Rust) "!crate::Rust'_Source'_BigInt::abs'_integer'(_')"
| constant "Bit_Operations.and :: integer \<Rightarrow> integer \<Rightarrow> integer" \<rightharpoonup> (Rust) infixl 7 "&"
| constant "Bit_Operations.or :: integer \<Rightarrow> integer \<Rightarrow> integer" \<rightharpoonup> (Rust) infixl 5 "|"
| constant "Bit_Operations.xor :: integer \<Rightarrow> integer \<Rightarrow> integer" \<rightharpoonup> (Rust) infixl 6 "^"
| constant "Bit_Operations.not :: integer \<Rightarrow> integer" \<rightharpoonup> (Rust) "'! _"

(* The wildcard export also requests this helper directly, including inputs
   that are not numeral literals. Compute through the signed target type. *)
lemma source_bigint_sub_code [code]:
  "Code_Numeral.sub m n = integer_of_num m - integer_of_num n"
  unfolding integer_of_num_def
  by (rule integer_eqI; simp only: Code_Numeral.sub.rep_eq minus_integer.rep_eq int_of_integer_numeral)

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

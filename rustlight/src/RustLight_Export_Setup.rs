use num_bigint::*;
use num_traits::sign::Signed as _;

use crate::Arith::char_of_nat;
use crate::Arith::nat_of_char;

pub fn frontend_byte (n: BigInt) -> u8 {
    char_of_nat(n.clone())
}

pub fn frontend_byte_value (b: u8) -> BigInt {
    nat_of_char(b.clone())
}

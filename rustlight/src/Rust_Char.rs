// @isabelle2rust:raw_code_module

use num_bigint::BigInt;

pub fn from_bits(b0: bool, b1: bool, b2: bool, b3: bool,
                 b4: bool, b5: bool, b6: bool, b7: bool) -> u8 {
    (b0 as u8) | ((b1 as u8) << 1) | ((b2 as u8) << 2) | ((b3 as u8) << 3)
      | ((b4 as u8) << 4) | ((b5 as u8) << 5) | ((b6 as u8) << 6) | ((b7 as u8) << 7)
}

pub fn low_byte(value: BigInt) -> u8 {
    // Bitwise AND uses the infinite two's-complement representation.
    u8::try_from(value & BigInt::from(255u8)).expect("low eight bits fit u8")
}


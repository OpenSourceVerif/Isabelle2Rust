// @isabelle2rust:raw_code_module

use crate::Bytes::List;
use crate::RustLight::Option as HolOption;
use num_bigint::BigInt;

fn option<T>(value: Option<T>) -> HolOption<T> {
    match value { Some(x) => HolOption::Some(x), None => HolOption::None }
}

pub fn checked(n: BigInt) -> HolOption<u64> { option(u64::try_from(n).ok()) }
pub fn next(i: u64) -> HolOption<u64> { option(i.checked_add(1)) }

pub fn at<T: Clone>(mut xs: List<T>, mut i: u64) -> HolOption<T> {
    while let Some(x) = xs.pop() {
        if i == 0 { return HolOption::Some(x); }
        i -= 1;
    }
    HolOption::None
}


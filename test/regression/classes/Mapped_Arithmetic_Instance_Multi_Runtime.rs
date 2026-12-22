use isabelle_exported::Mapped_Arithmetic_Instance_Test as code;
use isabelle_exported::Rust_Numbers::Int;
use num_bigint::{BigInt, BigUint};

#[test]
fn primitive_impls_support_generic_arithmetic_across_modules() {
    let signed = (BigInt::ZERO, (BigInt::from(-4),
        (BigInt::from(-6), (BigInt::from(9), BigInt::from(37)))));
    assert_eq!(code::integer_arithmetic((-3).into(), 2.into(), 2u32.into()), signed);
    let (Int(z), (Int(a), (Int(m), (Int(p), Int(n))))) =
        code::int_arithmetic(Int((-3).into()), Int(2.into()), 2u32.into());
    assert_eq!((z, (a, (m, (p, n)))), signed);
    assert_eq!(code::nat_arithmetic(3u32.into(), 2u32.into(), 3u32.into()),
        (BigUint::ZERO, (8u32.into(), (6u32.into(), (27u32.into(), 37u32.into())))));
}

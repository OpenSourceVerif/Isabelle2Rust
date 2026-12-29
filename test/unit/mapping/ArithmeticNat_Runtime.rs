use isabelle_exported::ArithmeticNat_Test::{nat_clamp, nat_delta, nat_to_integer, nat_zero};
use num_bigint::BigInt;

#[test]
fn direct_bigint_clamps_negative_integers_and_keeps_large_naturals() {
    let n = BigInt::from(1u8) << 160usize;
    let zero: BigInt = nat_zero();
    assert_eq!(nat_clamp(-n.clone()), zero);
    assert_eq!(nat_to_integer(n.clone()), n);
    assert_eq!(nat_delta(n.clone(), BigInt::from(1u8)), n - 1u8);
}

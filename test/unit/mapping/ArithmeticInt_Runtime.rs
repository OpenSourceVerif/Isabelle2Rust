use isabelle_exported::ArithmeticInt_Test::{int_affine, int_from_integer, int_to_integer};
use num_bigint::BigInt;

#[test]
fn direct_bigint_preserves_signed_values_across_int_and_integer() {
    let n = BigInt::from(-1) << 160usize;
    let i: BigInt = int_from_integer(n.clone());
    assert_eq!(int_to_integer(i.clone()), n);
    assert_eq!(int_affine(i, BigInt::from(2)), 3 * n + 5);
}

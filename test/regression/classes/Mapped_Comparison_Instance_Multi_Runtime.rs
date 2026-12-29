use isabelle_exported::Mapped_Comparison_Instance_Test as code;
use isabelle_exported::Rust_Numbers::Int;
use num_bigint::{BigInt, BigUint};

#[test]
fn mapped_comparison_impls_are_available_across_modules() {
    let x = BigInt::from(-3);
    let y = BigInt::from(2);
    let expected = (false, (true, (true, (x.clone(), y.clone()))));
    assert_eq!((*code::integer_comparison(x.clone()))(y.clone()), expected);
    let (eq, (lt, (le, (Int(min), Int(max))))) = (*code::int_comparison(Int(x)))(Int(y));
    assert_eq!((eq, (lt, (le, (min, max)))), expected);
    let one = BigUint::from(1u32);
    assert_eq!((*code::nat_comparison(one.clone()))(one.clone()),
        (true, (false, (true, (one.clone(), one)))));
}

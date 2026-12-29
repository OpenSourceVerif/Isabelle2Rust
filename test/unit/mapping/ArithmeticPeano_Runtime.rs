use isabelle_exported::Arith::Nat::{Suc, ZeroNat};
use isabelle_exported::ArithmeticPeano_Test::peano_delta;

#[test]
fn base_keeps_structural_naturals() {
    let two = Suc(Box::new(Suc(Box::new(ZeroNat))));
    let one = Suc(Box::new(ZeroNat));
    assert!(matches!(peano_delta(two, one), Suc(n) if matches!(*n, ZeroNat)));
}

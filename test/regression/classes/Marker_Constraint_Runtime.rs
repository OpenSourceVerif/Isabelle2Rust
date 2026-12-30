use isabelle_exported::MarkerConstraint::{
    Cell, Nat, One, Zero, ZeroNeqOne, natural_bit, select_bit,
};

#[derive(Clone)]
struct Single;

impl Zero for Single {
    fn zero() -> Self {
        Single
    }
}

impl One for Single {
    fn one() -> Self {
        Single
    }
}

// A second implementation makes the inferred argument ambiguous if the
// generated code grants ZeroNeqOne solely from the two parent traits.
trait Check<Kind> {
    fn check() {}
}
impl<T> Check<()> for T {}
impl<T: ZeroNeqOne> Check<u8> for T {}

#[test]
fn marker_needs_its_own_instance() {
    <Single as Check<_>>::check();
    <Cell<Single> as Check<_>>::check();
    for bit in [false, true] {
        assert!(matches!(select_bit::<Single>(bit), Cell::Cell(Single)));
    }
}

#[test]
fn marker_lifts_through_registered_instances() {
    fn require_marker<T: ZeroNeqOne>() {}
    require_marker::<Nat>();
    require_marker::<Cell<Nat>>();
    assert!(matches!(natural_bit(true), Cell::Cell(Nat::Suc(_))));
}

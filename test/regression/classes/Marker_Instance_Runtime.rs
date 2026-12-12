use isabelle_exported::MarkerInstance::{self as code, Collapsed, Nat, Shell};

// The second impl makes the inferred argument ambiguous if a marker leaks.
trait AmbiguousIfMarker<A> {
    fn probe() {}
}
impl<T> AmbiguousIfMarker<()> for T {}
impl<T: code::ZeroNeqOne> AmbiguousIfMarker<u8> for T {}

#[test]
fn parent_traits_do_not_imply_the_marker() {
    let _ = <Collapsed as AmbiguousIfMarker<_>>::probe;
    let _ = <Shell<Collapsed> as AmbiguousIfMarker<_>>::probe;
    for b in [false, true] {
        assert!(matches!(code::weak_bit::<Collapsed>(b), Collapsed::Only));
        assert!(matches!(
            code::weak_result(b),
            Shell::Shell(Collapsed::Only)
        ));
    }
}

#[test]
fn registered_instances_remain_usable() {
    assert!(matches!(code::nat_bit(false), Nat::ZeroNata));
    assert!(matches!(
        code::lifted::<Nat>(true),
        Shell::Shell(Nat::Suc(_))
    ));
}

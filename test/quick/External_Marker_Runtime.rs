use isabelle_exported::ExternalMarker::{Nat, nat_switch};

#[test]
fn external_parent_instance() {
    assert!(nat_switch(Nat::ZeroNat));
}

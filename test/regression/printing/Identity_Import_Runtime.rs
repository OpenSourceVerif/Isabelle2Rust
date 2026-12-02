use isabelle_exported::{Consumer, Local, Plain};

#[test]
fn short_name_and_shadowing_in_one_module() {
    let source = include_str!("../src/Plain.rs");
    assert_eq!(source.matches("use ::std::convert::identity;").count(), 1);
    assert!(source
        .lines()
        .any(|line| line.trim_start().starts_with("identity::<")));
    assert!(source.contains("::std::convert::identity::<"));
    assert_eq!(Plain::plain_pair(true), (true, true));
    assert_eq!(Plain::shadow_pair(true), (true, false));
}

#[test]
fn same_named_module_item_and_import() {
    for source in [
        include_str!("../src/Local.rs"),
        include_str!("../src/Consumer.rs"),
    ] {
        assert!(!source.contains("use ::std::convert::identity;"));
        assert!(source.contains("::std::convert::identity::<"));
    }
    assert_eq!(Local::local_pair(true), (false, true));
    assert_eq!(Consumer::imported_pair(true), (true, false));
}

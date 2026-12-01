// Run against the Stage-1 crate exported by Mapped_Type_Import_Test.
use isabelle_exported::{Consumer, Local, Plain, Runtime};

#[test]
fn imports_the_runtime_type_once_in_an_unambiguous_module() {
    let _: Runtime::List = Plain::plain(true);
    let source = include_str!("../src/Plain.rs");
    assert_eq!(source.matches("crate::Runtime::List").count(), 1);
    assert!(source.contains("use crate::Runtime::List;"));
    assert!(source.contains("List::new("));
}

#[test]
fn preserves_local_and_cross_module_collisions() {
    let _: (Local::List, Runtime::List) = Local::local_pair(false);
    let _: (Local::List, Runtime::List) = Consumer::imported_pair(true);
    let local = include_str!("../src/Local.rs");
    let consumer = include_str!("../src/Consumer.rs");
    for source in [local, consumer] {
        assert!(!source.contains("use crate::Runtime::List;"));
        assert!(source.contains("crate::Runtime::List::new("));
    }
    assert!(!consumer.contains("use crate::Local::List;"));
    assert!(consumer.contains("crate::Local::List"));
}

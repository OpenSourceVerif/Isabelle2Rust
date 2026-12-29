use isabelle_exported::Code_Test_Rust::gcd_test;

fn main() {
    assert!(gcd_test(), "generated Rust disagrees with the HOL smoke tests");
}

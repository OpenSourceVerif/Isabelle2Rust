use isabelle_exported::MappedComparison as code;

fn check_pair(x: Operand, y: Operand) {
    let expected = (x == y, (x < y, (x <= y, (x.clone().min(y.clone()), x.clone().max(y.clone())))));
    assert_eq!(code::comparison_result(x, y), expected);
}

#[test]
fn native_dictionary_comparisons_cover_nonnegative_values() {
    for x in 0u32..10 {
        for y in 0u32..10 {
            check_pair(Operand::from(x), Operand::from(y));
        }
    }
}

#[test]
fn native_dictionary_comparisons_keep_arbitrary_precision() {
    let huge = Operand::from(1u8) << 200usize;
    for x in [Operand::from(0u8), huge.clone(), huge.clone() + 1u8] {
        for y in [huge.clone() - 1u8, huge.clone(), huge.clone() + 2u8] {
            check_pair(x.clone(), y);
        }
    }
}

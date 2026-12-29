use isabelle_exported::MappedArithmetic as code;

fn check_arithmetic(x: Operand, y: Operand, n: u32) {
    let expected = (
        Operand::ZERO,
        (x.clone() + y.clone() + x.clone(),
         (x.clone() * y.clone(), (x.pow(n), Operand::from(37u8)))),
    );
    assert_eq!(code::arithmetic_result(x, y, n.into()), expected);
}

#[test]
fn native_dictionary_operations_cover_zero_and_small_values() {
    for x in 0u32..6 {
        for y in 0u32..6 {
            for n in 0u32..5 {
                check_arithmetic(Operand::from(x), Operand::from(y), n);
            }
        }
    }
}

#[test]
fn native_dictionary_operations_preserve_arbitrary_precision() {
    let huge = Operand::from(1u8) << 200usize;
    for n in 0u32..4 {
        check_arithmetic(huge.clone(), huge.clone() + 1u8, n);
    }
}

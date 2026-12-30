MAPPING_TESTS := ArithmeticPeano_Test ArithmeticSourceBigInt_Test \
                 ArithmeticInt_Test ArithmeticNat_Test ArithmeticDashu_Test \
                 ArithmeticChecked128_Test Checked128_Divmod_Test \
                 WordBigInt_Test WordChecked128_Test

EXPORTS.ArithmeticChecked128_Test := arithmetic_checked128_test
RUNTIME.ArithmeticPeano_Test.export1 := ArithmeticPeano_Runtime.rs
RUNTIME.ArithmeticNat_Test.export1 := ArithmeticNat_Runtime.rs
RUNTIME.ArithmeticInt_Test.export1 := ArithmeticInt_Runtime.rs

CHECK_MAPPING_OUTPUT = python3 "$(DIR)/check_setup_hierarchy.py"

MAPPING_TESTS := Abort_Native_Operand_Test Exception_Generic_Order_Test

RUNTIME.Abort_Native_Operand_Test.export1 := Abort_Native_Operand_Runtime.rs
RUNTIME.Exception_Generic_Order_Test.export1 := Exception_Generic_Order_Runtime.rs

# A formatted panic with a literal second argument also passes the runtime
# checks, but would make the entire stub opaque to RustLight.
CHECK_MAPPING_OUTPUT = grep -Fq '::std::panic::panic_any(' \
  "$(DIR)/stage1/Exception_Generic_Order_Test/export1/src/ExceptionGenerics.rs"

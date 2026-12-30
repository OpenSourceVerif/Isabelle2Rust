MAPPING_TESTS := Mapped_Arithmetic_Instance_Test Mapped_Comparison_Instance_Test \
                 Mapped_Subtraction_Semantics_Test Structural_Subtraction_Test Marker_Constraint_Test

# Only the first and third exports include signed operations. The fourth
# uses the theory's module name and has its own integration test.
EXPORTS.Mapped_Arithmetic_Instance_Test := export1 export2 export3 export4
RUNTIME.Mapped_Arithmetic_Instance_Test.export1 := Mapped_Arithmetic_Instance_Runtime.rs Mapped_Arithmetic_Instance_Signed_Runtime.rs
RUNTIME.Mapped_Arithmetic_Instance_Test.export2 := Mapped_Arithmetic_Instance_Runtime.rs Mapped_Natural_Operand.rs
RUNTIME.Mapped_Arithmetic_Instance_Test.export3 := $(RUNTIME.Mapped_Arithmetic_Instance_Test.export1)
RUNTIME.Mapped_Arithmetic_Instance_Test.export4 := Mapped_Arithmetic_Instance_Multi_Runtime.rs

EXPORTS.Mapped_Comparison_Instance_Test := export1 export2 export3 export4
RUNTIME.Mapped_Comparison_Instance_Test.export1 := Mapped_Comparison_Instance_Runtime.rs Mapped_Comparison_Instance_Signed_Runtime.rs
RUNTIME.Mapped_Comparison_Instance_Test.export2 := Mapped_Comparison_Instance_Runtime.rs Mapped_Natural_Operand.rs
RUNTIME.Mapped_Comparison_Instance_Test.export3 := $(RUNTIME.Mapped_Comparison_Instance_Test.export1)
RUNTIME.Mapped_Comparison_Instance_Test.export4 := Mapped_Comparison_Instance_Multi_Runtime.rs

EXPORTS.Mapped_Subtraction_Semantics_Test := export1 export2 export3 export4
RUNTIME.Mapped_Subtraction_Semantics_Test.export1 := Mapped_Subtraction_Semantics_Runtime.rs Mapped_Subtraction_Semantics_Nat_Runtime.rs
RUNTIME.Mapped_Subtraction_Semantics_Test.export2 := Mapped_Subtraction_Semantics_Runtime.rs Mapped_Subtraction_Semantics_Int_Runtime.rs
RUNTIME.Mapped_Subtraction_Semantics_Test.export3 := Mapped_Subtraction_Semantics_Runtime.rs Mapped_Subtraction_Semantics_Integer_Runtime.rs
RUNTIME.Mapped_Subtraction_Semantics_Test.export4 := $(RUNTIME.Mapped_Subtraction_Semantics_Test.export1) \
    Mapped_Subtraction_Semantics_Int_Runtime.rs Mapped_Subtraction_Semantics_Integer_Runtime.rs

RUNTIME.Structural_Subtraction_Test.export1 := Structural_Subtraction_Runtime.rs
EXPORTS.Marker_Constraint_Test := export1 export2
RUNTIME.Marker_Constraint_Test.export1 := Marker_Constraint_Runtime.rs

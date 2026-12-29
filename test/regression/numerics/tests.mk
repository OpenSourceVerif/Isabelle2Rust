MAPPING_TESTS := AFP_Divmod_Checked128_Test AFP_Divmod_Equations_Test \
                 AFP_Field_Modulus_Test AFP_Integer_Checked128_Test AFP_Integer_Equations_Test \
                 PAC_Character_Equations_Test PAC_Literal_Equations_Test

PARENT.AFP_Divmod_Checked128_Test := Polynomial_Interpolation
PARENT.AFP_Divmod_Equations_Test := Polynomial_Interpolation
PARENT.AFP_Field_Modulus_Test := Berlekamp_Zassenhaus
PARENT.AFP_Integer_Checked128_Test := Affine_Arithmetic
PARENT.AFP_Integer_Equations_Test := Affine_Arithmetic
PARENT.PAC_Character_Equations_Test := PAC_Checker
PARENT.PAC_Literal_Equations_Test := PAC_Checker

RUNTIME.AFP_Divmod_Checked128_Test.export1 := AFP_Divmod_Checked128_Runtime.rs
RUNTIME.AFP_Divmod_Equations_Test.export1 := AFP_Divmod_Equations_Runtime.rs
RUNTIME.AFP_Field_Modulus_Test.export1 := AFP_Field_Modulus_Runtime.rs
RUNTIME.AFP_Integer_Checked128_Test.export1 := AFP_Integer_Checked128_Runtime.rs
RUNTIME.AFP_Integer_Equations_Test.export1 := AFP_Integer_Equations_Runtime.rs
RUNTIME.PAC_Character_Equations_Test.export1 := PAC_Character_Equations_Runtime.rs

MAPPING_TESTS := ADS_List_Equations_Test MFOTL_String_Equations_Test

PARENT.ADS_List_Equations_Test := ADS_Functor
PARENT.MFOTL_String_Equations_Test := MFOTL_Checker

# The literal converter is compiled separately from the comparison tests.
EXPORTS.MFOTL_String_Equations_Test := export1 export2
RUNTIME.MFOTL_String_Equations_Test.export1 := MFOTL_String_Equations_Runtime.rs
RUNTIME.ADS_List_Equations_Test.export1 := ADS_List_Equations_Runtime.rs

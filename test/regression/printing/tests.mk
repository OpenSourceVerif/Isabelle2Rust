MAPPING_TESTS := Raw_Tuple_If_Test Runtime_Sign_Collision_Test Runtime_Type_Names_Test \
                 Empty_Case_Test Case_Operand_Test Conditional_Operand_Test

EXPORTS.Raw_Tuple_If_Test := export1 export2
EXPORTS.Runtime_Type_Names_Test := export1 export2 export3 export4 export5 export6

# The sixth export combines all five collision probes.
RUNTIME.Runtime_Type_Names_Test.export6 := Runtime_Type_Names_Runtime.rs
RUNTIME.Empty_Case_Test.export1 := Empty_Case_Runtime.rs
RUNTIME.Case_Operand_Test.export1 := Case_Operand_Runtime.rs
RUNTIME.Conditional_Operand_Test.export1 := Conditional_Operand_Runtime.rs

CHECK_MAPPING_OUTPUT = python3 "$(DIR)/check_operand_parentheses.py" \
  "$(DIR)/stage1/Conditional_Operand_Test/export1/src/Conditional_Operand_Test.rs" \
  "$(DIR)/stage1/Case_Operand_Test/export1/src/CaseOperand.rs"

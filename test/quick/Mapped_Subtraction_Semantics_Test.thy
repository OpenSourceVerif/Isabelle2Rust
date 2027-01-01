theory Mapped_Subtraction_Semantics_Test
  imports Rust_Test "Rust.Rust_BigUint_Setup"
begin

text \<open>
  A single polymorphic subtraction operation is instantiated at nat, int and
  integer. Its dictionary must preserve truncated natural subtraction and signed
  integer subtraction even in the same export. The observations expose only
  Booleans, so runtime checks do not assume a particular numeric representation.
  Separate exports check each native implementation. The mixed
  export exercises all three independent receivers together.
  Large literals exceed both 64-bit and 128-bit ranges.
\<close>

definition check_differences ::
  "('a::{minus,equal} \<times> 'a \<times> 'a) list \<Rightarrow> bool list"
  where "check_differences cases = map (\<lambda>(x,y,z). x - y = z) cases"

definition natural_cases :: "bool \<Rightarrow> bool list"
  where "natural_cases reverse_order = check_differences
    (let cases = [(1::nat,2,0), (0,1,0), (4,4,0), (7,2,5),
       (1361129467683753853853498429727072845824,1,
        1361129467683753853853498429727072845823),
       (1,1361129467683753853853498429727072845824,0)]
     in if reverse_order then rev cases else cases)"

definition int_cases :: "bool \<Rightarrow> bool list"
  where "int_cases reverse_order = check_differences
    (let cases = [(1::int,2,-1), (0,1,-1), (-4,-1,-3), (7,-2,9),
       (1361129467683753853853498429727072845824,1,
        1361129467683753853853498429727072845823),
       (1,1361129467683753853853498429727072845824,
        -1361129467683753853853498429727072845823)]
     in if reverse_order then rev cases else cases)"

definition integer_cases :: "bool \<Rightarrow> bool list"
  where "integer_cases reverse_order = check_differences
    (let cases = [(1::integer,2,-1), (0,1,-1), (-4,-1,-3), (7,-2,9),
       (1361129467683753853853498429727072845824,1,
        1361129467683753853853498429727072845823),
       (1,1361129467683753853853498429727072845824,
        -1361129467683753853853498429727072845823)]
     in if reverse_order then rev cases else cases)"

lemma subtraction_observations:
  "natural_cases False = replicate 6 True"
  "natural_cases True = replicate 6 True"
  "int_cases False = replicate 6 True"
  "int_cases True = replicate 6 True"
  "integer_cases False = replicate 6 True"
  "integer_cases True = replicate 6 True"
  by (eval)+

export_code natural_cases in Rust module_name MappedSubtraction
export_code int_cases in Rust module_name MappedSubtraction
export_code integer_cases in Rust module_name MappedSubtraction
export_code natural_cases int_cases integer_cases in Rust module_name MappedSubtraction

external_file "Mapped_Subtraction_Semantics_Runtime.rs"
external_file "Mapped_Subtraction_Semantics_Nat_Runtime.rs"
external_file "Mapped_Subtraction_Semantics_Int_Runtime.rs"
external_file "Mapped_Subtraction_Semantics_Integer_Runtime.rs"

ML \<open>
  val _ = Rust_Test.check \<^theory>
    [("export1", [\<^path>\<open>Mapped_Subtraction_Semantics_Runtime.rs\<close>, \<^path>\<open>Mapped_Subtraction_Semantics_Nat_Runtime.rs\<close>]),
     ("export2", [\<^path>\<open>Mapped_Subtraction_Semantics_Runtime.rs\<close>, \<^path>\<open>Mapped_Subtraction_Semantics_Int_Runtime.rs\<close>]),
     ("export3", [\<^path>\<open>Mapped_Subtraction_Semantics_Runtime.rs\<close>, \<^path>\<open>Mapped_Subtraction_Semantics_Integer_Runtime.rs\<close>]),
     ("export4", [\<^path>\<open>Mapped_Subtraction_Semantics_Runtime.rs\<close>, \<^path>\<open>Mapped_Subtraction_Semantics_Nat_Runtime.rs\<close>, \<^path>\<open>Mapped_Subtraction_Semantics_Int_Runtime.rs\<close>, \<^path>\<open>Mapped_Subtraction_Semantics_Integer_Runtime.rs\<close>])]
\<close>

end

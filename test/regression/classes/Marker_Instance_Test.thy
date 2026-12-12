theory Marker_Instance_Test
  imports Rust_Base_Setup
begin

text \<open>Both operations exist, but the extra axiom of zero_neq_one fails.\<close>
datatype collapsed = Only

instantiation collapsed :: zero
begin
definition zero_collapsed :: collapsed where "zero_collapsed = Only"
instance ..
end

instantiation collapsed :: one
begin
definition one_collapsed :: collapsed where "one_collapsed = Only"
instance ..
end

lemma collapsed_zero_one: "(0::collapsed) = 1"
  by (simp add: zero_collapsed_def one_collapsed_def)

text \<open>The marker instance has a stronger premise than either parent.\<close>
datatype 'a shell = Shell 'a

instantiation shell :: (zero) zero
begin
definition zero_shell :: "'a shell" where "zero_shell = Shell 0"
instance ..
end

instantiation shell :: (one) one
begin
definition one_shell :: "'a shell" where "one_shell = Shell 1"
instance ..
end

instance shell :: (zero_neq_one) zero_neq_one
  by standard (simp add: zero_shell_def one_shell_def)

definition weak_bit :: "bool \<Rightarrow> 'a::{zero,one}" where
  "weak_bit b = (if b then 1 else 0)"

definition weak_result :: "bool \<Rightarrow> collapsed shell" where
  "weak_result b = weak_bit b"

definition nat_bit :: "bool \<Rightarrow> nat" where
  "nat_bit b = of_bool b"

definition lifted :: "bool \<Rightarrow> 'a::zero_neq_one shell" where
  "lifted b = of_bool b"

export_code weak_result nat_bit lifted in Rust module_name MarkerInstance

end

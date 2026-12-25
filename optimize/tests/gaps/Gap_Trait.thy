theory Gap_Trait
  imports Main "Rust.Rust_Base_Setup"
begin
class copy =
  fixes copy_element :: "'a \<Rightarrow> 'a"
definition touch :: "'a::copy \<Rightarrow> 'a" where
  "touch a = copy_element a"
definition twice_copy :: "'a::copy \<Rightarrow> 'a \<times> 'a" where
  "twice_copy a = (copy_element a, a)"
export_code twice_copy in Rust
end

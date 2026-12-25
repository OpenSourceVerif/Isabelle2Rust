theory Gap_Copy
  imports Main "Rust.Rust_Base_Setup"
begin
class copy =
  fixes copy_element :: "'a \<Rightarrow> 'a"
definition touch :: "'a::copy \<Rightarrow> 'a" where
  "touch a = copy_element a"
definition dup :: "'a \<Rightarrow> 'a \<times> 'a" where
  "dup a = (a, a)"
definition call_dup :: "bool \<Rightarrow> bool \<times> bool" where
  "call_dup x = dup x"
export_code touch dup call_dup in Rust
end

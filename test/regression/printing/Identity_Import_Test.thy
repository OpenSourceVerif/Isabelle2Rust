theory Identity_Import_Test
  imports Rust_Base_Setup
begin

definition mapped_pair :: "'a \<Rightarrow> 'b \<Rightarrow> 'a \<times> 'b" where
  "mapped_pair a b = (a, b)"
code_printing constant mapped_pair \<rightharpoonup> (Rust) "!(_, _)"

definition plain_pair :: "bool \<Rightarrow> bool \<times> bool" where
  "plain_pair b = mapped_pair b b"
definition shadow_pair :: "bool \<Rightarrow> bool \<times> bool" where
  "shadow_pair identity = mapped_pair identity False"

definition user_identity :: "bool \<Rightarrow> bool" where "user_identity b = (\<not> b)"
definition local_pair :: "bool \<Rightarrow> bool \<times> bool" where
  "local_pair b = mapped_pair (user_identity b) b"
definition imported_pair :: "bool \<Rightarrow> bool \<times> bool" where
  "imported_pair b = mapped_pair b (user_identity b)"

code_identifier
  constant plain_pair \<rightharpoonup> (Rust) Plain.plain_pair
| constant shadow_pair \<rightharpoonup> (Rust) Plain.shadow_pair
| constant user_identity \<rightharpoonup> (Rust) Local.identity
| constant local_pair \<rightharpoonup> (Rust) Local.local_pair
| constant imported_pair \<rightharpoonup> (Rust) Consumer.imported_pair

export_code plain_pair shadow_pair local_pair imported_pair in Rust
end

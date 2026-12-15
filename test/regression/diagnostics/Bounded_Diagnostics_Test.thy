theory Bounded_Diagnostics_Test
  imports Rust_Base_Setup
begin

text \<open>
  The Rust backend reports the symbol without rendering the statement.
  Exporting this function exercises the ordinary diagnostic path.
\<close>
definition diagnostic_boolean :: "bool \<Rightarrow> bool" where
  "diagnostic_boolean b = (\<not> b)"

export_code diagnostic_boolean in Rust module_name BoundedDiagnostics

end

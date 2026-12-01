theory Mapped_Type_Import_Test
  imports Rust_Base_Setup
begin

datatype adapted = Adapt bool
datatype source_list = Cell bool

code_printing code_module Runtime \<rightharpoonup> (Rust) \<open>
#[derive(Clone)]
pub struct List(bool);
impl List {
    pub fn new(x: bool) -> Self { Self(x) }
}
\<close> for type_constructor adapted constant Adapt

setup \<open>Code_Rust.map_runtime_type
  {tyco = \<^type_name>\<open>adapted\<close>, arity = 0, path = "crate::Runtime::List",
   calls = [(\<^const_name>\<open>Adapt\<close>, "new", 1)]}\<close>

definition plain :: "bool \<Rightarrow> adapted" where "plain x = Adapt x"
definition local_pair :: "bool \<Rightarrow> source_list \<times> adapted" where
  "local_pair x = (Cell x, Adapt x)"
definition imported_pair :: "bool \<Rightarrow> source_list \<times> adapted" where
  "imported_pair x = (Cell x, Adapt x)"

code_identifier
  type_constructor source_list \<rightharpoonup> (Rust) Local.List
| constant Cell \<rightharpoonup> (Rust) Local.Cell
| constant plain \<rightharpoonup> (Rust) Plain.plain
| constant local_pair \<rightharpoonup> (Rust) Local.local_pair
| constant imported_pair \<rightharpoonup> (Rust) Consumer.imported_pair

export_code plain local_pair imported_pair in Rust

end

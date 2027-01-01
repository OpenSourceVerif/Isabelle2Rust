theory Marker_Constraint_Test
  imports Rust_Test "Rust.Rust_Base_Setup"
begin

text \<open>A class with no new operations can still impose an axiom.
  The lifted instance requires the axiom on the element type.\<close>

datatype 'a cell = Cell 'a

instantiation cell :: (zero) zero
begin
definition zero_cell :: "'a cell" where "zero_cell = Cell 0"
instance ..
end

instantiation cell :: (one) one
begin
definition one_cell :: "'a cell" where "one_cell = Cell 1"
instance ..
end

instance cell :: (zero_neq_one) zero_neq_one
  by standard (simp add: zero_cell_def one_cell_def)

definition select_bit :: "bool \<Rightarrow> 'a::{zero,one} cell" where
  "select_bit b = (if b then 1 else 0)"

definition strong_bit :: "bool \<Rightarrow> 'a::zero_neq_one cell" where
  "strong_bit b = of_bool b"

definition natural_bit :: "bool \<Rightarrow> nat cell" where
  "natural_bit b = strong_bit b"

export_code select_bit natural_bit strong_bit in Rust module_name MarkerConstraint

text \<open>A subclass still needs the parent when the implementation
  of that parent is supplied by the user.\<close>

class has_switch = zero_neq_one +
  fixes has_switch :: "'a \<Rightarrow> bool"

instantiation nat :: has_switch
begin
definition has_switch_nat :: "nat \<Rightarrow> bool" where "has_switch_nat n = True"
instance ..
end

definition apply_switch :: "'a::has_switch \<Rightarrow> bool" where
  "apply_switch n = has_switch n"

definition nat_switch :: "nat \<Rightarrow> bool" where
  "nat_switch n = apply_switch n"

code_printing class_instance nat :: zero_neq_one \<rightharpoonup> (Rust) -

code_printing code_module External_Marker \<rightharpoonup> (Rust) \<open>
use crate::ExternalMarker::{Nat, ZeroNeqOne};
impl ZeroNeqOne for Nat {}
\<close> for constant nat_switch

export_code natural_bit nat_switch apply_switch in Rust module_name ExternalMarker

external_file "Marker_Constraint_Runtime.rs"
external_file "External_Marker_Runtime.rs"

ML \<open>
  val _ = Rust_Test.check \<^theory>
    [("export1", [\<^path>\<open>Marker_Constraint_Runtime.rs\<close>]),
     ("export2", [\<^path>\<open>External_Marker_Runtime.rs\<close>])]
\<close>

end

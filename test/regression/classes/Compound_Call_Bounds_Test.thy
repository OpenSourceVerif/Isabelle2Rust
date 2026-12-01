theory Compound_Call_Bounds_Test
  imports "Rust.Rust_Base_Setup"
begin

datatype 'a box_val = BoxVal 'a

class mark_op =
  fixes fast_mark :: "'a \<Rightarrow> bool"
    and eq_mark :: "'a \<Rightarrow> bool"

instantiation box_val :: (type) mark_op
begin
definition fast_mark_box_val :: "'a box_val \<Rightarrow> bool" where
  "fast_mark_box_val b = True"
definition eq_mark_box_val :: "'a box_val \<Rightarrow> bool" where
  "eq_mark_box_val b = True"
instance ..
end

lemma eq_mark_box_val_exec [code]:
  "eq_mark (BoxVal x) = HOL.equal x x"
  by (simp add: eq_mark_box_val_def HOL.equal_class.equal_eq)

definition poly_mark :: "'a::mark_op \<Rightarrow> bool" where
  "poly_mark x = (fast_mark x \<and> eq_mark x)"

definition activate_box :: "bool \<Rightarrow> bool" where
  "activate_box b = poly_mark (BoxVal b)"

definition check_compound :: "'a list \<Rightarrow> bool" where
  "check_compound xs = fast_mark (BoxVal xs)"

definition hop1 :: "'a \<Rightarrow> bool" where
  "hop1 x = fast_mark (BoxVal x)"

definition hop2 :: "'a \<Rightarrow> bool" where
  "hop2 x = hop1 x"

definition eq_hop1 :: "'a \<Rightarrow> bool" where
  "eq_hop1 x = eq_mark (BoxVal x)"

definition eq_hop2 :: "'a \<Rightarrow> bool" where
  "eq_hop2 x = eq_hop1 x"

definition eq_compound :: "'a list \<Rightarrow> bool" where
  "eq_compound xs = eq_mark (BoxVal xs)"

code_printing code_module CompoundBounds_Assertions \<rightharpoonup> (Rust) \<open>
#[cfg(test)]
mod tests {
    use crate::CompoundBoundsProbe::*;

    #[test]
    fn specialized_call_does_not_require_an_unreachable_dictionary() {
        assert!(check_compound::<bool>(List::Nil));
        assert!(hop2(true));
    }

    #[test]
    fn executable_bounds_flow_through_two_calls() {
        assert!(eq_hop2(true));
    }
}
\<close> for constant check_compound

export_code poly_mark activate_box check_compound hop2 eq_hop2
  in Rust module_name CompoundBoundsProbe

definition polymorphic_equal :: "'a::equal \<Rightarrow> 'a \<Rightarrow> bool" where
  "polymorphic_equal x y = HOL.equal x y"

definition list_equal_evidence :: "'a::equal list \<Rightarrow> bool" where
  "list_equal_evidence xs = polymorphic_equal xs xs"

export_code poly_mark activate_box eq_compound list_equal_evidence
  in Rust module_name CompoundBoundsWithEvidence

definition forward_compound :: "'a list \<Rightarrow> bool" where
  "forward_compound xs = eq_compound xs"

code_printing code_module CompoundResidual_Assertions \<rightharpoonup> (Rust) \<open>
#[cfg(test)]
mod tests {
    use crate::CompoundBoundsResidual::*;

    impl Equal for List<bool> {
        fn equal(left: Self, right: Self) -> bool {
            matches!((left, right), (List::Nil, List::Nil))
        }
    }

    #[test]
    fn an_external_impl_discharges_the_compound_predicate() {
        assert!(forward_compound::<bool>(List::Nil));
    }
}
\<close> for constant forward_compound

code_printing class_instance list :: equal \<rightharpoonup> (Rust) -

export_code poly_mark activate_box forward_compound
  in Rust module_name CompoundBoundsResidual

end

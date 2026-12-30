theory Structural_Subtraction_Test
  imports Rust_Base_Setup
begin

text \<open>With structural integers, subtracting two positive numbers calls
  Code_Numeral.sub. Rewriting that helper to integer subtraction would
  re-enter the same operation with unchanged arguments.\<close>

definition difference_is :: "'a::{minus,equal} \<Rightarrow> 'a \<Rightarrow> 'a \<Rightarrow> bool" where
  "difference_is x y z = (x - y = z)"

definition check_structural_subtraction :: bool where
  "check_structural_subtraction =
    (difference_is (1::nat) 2 0 \<and>
     difference_is (1::int) 2 (-1) \<and>
     difference_is (1::integer) 2 (-1) \<and>
     difference_is (7::integer) 2 5 \<and>
     difference_is (-4::integer) (-1) (-3) \<and>
     difference_is (6::integer) 6 0)"

export_code check_structural_subtraction in Rust

end

theory Rust_MFOTL_String_Setup
  imports "MFOTL_Checker.Event_Data"
begin

(* Use the original lifted equations on lists of eight-bit characters. *)
lemma rust_string8_compare [code]:
  "HOL.equal (Abs_string8 x) (Abs_string8 y) = HOL.equal x y"
  "(Abs_string8 x \<le> Abs_string8 y) = ord_class.lexordp_eq x y"
  "(Abs_string8 x < Abs_string8 y) = ord_class.lexordp x y"
  by (simp_all add: equal_string8.rep_eq less_string8.rep_eq less_eq_string8.rep_eq Abs_string8_inverse)

declare string8_literal.abs_eq[code]

end

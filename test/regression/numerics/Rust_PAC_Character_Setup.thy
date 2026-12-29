theory Rust_PAC_Character_Setup
  imports "PAC_Checker.PAC_Checker_Synthesis"
begin

(* Cancel the preprocessing redirection before expanding the conversion. *)
declare uint32_of_char_def[code_unfold del]
declare uint32_of_char_def[symmetric, code]

lemma rust_literal_codes [code]:
  "unsafe_asciis_of_literal' s = String.asciis_of_literal s"
  by (simp only: unsafe_asciis_of_literal'_def[symmetric] unsafe_asciis_of_literal_def)

end

theory Rust_Finite_Field_Integer_Setup
  imports "Berlekamp_Zassenhaus.Finite_Field_Record_Based"
begin

lemma rust_field_remainder [code]:
  "mod_nonneg_pos x p =
    (if 0 \<le> x \<and> 0 < p then x mod p
     else Code.abort (STR ''mod_nonneg_pos requires a nonnegative dividend and positive modulus'')
       (\<lambda>_. mod_nonneg_pos x p))"
  by (simp add: mod_nonneg_pos_def Code.abort_def)

end

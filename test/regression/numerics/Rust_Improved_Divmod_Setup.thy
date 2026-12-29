theory Rust_Improved_Divmod_Setup
  imports "Polynomial_Interpolation.Improved_Code_Equations"
begin

lemma rust_divmod_domain [code]:
  "divmod_abs' x y =
    (if x \<ge> 0 \<and> y \<ge> 0 then Code_Numeral.divmod_abs x y
     else Code.abort (STR ''divmod_abs requires nonnegative arguments'')
       (\<lambda>_. divmod_abs' x y))"
  by (simp add: divmod_abs'_def Code.abort_def)

end

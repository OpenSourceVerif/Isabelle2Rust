theory Rust_Optimize_Integer_Setup
  imports "Affine_Arithmetic.Optimize_Integer" "HOL-Library.Log_Nat"
    "HOL-Library.Power_By_Squaring"
begin

lemma rust_afp_power_integer_code:
  "power_integer a n = integer_of_int (int_of_integer a ^ nat_of_integer n)"
  by (rule integer_eqI; simp only: power_integer.rep_eq power_int_def
      int_of_integer_integer_of_int nat_of_integer.rep_eq)

lemmas [code] = rust_afp_power_integer_code[unfolded power_by_squaring[symmetric]]

lemma rust_afp_log2_integer_code:
  "log2_integer a = integer_of_int (bitlen (abs (int_of_integer a) div 2))"
proof -
  have magnitude: "log2 x = bitlen (abs x div 2)" for x
  proof (cases "x = 0")
    case True
    then show ?thesis by (simp add: log2_def log_def)
  next
    case False
    have step: "bitlen (abs x) = bitlen (abs x div 2) + 1"
      using False by (subst compute_bitlen) simp
    show ?thesis
      using step False by (simp add: bitlen_alt_def log2_def log_def ln_real_def)
  qed
  show ?thesis by (rule integer_eqI; simp add: log2_integer.rep_eq magnitude)
qed

(* Divide before negating so even the most negative bounded value is safe. *)
lemma rust_log2_bounded [code]:
  "log2_integer a = (let x = int_of_integer a in
    integer_of_int (bitlen (if x < 0 then -(x div 2) - x mod 2 else x div 2)))"
proof -
  have "abs x div 2 = (if x < 0 then -(x div 2) - x mod 2 else x div 2)" for x :: int
    by (auto simp: abs_if; presburger)
  then show ?thesis by (simp only: rust_afp_log2_integer_code Let_def)
qed

end

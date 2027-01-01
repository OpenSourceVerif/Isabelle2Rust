theory Target_Isolation
  imports "Rust.Rust_Target"
begin

text \<open>
  Registering Rust must leave evaluation and the other serializers intact.
  Compare the same HOL constants in Main and after loading the target.
\<close>

lemma evaluation_after_registration: "(7::nat) - 9 = 0"
  by eval

ML \<open>
  let
    val roots = [\<^const_name>\<open>List.rev\<close>, \<^const_name>\<open>List.append\<close>]
    fun result target ctxt =
      Code_Target.produce_code ctxt false roots target "Isolation" NONE [] |> fst
    fun eq_file ((p, x), (q, y)) = p = q andalso Bytes.eq (x, y)
    val main = Proof_Context.init_global \<^theory>\<open>Main\<close>
    fun check target =
      if eq_list eq_file
          (result target main, result target \<^context>)
      then () else error ("Rust registration changed output for " ^ target)
  in List.app check ["SML", "OCaml", "Haskell", "Scala", "Eval"] end
\<close>

end

theory Rejection_Test
  imports "Rust.Rust_BigInt_Setup"
begin

text \<open>
  The direct BigInt profile identifies the two target representations.
  Two independent implementations of the same trait would overlap.
\<close>

definition one_like :: "'a::one \<Rightarrow> 'a" where "one_like x = 1"
definition one_int :: "int \<Rightarrow> int" where "one_int x = one_like x"
definition one_integer :: "integer \<Rightarrow> integer" where "one_integer x = one_like x"

ML \<open>
  val _ =
    (case Exn.capture (fn () =>
        Code_Target.produce_code \<^context> false
          [\<^const_name>\<open>one_int\<close>, \<^const_name>\<open>one_integer\<close>]
          Code_Rust.target "Overlap" NONE []) () of
      Exn.Exn (ERROR msg) =>
        if msg = "Conflicting Rust receivers for Groups.one: Int.int and Code_Numeral.integer"
        then () else error ("Unexpected rejection: " ^ msg)
    | Exn.Exn exn => Exn.reraise exn
    | Exn.Res _ => error "Expected overlapping BigInt implementations")
\<close>

end

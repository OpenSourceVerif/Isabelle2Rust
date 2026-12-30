theory Rust_Base_Setup
  imports Rust_Target
    "HOL-Library.Code_Target_Int"
begin

(* Base is the standalone Peano entry and the shared parent of the
   numeric adapters. Keep nat structural and retain the decreasing code
   equations for Code_Numeral.sub. *)

(* Keep arithmetic dependencies in one Rust module. *)
code_identifier
  code_module Nat \<rightharpoonup> (Rust) Arith
| code_module Num \<rightharpoonup> (Rust) Arith
| code_module Groups \<rightharpoonup> (Rust) Arith
| code_module Power \<rightharpoonup> (Rust) Arith
| code_module Code_Numeral \<rightharpoonup> (Rust) Arith
| code_module Int \<rightharpoonup> (Rust) Arith
| code_module Code_Target_Int \<rightharpoonup> (Rust) Arith
| code_module Code_Target_Nat \<rightharpoonup> (Rust) Arith

(* Code.abort is a primitive with two protocol arguments. Its Rust printing
   is handled in Code_Rust: dynamic literal messages need decoding, the delayed
   argument must stay unevaluated, and the result may have a function type.
   A generic mixfix printer cannot express those evaluation/typing boundaries.
   Keep a registration for target projection, and reject accidental fallback to
   the generic syntax path instead of silently printing an incomplete macro. *)
setup \<open>
  Code_Target.set_printings (Code_Symbol.Constant
    (\<^const_name>\<open>Code.abort\<close>,
      [(Code_Rust.target, SOME (Code_Printer.complex_const_syntax
        (2, fn _ => fn _ => fn _ => fn _ => fn _ => fn _ =>
          error "Code.abort must use the Rust protocol printer")))]))
\<close>

(* Booleans and conditionals *)
code_printing
  type_constructor bool \<rightharpoonup>
    (Rust) "bool"
| constant False \<rightharpoonup>
    (Rust) "false"
| constant True \<rightharpoonup>
    (Rust) "true"

code_printing
  constant Not \<rightharpoonup>
    (Rust) "'! _"
| constant HOL.conj \<rightharpoonup>
    (Rust) infixl 3 "&&"
| constant HOL.disj \<rightharpoonup>
    (Rust) infixl 2 "||"
| constant HOL.If \<rightharpoonup>
    (Rust) "!if _ { _ } else { _ }"

code_reserved (Rust) bool

(* Products *)
code_printing
  type_constructor "Product_Type.prod" \<rightharpoonup>
    (Rust) "!(_, _)"
| constant "Product_Type.Pair" \<rightharpoonup>
    (Rust) "!(_, _)"

setup \<open>
  Rust_Mapping.declare (Code_Symbol.Type_Constructor \<^type_name>\<open>prod\<close>) Rust_Mapping.Tuple
  #> Rust_Mapping.declare (Code_Symbol.Constant \<^const_name>\<open>Product_Type.Pair\<close>)
    (Rust_Mapping.Operation Rust_Mapping.Pair)
  #> Rust_Mapping.declare (Code_Symbol.Constant \<^const_name>\<open>HOL.If\<close>)
    (Rust_Mapping.Operation Rust_Mapping.Conditional)
  #> Rust_Mapping.declare (Code_Symbol.Constant \<^const_name>\<open>Code.abort\<close>)
    (Rust_Mapping.Operation Rust_Mapping.Abort)
  #> Rust_Mapping.declare (Code_Symbol.Type_Constructor \<^type_name>\<open>bool\<close>)
    (Rust_Mapping.Carrier (Rust_Mapping.path "bool"))
\<close>

(* A wildcard export may request sub on arbitrary num arguments. Adapters
   with a mapped integer subtraction can evaluate it via that operation.
   This equality is intentionally inactive here. Structural integer minus
   calls sub on positive inputs, so enabling it here would create a cycle. *)
lemma source_bigint_sub_code:
  "Code_Numeral.sub m n = integer_of_num m - integer_of_num n"
  unfolding integer_of_num_def
  by (rule integer_eqI; simp only: Code_Numeral.sub.rep_eq minus_integer.rep_eq int_of_integer_numeral)

end

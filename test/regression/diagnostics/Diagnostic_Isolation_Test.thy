theory Diagnostic_Isolation_Test
  imports Main
begin

text \<open>
  Install the target locally to exercise failure of a registered printer
  and of diagnostic output handlers independently of Rust_Base_Setup.
\<close>

ML \<open>
structure Diagnostic_Probe =
struct
  exception Printer_Failure;
  exception Sink_Failure;
end;
\<close>

ML_file \<open>../../../translate/code_rust.ML\<close>

code_printing
  type_constructor bool \<rightharpoonup> (Rust) "bool"
| constant True \<rightharpoonup> (Rust) "true"
| constant False \<rightharpoonup> (Rust) "false"

definition diagnostic_identity :: "bool \<Rightarrow> bool" where
  "diagnostic_identity b = b"
definition diagnostic_primitive :: "bool \<Rightarrow> bool" where
  "diagnostic_primitive b = b"
definition diagnostic_failure :: "bool \<Rightarrow> bool" where
  "diagnostic_failure b = diagnostic_primitive b"

setup \<open>
  Code_Target.set_printings (Code_Symbol.Constant
    (\<^const_name>\<open>diagnostic_primitive\<close>,
      [(Code_Rust.target, SOME (Code_Printer.complex_const_syntax
        (1, fn _ => fn _ => fn _ => fn _ => fn _ => fn _ =>
          raise Diagnostic_Probe.Printer_Failure)))]))
\<close>

ML \<open>
local
  val failed = Unsynchronized.ref ([]: string list);
  fun check label b = if b then () else failed := label :: !failed;
  fun produce c = Code_Target.produce_code \<^context> false [c]
    "Rust" "DiagnosticIsolation" NONE [];
  val good = \<^const_name>\<open>diagnostic_identity\<close>;
  val bad = \<^const_name>\<open>diagnostic_failure\<close>;
  fun capture c = Exn.capture produce c;
  val _ = check "original printer exception"
    (case capture bad of Exn.Exn Diagnostic_Probe.Printer_Failure => true | _ => false);

  (* Output handlers are restored even if the probe raises. Restrict faults to
     the backend's own messages, leaving unrelated Isabelle output untouched. *)
  fun with_failing_sink fault warning_sink f =
    let
      val sink = if warning_sink then Private_Output.warning_fn else Private_Output.tracing_fn;
      val original = !sink;
      val called = Unsynchronized.ref false;
      val prefix = if warning_sink then "RUST-STMT-CRASH" else "[Thingol]";
      val _ = sink := (fn ss =>
        if exists (String.isPrefix prefix) ss then
          (called := true; raise fault)
        else original ss);
      val result = Exn.capture f ();
      val _ = sink := original;
    in (Exn.release result, !called) end;
  val (success, trace_called) = with_failing_sink Diagnostic_Probe.Sink_Failure false (fn () => capture good);
  val _ = check "tracing sink failure"
    (trace_called andalso (case success of Exn.Res _ => true | _ => false));
  val (failure, warning_called) = with_failing_sink Diagnostic_Probe.Sink_Failure true (fn () => capture bad);
  val _ = check "warning sink preserves original printer exception"
    (warning_called andalso
      (case failure of Exn.Exn Diagnostic_Probe.Printer_Failure => true | _ => false));
  val (interrupted, interrupt_called) =
    with_failing_sink Exn.Interrupt_Break false (fn () => capture good);
  val _ = check "diagnostic interrupt propagates"
    (interrupt_called andalso
      (case interrupted of Exn.Exn Exn.Interrupt_Break => true | _ => false));
  val _ = if null (!failed) then ()
    else error ("diagnostic isolation failures: " ^ commas (rev (!failed)));
in
  val _ = writeln "Diagnostic isolation: sink failures and original exception passed";
end
\<close>

text \<open>
  Compile an exported crate after restoring both output handlers.
  The resulting identity function is the ordinary Rust bool-to-bool function.
\<close>
export_code diagnostic_identity in Rust module_name DiagnosticIsolation

end

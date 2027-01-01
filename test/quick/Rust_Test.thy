theory Rust_Test
  imports "Rust.Rust_Target"
begin

ML \<open>
structure Rust_Test =
struct

(* Inspect the actual files registered by export_code in the current theory.
   Never search a previous build directory for a matching crate. *)
fun check thy cases =
  let
    val files = Generated_Files.get_files thy
    val paths = map (Path.implode o #path) files
    fun crate path =
      (case space_explode "/" path of
        "code" :: name :: _ :: _ => name
      | _ => error ("Unexpected export path " ^ quote path))
    val actual = sort_strings (distinct (op =) (map crate paths))
    val expected = sort_strings (map fst cases)
    val _ =
      if actual = expected then ()
      else error ("Expected crates " ^ commas_quote expected ^ ", got " ^ commas_quote actual)

    fun check_crate (name, tests) =
      let
        val label = Context.theory_base_name thy ^ "/" ^ name
        val prefix = Code_Target.code_path (Path.basic name)
        fun require file =
          ignore (Generated_Files.get_file thy (Path.binding (prefix + file, Position.none)))
        val _ = List.app require
          [\<^path>\<open>Cargo.toml\<close>, \<^path>\<open>src/lib.rs\<close>]
        val sources = map (File.read o Path.append (Resources.master_directory thy)) tests
        fun run dir =
          let
            val root = dir + prefix
            val _ = files |> filter (fn file => crate (Path.implode (#path file)) = name)
              |> List.app (Generated_Files.write_file dir)
            val _ = Isabelle_System.make_directory (root + \<^path>\<open>tests\<close>)
            val _ = File.write (root + \<^path>\<open>tests/runtime.rs\<close>) (cat_lines sources)
            val result =
              Bash.script
                \<^verbatim>\<open>env -u RUSTC_BOOTSTRAP "$ISABELLE_CARGO" test --test runtime\<close>
              |> Bash.cwd root |> Bash.redirect |> Isabelle_System.bash_process
            val _ = Process_Result.print result
          in
            if Process_Result.ok result then writeln ("Cargo passed for " ^ label)
            else error ("Cargo failed for " ^ label)
          end
      in
        if getenv "ISABELLE_CARGO" = "" then
          warning ("Skipped Cargo build and runtime assertions for " ^ label ^
            " (ISABELLE_CARGO unset)")
        else Isabelle_System.with_tmp_dir "rust_test" run
      end
  in List.app check_crate cases end

end
\<close>

end

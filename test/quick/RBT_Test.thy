theory RBT_Test
  imports Rust_Test "HOL-Library.RBT_Impl" "Rust.Rust_Base_Setup"
begin

text \<open>Check the colour invariant and the full red-black tree predicate.\<close>

export_code RBT_Impl.inv1 RBT_Impl.is_rbt in Rust

external_file "RBT_Runtime.rs"

ML \<open>
  val _ = Rust_Test.check \<^theory>
    [("export1", [\<^path>\<open>RBT_Runtime.rs\<close>])]
\<close>

end

section \<open>Exporting a Rust library\<close>

theory Rust_Overview
  imports "Rust_Base_Setup"
begin

text \<open>
  Import one setup in a theory whose session has access to \<^verbatim>\<open>Rust\<close>.
  The setup registers the target and supplies the mappings for the code
  generator described in the Isabelle code generation manual. A client
  theory can use the structural representation of natural numbers.
\<close>

definition distance :: "nat \<Rightarrow> nat \<Rightarrow> nat" where
  "distance x y = (if x < y then y - x else x - y)"

export_code distance in Rust module_name Distance

text \<open>
  The first anonymous export of this theory creates a library under
  \<^verbatim>\<open>code/export1\<close>. Use the following commands from the entry directory
  to retrieve it. Only the final command needs a Rust toolchain.
\<close>

text \<open>
  \begin{verbatim}
  isabelle build -d . Rust
  isabelle export -d . -x 'Rust.Rust_Overview:code/export1/**' \
    -p 3 -O distance Rust
  cargo build --manifest-path distance/Cargo.toml
  \end{verbatim}
\<close>

text \<open>
  The library root declares the generated modules. In Rust, the function is
  available as \<^verbatim>\<open>isabelle_exported::Distance::distance\<close>.
  A named \<^verbatim>\<open>file_prefix\<close> replaces the automatic export directory.
  The module name controls Rust namespaces independently of the path.
\<close>

section \<open>Choosing a representation\<close>

text \<open>
  \<^verbatim>\<open>Rust_Base_Setup\<close> keeps the structural equations. For large inputs,
  use a numeric setup. The BigUint profile implements natural subtraction
  with truncation at zero. Its wrapper for HOL \<^typ>\<open>int\<close> keeps class instances
  separate from those for \<^typ>\<open>integer\<close>. The Source BigInt profile also gives
  natural numbers their own wrapper. Direct BigInt can cause overlapping
  Rust trait implementations if an export uses the same class on multiple
  source types. Such exports are rejected.
\<close>

text \<open>
  Checked128 requires intermediate results to fit in the chosen machine
  types. The two word profiles support widths from 1 to 128 bits. Recursive
  structures and functions can exhaust the Rust stack. The translation
  does not prove resource bounds or the correctness of foreign mappings.
\<close>

section \<open>Checking generated code\<close>

text \<open>
  Set \<^verbatim>\<open>ISABELLE_CARGO\<close> to the Cargo executable before using
  \<^verbatim>\<open>export_code distance checking Rust\<close>. This checks the generated
  library in a temporary directory. To exercise the code, run
  \<^verbatim>\<open>Rust_Test_Quick\<close>. It compares results, including panic payloads.
  The slower session checks both natural number representations on the
  candidates from the Isabelle distribution.
\<close>

end

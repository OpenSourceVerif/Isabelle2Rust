theory Method_Eta_Hygiene_Test
  imports "Rust.Rust_Base_Setup"
begin

class bin_act =
  fixes bin_act :: "'a \<Rightarrow> 'a \<Rightarrow> 'a"

datatype wrap = Wrap bool

instantiation wrap :: bin_act
begin
definition bin_act_wrap :: "wrap \<Rightarrow> wrap \<Rightarrow> wrap" where
  "bin_act_wrap eta_arg_0 = (\<lambda>other. case eta_arg_0 of Wrap x \<Rightarrow> Wrap (\<not>x))"
instance ..
end

definition poly_act :: "'a::bin_act \<Rightarrow> 'a \<Rightarrow> 'a" where
  "poly_act x b = bin_act x b"

definition run_hygiene :: "bool \<Rightarrow> wrap" where
  "run_hygiene b = poly_act (Wrap True) (Wrap b)"

code_printing code_module EtaHygiene_Assertions \<rightharpoonup> (Rust) \<open>
#[cfg(test)]
mod tests {
    use crate::MethodNormalizeProbe::{run_hygiene, Wrap};

    #[test]
    fn eta_expansion_retains_the_first_argument() {
        assert!(matches!(run_hygiene(false), Wrap::Wrap(false)));
    }
}
\<close>

export_code poly_act run_hygiene in Rust module_name MethodNormalizeProbe

end

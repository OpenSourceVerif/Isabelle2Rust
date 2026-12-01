theory Raw_Tuple_If_Test
  imports "Rust.Rust_Target"
begin

definition raw_pair :: "nat \<Rightarrow> nat \<Rightarrow> nat \<times> nat" where
  "raw_pair x y = (x, y)"

fun raw_swap :: "nat \<times> nat \<Rightarrow> nat \<times> nat" where
  "raw_swap (x, y) = (y, x)"

definition raw_partial_if :: "bool \<Rightarrow> nat \<Rightarrow> nat \<Rightarrow> nat" where
  "raw_partial_if b = If b"

code_printing code_module RawTuple_Assertions \<rightharpoonup> (Rust) \<open>
#[cfg(test)]
mod tests {
    use crate::RawProbe::*;

    #[test]
    fn raw_product_and_condition_keep_their_datatypes() {
        let p = raw_pair(Nat::ZeroNat, Nat::Suc(Box::new(Nat::ZeroNat)));
        assert!(matches!(raw_swap(p), Prod::Pair(Nat::Suc(_), Nat::ZeroNat)));
        let choose = raw_partial_if(Bool::False);
        assert!(matches!(choose(Nat::Suc(Box::new(Nat::ZeroNat)), Nat::ZeroNat), Nat::ZeroNat));
    }
}
\<close> for constant raw_pair

export_code raw_pair raw_swap raw_partial_if in Rust module_name RawProbe

code_printing constant HOL.If \<rightharpoonup>
  (Rust) "!(match _ { Bool::True => _, Bool::False => _ })"

definition custom_if :: "bool \<Rightarrow> nat \<Rightarrow> nat \<Rightarrow> nat"
  where "custom_if b x y = If b x y"

export_code custom_if in Rust module_name CustomIfProbe

end

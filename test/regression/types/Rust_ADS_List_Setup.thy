theory Rust_ADS_List_Setup
  imports "ADS_Functor.ADS_Construction"
begin

context list_R1
begin

lemma rust_empty_list :
  "[] = list_R1_to_list (list_R1 (Inl ()))"
  by simp

lemma rust_prepend :
  "x # xs = list_R1_to_list (list_R1 (Inr (x, list_to_list_R1 xs)))"
  by (simp add: R1_of_list)

end

code_datatype list_R1.list_R1
declare list_R1.merge_F_def[code]
declare list_R1.rust_empty_list[code] list_R1.rust_prepend[code]
declare list_R1.list_of_R1[code] list_R1.merge_R1.simps[code]

end

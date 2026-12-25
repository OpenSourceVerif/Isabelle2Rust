theory Gap
  imports Main "Rust.Rust_Base_Setup"
begin

datatype tree = Leaf bool | Branch tree
fun readv :: "tree \<Rightarrow> bool" where
  "readv (Leaf b) = b" | "readv (Branch t) = readv t"

datatype tray = Tray bool bool tree
definition two :: "tray \<Rightarrow> bool \<times> bool \<times> tray" where
  "two p = (case p of Tray a b z \<Rightarrow> (a,b,p))"
definition twop :: "(bool \<times> bool \<times> tree) \<Rightarrow> bool \<times> bool \<times> (bool \<times> bool \<times> tree)" where
  "twop p = (let (a,b,z) = p in (a,b,p))"
definition one :: "tray \<Rightarrow> bool \<times> tray" where
  "one p = (case p of Tray a b z \<Rightarrow> (a,p))"

definition twice :: "tree \<Rightarrow> bool \<times> bool \<times> tree" where
  "twice t = (let f = (\<lambda>b. if b then readv t else False) in (f True, f False, t))"
definition twice2 :: "tree \<Rightarrow> tree \<Rightarrow> bool \<times> bool \<times> tree \<times> tree" where
  "twice2 t u = (let f = (\<lambda>b. if b then readv t else readv u) in (f True, f False, t, u))"
definition gap_escape :: "tree \<Rightarrow> (bool \<Rightarrow> bool) \<times> tree" where
  "gap_escape t = ((\<lambda>b. if b then readv t else False), t)"
definition gap_chain :: "'a \<Rightarrow> 'a" where
  "gap_chain t = (let x = t; x = x; x = x in x)"
definition gap_ignore :: "'a \<Rightarrow> 'b \<Rightarrow> 'a" where
  "gap_ignore a b = a"
definition gap_forward :: "'a \<Rightarrow> 'b \<Rightarrow> 'a" where
  "gap_forward a b = gap_ignore a b"

export_code two twop one twice twice2 gap_escape gap_chain gap_ignore gap_forward in Rust
end

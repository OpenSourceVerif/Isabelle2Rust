(*  Title:      translate/code_rust.ML

Serializer for Rust.
*)

signature CODE_RUST =
sig
  val target: string
  (* Custom syntax uses fully qualified paths. Register structured references below. *)
  val runtime_type: string -> string
  (* Map a HOL type constructor and associated calls to an absolute Rust type path. *)
  val map_runtime_type: {tyco: string, arity: int, path: string,
    calls: (string * string * int) list} -> theory -> theory

  (* Set-like collection over a shared Thingol term; callbacks must be
     idempotent and must not depend on the number of occurrences. *)
  val fold_distinct_iterm_constants:
    (Code_Thingol.const -> 'a -> 'a) -> Code_Thingol.iterm -> 'a -> 'a

  (* Variable/class requirements from shared instance-dictionary evidence. *)
  val add_distinct_dict_vars:
    Code_Thingol.dict list list -> (string * string) list -> (string * string) list

  (* Set-like name queries on the recognized term representation. Preserve the
     upstream first-occurrence order and omit the alternate case primitive. *)
  val add_distinct_constsyms:
    Code_Thingol.iterm -> Code_Symbol.T list -> Code_Symbol.T list
  val add_distinct_varnames: Code_Thingol.iterm -> string list -> string list

  (* The upstream pattern-abstraction lift condition, using shared-term queries. *)
  val split_distinct_pat_abs:
    Code_Thingol.iterm -> ((Code_Thingol.iterm * Code_Thingol.itype) * Code_Thingol.iterm) option
end;


(** target-specific syntax and dependencies **)

(* Facts are attached to a particular registration, not to a HOL name forever.
   Keep the registration itself as an opaque revision token. In particular,
   derived targets can shadow inherited syntax without changing the theory. *)
structure Rust_Mapping =
struct
  open Basic_Code_Symbol
  datatype package = BigInt | NumTraits | Dashu
  datatype root = Crate | Absolute | External
  type path = root * string list
  fun path s =
    let
      val parts = String.tokens (fn c => c = #":") s
    in if String.isPrefix "crate::" s then (Crate, tl parts)
       else if String.isPrefix "::" s then (Absolute, parts)
       else (External, parts) end
  fun spelling (root, parts) =
    (case root of Crate => "crate::" | Absolute => "::" | External => "") ^
      space_implode "::" parts
  fun packages (Crate, _) = []
    | packages (_, "num_bigint" :: _) = [BigInt]
    | packages (_, "num_traits" :: _) = [NumTraits]
    | packages (_, "dashu_int" :: _) = [Dashu]
    | packages _ = []

  datatype operation = Conditional | Pair | Abort | Associated of path * string
  datatype fact =
      Carrier of path
    | Runtime of path
    | Tuple
    | Operation of operation
    | Value_Pattern of package list
    | Requires of package list
  datatype registration =
      Tyco of Code_Printer.tyco_syntax
    | Const of Code_Printer.const_syntax
    | Include of Pretty.T

  structure Data = Theory_Data
  (
    type T = (registration * fact) list Code_Symbol.Table.table
    val empty = Code_Symbol.Table.empty
    val merge = Code_Symbol.Table.join (K (Library.merge (pointer_eq o apply2 fst)))
  )

  fun declare sym fact thy =
    let
      val ps = Code_Target.get_printings (Proof_Context.init_global thy) "Rust"
      val stamp = (case sym of
          Type_Constructor k => Tyco (the (Code_Symbol.lookup_type_constructor_data ps k))
        | Constant c => Const (the (Code_Symbol.lookup_constant_data ps c))
        | Module m => Include (fst (the (Code_Symbol.lookup_module_data ps m)))
        | _ => error "Invalid Rust mapping registration")
    in Data.map (Code_Symbol.Table.update (sym, [(stamp, fact)])) thy end

  fun active ctxt tyco_syntax const_syntax includes =
    let
      val data = Data.get (Proof_Context.theory_of ctxt)
      fun matches eq x = fn SOME y => eq (x, y) | NONE => false
      fun same_type ((a, p), (b, q)) = a = b andalso pointer_eq (p, q)
      fun same_const ((a, Code_Printer.Complex_printer p), (b, Code_Printer.Complex_printer q)) =
            a = b andalso pointer_eq (p, q)
        | same_const ((a, Code_Printer.Plain_printer p), (b, Code_Printer.Plain_printer q)) =
            a = b andalso pointer_eq (p, q)
        | same_const _ = false
      fun current (Type_Constructor k) (Tyco s) = matches same_type s (tyco_syntax k)
        | current (Constant c) (Const s) = matches same_const s (const_syntax c)
        | current (Module m) (Include p) = matches pointer_eq p (AList.lookup (op =) includes m)
        | current _ _ = false
      fun registered sym (s, f) = if current sym s then SOME f else NONE
    in fn sym => get_first (registered sym) (Code_Symbol.Table.lookup_list data sym) end

  (* Some mapped values have runtime equality but no Rust structural
     pattern. Attach that distinction to the active constant printing. *)
  fun zero_pattern k thy =
    declare (Constant (Axclass.param_of_inst thy (\<^const_name>\<open>Groups.zero\<close>, k)))
      (Value_Pattern []) thy

  fun numeric package signed natural thy =
    let fun register (k, p) = declare (Type_Constructor k) (Carrier (path p))
    in thy |> fold register
        [(\<^type_name>\<open>integer\<close>, signed),
         (\<^type_name>\<open>int\<close>, "crate::Rust_Numbers::Int"),
         (\<^type_name>\<open>nat\<close>, natural)]
      |> declare (Module "Rust_Numbers") (Requires package)
      |> fold (fn c => declare (Constant c) (Value_Pattern package))
        [\<^const_name>\<open>Code_Numeral.Pos\<close>,
          \<^const_name>\<open>Code_Numeral.Neg\<close>]
    end
end;


structure Code_Rust : CODE_RUST =
struct

open Basic_Code_Symbol;
open Code_Thingol;
open Code_Printer;

structure Mapping = Rust_Mapping;
structure G = Code_Symbol.Graph;
structure Tab = Code_Symbol.Table;

val target = "Rust";


(** shared Thingol terms and dictionaries **)

(* Memo tables belong to one analysis and one environment. Never compare
   shared subtrees structurally, even when looking up a failed query. *)
fun memo fix =
  let
    val cache = Unsynchronized.ref []
    fun get x =
      (case AList.lookup pointer_eq (!cache) x of
        SOME y => y
      | NONE => let val y = fix get x in cache := (x, y) :: !cache; y end)
  in get end;

(* Discriminate balanced applications without traversing both children. *)
fun term_key (IConst {sym, ...}) = Code_Symbol.marker sym
  | term_key (IVar v) = the_default "_" v
  | term_key (t `$ _) = term_key t
  | term_key (_ `|=> (b, _)) = term_key b
  | term_key (ICase {term, ...}) = term_key term;

(* Generated tables can have thousands of unrelated nodes with the same
   head. For pure or idempotent queries, keep the last few results per head
   and retain subtrees that would be expensive to recompute. Charge work
   already covered by a retained descendant only to that descendant.
   Rebuilding terms requires exact sharing, so retain every result there. *)
fun memo_iterm retain_all step =
  let
    val recent = Unsynchronized.ref Symtab.empty
    val saved = Unsynchronized.ref Symtab.empty
    val work = Unsynchronized.ref 0
    fun find tab key t = AList.lookup pointer_eq (Symtab.lookup_list (!tab) key) t
    fun go t =
      let val key = term_key t
      in case find recent key t of
        SOME y => y
      | NONE => (case find saved key t of
          SOME y => y
        | NONE =>
            let
              val outer = !work
              val _ = work := 0
              val y = step go t
              val cost = !work + 1
              val keep = retain_all orelse cost >= 256
              val _ = work := outer + (if keep then 0 else cost)
              val _ = if keep then saved := Symtab.cons_list (key, (t, y)) (!saved)
                else recent := Symtab.map_default (key, [])
                  (fn xs => (t, y) :: take 7 xs) (!recent)
            in y end)
      end
  in go end;

fun term_memo step = memo_iterm false step;

fun walk include_primitive visit t init =
  let
    val acc = Unsynchronized.ref init
    fun step _ (IConst c) = acc := visit c (!acc)
      | step _ (IVar _) = ()
      | step go (a `$ b) = (go a; go b)
      | step go (_ `|=> (b, _)) = go b
      | step go (ICase {term, clauses, primitive, ...}) =
          (go term; if include_primitive then go primitive else ();
           List.app (fn (p, b) => (go p; go b)) clauses)
  in term_memo step t; !acc end;

fun fold_distinct_iterm_constants f = walk true f;
val add_distinct_constsyms = walk false (fn {sym, ...} => insert (op =) sym);

fun add_distinct_dict_vars dss seed =
  let
    val acc = Unsynchronized.ref seed
    fun step _ (Dict (_, Dict_Var {var, class, ...})) =
          acc := insert (op =) (var, class) (!acc)
      | step go (Dict (_, Dict_Const (_, ts))) = List.app (List.app go o snd) ts
  in List.app (List.app (memo step)) dss; !acc end;

fun add_distinct_varnames t =
  let
    fun step _ (IVar v) = the_list v
      | step _ (IConst _) = []
      | step go (a `$ b) = fold_rev (insert (op =)) (go b) (go a)
      | step go ((v, _) `|=> (b, _)) = subtract (op =) (the_list v) (go b)
      | step go (ICase {term, clauses, ...}) =
          fold (fn (p, b) => fold_rev (insert (op =)) (subtract (op =) (go p) (go b)))
            clauses (go term)
  in fold_rev (insert (op =)) (term_memo step t) end;

(* Eta arguments can be pushed below a case binder. Reserve bound as
   well as free names before choosing any of them. *)
fun all_names t seed =
  let
    val names = Unsynchronized.ref seed
    fun record v = names := insert (op =) v (!names)
    fun step _ (IVar v) = List.app record (the_list v)
      | step _ (IConst _) = ()
      | step go (h `$ x) = (go h; go x)
      | step go ((v, _) `|=> (b, _)) = (List.app record (the_list v); go b)
      | step go (ICase {term, primitive, clauses, ...}) =
          (go term; go primitive; List.app (fn (p, b) => (go p; go b)) clauses)
  in term_memo step t; !names end;

fun split_distinct_pat_abs ((v, ty) `|=> (t, _)) =
      SOME (case (v, t) of
        (SOME x, ICase {term = IVar (SOME y), clauses = [(p, b)], ...}) =>
          if x = y andalso (member (op =) (add_distinct_varnames p []) x orelse
            not (member (op =) (add_distinct_varnames b []) x))
          then ((p, ty), b) else ((IVar v, ty), t)
      | _ => ((IVar v, ty), t))
  | split_distinct_pat_abs _ = NONE;


(** Rust syntax **)
val str = Pretty.str;
val cat = Pretty.block;
val lines = Pretty.block0 o separate Pretty.fbrk;
fun join sep = cat o separate (str sep);
fun par p = Pretty.enclose "(" ")" [p];
fun args ps = Pretty.enum "," "(" ")" ps;
fun generic [] = str ""
  | generic ps = Pretty.enum "," "<" ">" ps;
fun multiline doc =
  let fun has ML_Pretty.PrettyLineBreak = true
        | has (ML_Pretty.PrettyBlock (_, _, _, xs)) = exists has xs
        | has _ = false
  in has (Pretty.to_ML doc) end;

(* Hard breaks use lexical block depth, independently of the width of the
   preceding pattern, signature or mapped operator. *)
fun lexical doc =
  let
    fun flat_doc n (ML_Pretty.PrettyBlock (i, _, [], xs)) =
          maps (flat_doc (if i = 4 then n + 4 else n)) xs
      | flat_doc n ML_Pretty.PrettyLineBreak = [Pretty.fbrk, str (Symbol.spaces n)]
      | flat_doc _ item = [Pretty.from_ML item]
  in Pretty.block0 (flat_doc 0 (Pretty.to_ML (Pretty.unbreakable doc))) end;

fun call f ps =
  if exists multiline ps then cat [f, str "(",
    Pretty.blk (4, [Pretty.fbrk, cat (flat (separate [str ",", Pretty.fbrk] (map single ps)))]),
    Pretty.fbrk, str ")"]
  else cat [f, args ps];
fun braces ps = cat [Pretty.blk (4, [str "{", Pretty.fbrk, lines ps]), Pretty.fbrk, str "}"];
fun runtime_type path = path;
fun map_runtime_type {tyco, arity, path, calls} =
  let
    val target_path = Mapping.path path
    val _ = if fst target_path <> Mapping.External andalso not (null (snd target_path)) then ()
      else error ("Expected an absolute Rust type path: " ^ quote path)
    fun ty p _ ts = cat [str (runtime_type path), generic (map (p NOBR) ts)]
    fun register (c, m, n) =
      let fun apply _ p _ vs _ xs =
        call (str (runtime_type path ^ "::" ^ m)) (map (p vs NOBR o fst) xs)
      in Code_Target.set_printings (Constant (c,
        [(target, SOME (complex_const_syntax (n, apply)))]))
        #> Mapping.declare (Constant c)
          (Mapping.Operation (Mapping.Associated (target_path, m))) end
  in Code_Target.set_printings (Type_Constructor (tyco, [(target, SOME (arity, ty))]))
    #> Mapping.declare (Type_Constructor tyco) (Mapping.Runtime target_path)
    #> fold register calls end;


(** module references and Cargo dependencies **)

(* Compositional documents carry requirements independently of layout.
   Only the spelling of a reference is deferred. An opaque printer owns its
   argument selection, so its holes use self-contained, qualified names. *)
type requirements = Mapping.path list Symtab.table * Mapping.package list;
type resolver = Mapping.path -> string;
datatype doc = Doc of (requirements -> requirements) * (resolver -> Pretty.T);
fun demands (Doc (f, _)) = f;
fun emit resolve (Doc (_, out)) = out resolve;
fun qualified d = emit Mapping.spelling d;
fun raw p = Doc (I, K p);
fun compose layout children =
  Doc (fold demands children, fn resolve => layout (map (emit resolve) children));
fun decorate layout d = Doc (demands d, layout o (fn r => emit r d));
fun requires ps (Doc (need, out)) = Doc (need #> apsnd (union (op =) ps), out);
(* Opaque syntax owns its layout. Keep the documents it actually embeds
   as children, with self-contained paths and their own package demands. *)
fun opaque build =
  let
    val children = Unsynchronized.ref []
    fun embed d = (children := d :: !children; qualified d)
    val layout = build embed
    val kids = !children
    fun need (paths, ps) = (paths, snd (fold demands kids (Symtab.empty, ps)))
  in Doc (need, K layout) end;

fun basename (_, parts) = List.last parts;
fun path_doc path =
  let
    fun need (paths, packages) =
      (Symtab.map_default (basename path, []) (insert (op =) path) paths,
       union (op =) (Mapping.packages path) packages)
  in Doc (need, fn resolve => Pretty.str (resolve path)) end;

val rc_path = (Mapping.Absolute, ["std", "rc", "Rc"]);
val box_path = (Mapping.Absolute, ["std", "boxed", "Box"]);
val marker_path = (Mapping.Absolute, ["std", "marker", "PhantomData"]);
val identity_path = (Mapping.Absolute, ["std", "convert", "identity"]);
val rc = path_doc rc_path;
val phantom = path_doc marker_path;
val str = raw o Pretty.str;
val cat = compose Pretty.block;
val lines = compose lines;
val join = compose o join;
fun enclose l r = compose (Pretty.enclose l r);
val par = decorate par;
val args = compose args;
val generic = compose generic;
val layout_call = call;
fun call f ps = compose (fn ds => layout_call (hd ds) (tl ds)) (f :: ps);
val braces = compose braces;
fun cond c x y = cat [str "if ", c, str " ", braces [x], str " else ", braces [y]];
fun clone x = str (x ^ ".clone()");
fun typed x ty = cat [str (x ^ ": "), ty];
fun fn_type dom ran = cat [rc, enclose "<dyn Fn" ">" [args dom, str " -> ", ran]];

fun upper s = String.map Char.toUpper s;
fun snake s = String.concat (map_index (fn (i, c) =>
  (if i > 0 andalso Char.isUpper c andalso i + 1 < size s andalso
     Char.isLower (String.sub (s, i + 1)) then "_" else "") ^ String.str (Char.toLower c))
  (String.explode s));
fun camel s =
  let fun rest (#"_" :: x :: xs) = Char.toUpper x :: rest xs
        | rest (x :: xs) = x :: rest xs
        | rest [] = []
  in String.implode (case String.explode s of [] => [] | x :: xs => Char.toUpper x :: rest xs) end;

fun namify stmt s (vs, ts) =
  (case stmt of
    Datatype _ => Name.variant (camel s) ts ||> pair vs
  | Class _ => Name.variant (camel s) ts ||> pair vs
  | _ => Name.variant ((case stmt of Fun _ => snake | Classparam _ => snake | _ => camel) s) vs
      ||> rpair ts);
fun force prefix sym ids =
  let
    val base =
      (case Code_Symbol.lookup ids sym of SOME (_, b) => b | NONE => Code_Symbol.default_base sym)
    fun set key = (key, SOME (prefix, base))
  in Code_Symbol.set_data (Code_Symbol.map_attr set set set set set set sym) ids end;

fun tyvars t =
  memo (fn go => fn ITyVar x => [x]
    | _ `%% ts => distinct (op =) (maps go (rev ts))) t;


(** function types and closure arity **)

(* The right spine of the source type and the sequence of Rust
   invocations are deliberately different views. Substitution maps leaves
   once, and never flattens through a declaration variable. *)
datatype shape = V of string | App of string * shape list | Fn of shape list * shape;
fun arrow_shape [] r = r
  | arrow_shape xs r = Fn (xs, r);
fun default t = memo (fn go => fn ITyVar v => V v
  | ty as "fun" `%% [_, _] =>
      let val (xs, r) = unfold_fun ty in Fn (map go xs, go r) end
  | k `%% ts => App (k, map go ts)) t;
fun erase s = memo (fn go => fn V v => ITyVar v
  | App (k, xs) => k `%% map go xs
  | Fn (xs, r) => map go xs `--> go r) s;
fun subst tab s = memo (fn go => fn V v => the_default (V v) (Symtab.lookup tab v)
  | App (k, xs) => App (k, map go xs)
  | Fn (xs, r) => Fn (map go xs, go r)) s;
fun instantiate tab = subst tab o default;
fun flat_shape (Fn (xs, r)) = apfst (append xs) (flat_shape r)
  | flat_shape s = ([], s);
fun consume 0 s = s
  | consume n (Fn (xs, r)) = if n < length xs then Fn (drop n xs, r)
      else consume (n - length xs) r
  | consume _ _ = error "Excess Rust call arguments";
fun pair_memo step =
  let
    val cache = Unsynchronized.ref []
    fun eq ((x, y), (u, v)) = pointer_eq (x, u) andalso pointer_eq (y, v)
    fun go p = case AList.lookup eq (!cache) p of
      SOME v => v
    | NONE => let val v = step go p in cache := (p, v) :: !cache; v end
  in go end;

fun same a b = pair_memo (fn go => fn p => pointer_eq p orelse (case p of
    (V x, V y) => x = y
  | (App (k, xs), App (h, ys)) => k = h andalso ListPair.allEq go (xs, ys)
  | (Fn (xs, r), Fn (ys, u)) => ListPair.allEq go (xs, ys) andalso go (r, u)
  | _ => false)) (a, b);
fun compatible s t = same (default (erase s)) (default t);
fun nondefault s = memo (fn go => fn
    a as App _ => not (same a (default (erase a)))
  | Fn (xs, r) => exists go xs orelse go r
  | V _ => false) s;
fun merge_env other = Symtab.fold Symtab.update other;
fun bind ty s =
  let
    fun step _ (ITyVar v, u) = Symtab.make [(v, u)]
      | step go ("fun" `%% [a, b], f as Fn (x :: _, _)) =
          merge_env (go (b, consume 1 f)) (go (a, x))
      | step go (k `%% ts, App (h, xs)) =
          if h = k andalso length ts = length xs then fold (merge_env o go) (ts ~~ xs) Symtab.empty
          else Symtab.empty
      | step _ _ = Symtab.empty
  in pair_memo step (ty, s) end;

fun evidence ts dss =
  let
    fun step _ (Dict (_, Dict_Var {var, ...})) = V var
      | step go (Dict (_, Dict_Const ((k, _), args))) =
          (case (k, map (choose go) args) of
            ("fun", [x, y]) => Fn ([x], y)
          | (_, xs) => App (k, xs))
    and choose go (t, ds) = (case get_first (fn d =>
          let val s = go d in if compatible s t then SOME s else NONE end) ds of
        SOME s => s | NONE => default t)
    val get = memo step
  in if length ts = length dss then map (choose get) (ts ~~ dss) else map default ts end;

fun recovered env t =
  let
    fun infer _ (IConst {dom, range, ...}) = SOME (dom `--> range)
      | infer _ (IVar v) = Option.mapPartial (Option.map erase o Symtab.lookup env) v
      | infer go (h `$ _) = (case go h of SOME ("fun" `%% [_, r]) => SOME r | _ => NONE)
      | infer _ ((_, a) `|=> (_, b)) = SOME (a `-> b)
      | infer go (ICase {primitive, clauses, ...}) =
          (case go primitive of NONE => (case clauses of [] => NONE | (_, b) :: _ => go b)
          | r => r)
  in term_memo infer t end;

fun invoke p xs = call (enclose "(*" ")" [p]) xs;
fun apply_groups e _ [] = e
  | apply_groups e (Fn (ds, r)) xs =
      let val (args, rest) = chop (length ds) xs
      in if length args < length ds then error "Partial Rust closure call"
        else apply_groups (invoke e args) r rest end
  | apply_groups _ _ _ = error "Expected a Rust closure";


(** datatype layout **)

(* Determine both fixed points on declaration templates. *)
type layout = {parent: string, params: string list, hidden: string list,
  fields: (itype * bool) list, single: bool};

fun layouts decls =
  let
    fun scan select =
      memo (fn go => fn ITyVar v => [v]
        | k `%% ts => fold (union (op =) o go) (select k ts) [])
    fun all_fields f cs = fold (fn (_, ts) => fold (union (op =) o f) ts) cs []
    val heads = memo (fn go => fn ITyVar _ => []
      | k `%% ts => fold (union (op =) o go) ts [k])
    val edges = Symtab.map (fn _ => all_fields heads o snd) decls
    fun recursive k heads =
      let
        val seen = Unsynchronized.ref Symtab.empty
        fun reaches h = h = k orelse
          (not (Symtab.defined (!seen) h) andalso
            (seen := Symtab.update (h, ()) (!seen);
             exists reaches (Symtab.lookup_list edges h)))
      in exists reaches heads end
    fun witness table =
      let
        fun select h ts = (case Symtab.lookup table h of
          SOME mask => if length mask = length ts then map_filter (fn (true, x) => SOME x
            | _ => NONE) (mask ~~ ts) else ts
        | NONE => ts)
        val vars = scan select
        val next = Symtab.map (fn _ => fn (vs, cs) =>
          map (member (op =) (all_fields vars cs)) vs) decls
      in if Symtab.dest next = Symtab.dest table then table else witness next end
    val marks = witness (Symtab.map (fn _ => map (K false) o fst) decls)
    fun collect (k, (vs, cs)) =
      let
        val hidden = map_filter (fn (v, false) => SOME v | _ => NONE)
          (vs ~~ the (Symtab.lookup marks k))
        fun field t = (t, recursive k (heads t))
      in fold (fn ((c, _), ts) => Symtab.update (c, {parent = k, params = vs,
        hidden = hidden, fields = map field ts, single = length cs = 1}: layout)) cs end
  in Symtab.fold collect decls Symtab.empty end;

fun box p = call (cat [path_doc box_path, str "::new"]) [p];
fun suffix [] = str ""
  | suffix xs = cat [str " ", args xs];
fun fish [] = str ""
  | fish xs = cat [str "::", generic xs];
fun let_value p e = cat [str "let ", p, str " = ", e, str ";"];
fun block [] e = e
  | block ps e = braces (ps @ [e]);
fun arm p e = cat [p, str " => ", e, str ","];
val failure = str "panic!(\"non-exhaustive match\")";
fun matching e arms fallback =
  cat [str "match ", e, str " ", braces (arms @ [arm (str "_") fallback])];
fun tuple [x] = x
  | tuple xs = args xs;
fun marker ty = cat [phantom, generic [ty]];
fun field_ty (t, true) = cat [path_doc box_path, generic [t]]
  | field_ty (t, false) = t;
fun data_decl name ty k vs cs layout =
  let
    val params = map (str o upper) vs
    fun variant ((c, _), _) =
      let val {fields, hidden, ...}: layout = layout c
      in cat [str (name (Constant c)), suffix (map (field_ty o apfst ty) fields @
        map (marker o str o upper) hidden), str ","] end
    val head = cat [str (name (Type_Constructor k)), generic params]
  in lines [str "#[derive(Clone)]", if null cs then
      cat [str "pub struct ", head, suffix (map marker params), str ";"]
    else cat [str "pub enum ", head, str " ", braces (map variant cs)]] end;

type equation = (iterm list * iterm) * thm option;
fun active eqs = map_filter (fn (e, (th, true)) => SOME (e, th) | _ => NONE) eqs;
fun prune (row as (([], _), _)) = row
  | prune ((ps, b), th) =
      let
        val used = add_distinct_varnames b []
        fun pat (IVar (SOME x)) = if member (op =) used x then IVar (SOME x) else IVar NONE
          | pat (a `$ u) = pat a `$ pat u
          | pat p = p
      in ((map pat ps, b), th) end;

fun normalize (vs, ty) [(([], t), th)] =
      (case ty of
        "fun" `%% [_, _] =>
          if forall (null o snd) vs then
            let val z = IVar (SOME (singleton (Name.variant_list (all_names t [])) "z"))
            in [(([z], t `$ z), th)] end
          else [(([], t), th)]
      | _ => [(([], t), th)])
  | normalize _ rows = rows;


(** instance parameters **)

(* Align all occurrences, including alternate case applications and
   the dictionaries embedded in constants. Preserve sharing at every level. *)
fun align sub =
  let
    fun rename x = the_default x (Symtab.lookup sub x)
    val typ = memo (fn go => fn ITyVar x => ITyVar (rename x) | k `%% ts => k `%% map go ts)
    val dict = memo (fn go => fn Dict (rels, d) => Dict (rels, case d of
        Dict_Var {var, index, length, class, unique} =>
          Dict_Var {var = rename var, index = index, length = length,
            class = class, unique = unique}
      | Dict_Const (id, ds) => Dict_Const (id, map (fn (t, xs) => (typ t, map go xs)) ds)))
    fun visit _ (IConst {sym, typargs, dom, range, annotation, dictss}) =
          IConst {sym = sym, typargs = map typ typargs, dom = map typ dom, range = typ range,
            annotation = Option.map typ annotation, dictss = map (map dict) dictss}
      | visit go (x `$ y) = go x `$ go y
      | visit go ((v, a) `|=> (b, r)) = (v, typ a) `|=> (go b, typ r)
      | visit go (ICase {term, typ = t, clauses, primitive}) = ICase {term = go term, typ = typ t,
          clauses = map (apply2 go) clauses, primitive = go primitive}
      | visit _ t = t
  in memo_iterm true visit end;

fun method_rows self d vs ty ds r eqs =
  let
    val recv = the (Symtab.lookup (bind d (default ty)) self)
    val actual = case erase recv of _ `%% ts => ts | _ => error "Expected an instance receiver"
    val rename = align (Symtab.make (map2 (fn ITyVar x => (fn (v, _) => (x, v))
      | _ => error "Expected a receiver parameter") actual vs))
    val k = length ds
    fun row ((ps, b), th) =
      let
        val ps' = map rename ps
        val b' = rename b
        val n = length ps
        val (prefix, tail) = chop k ps'
        fun suffix (IVar v) t = (v, t)
          | suffix _ _ = error "Cannot abstract an instance pattern"
      in if n > k then
          let val (ts, result) = unfold_fun_n (n-k) (erase r)
          in ((prefix, map2 suffix tail ts `|==> (b', result)), th) end
        else
          let
            val used = fold all_names (b'::ps') []
            val extra = map (IVar o SOME) (Name.invent (Name.make_context used) "z" (k-n))
          in ((ps' @ extra, b' `$$ extra), th) end
      end
  in map row eqs end;


(** literals and exceptions **)

fun literal s =
  let fun esc #"\"" = "\\\""
        | esc #"\\" = "\\\\"
        | esc c = if Char.isPrint c then String.str c
            else "\\u{" ^ Int.fmt StringCvt.HEX (Char.ord c) ^ "}"
  in "\"" ^ String.translate esc s ^ "\"" end;

(* Code.abort and missing equations both raise an owned String. *)
fun panic_message s =
  str ("::std::panic::panic_any(::std::string::String::from(" ^ literal s ^ "))");


(** serialization **)

fun serialize ctxt {module_name, reserved_syms, identifiers, includes,
    class_syntax, tyco_syntax, const_syntax} program exports =
  let
    val syms = G.keys program
    val node = G.get_node program
    val decls = Symtab.make (map_filter (fn sym =>
      case (sym, node sym) of (Type_Constructor k, Datatype d) => SOME (k, d) | _ => NONE) syms)
    val variants = layouts decls
    val lookup = Symtab.lookup variants
    val layout = the o lookup
    val pair_c = \<^const_name>\<open>Product_Type.Pair\<close>
    val prod_t = \<^type_name>\<open>prod\<close>
    val abort_c = \<^const_name>\<open>Code.abort\<close>
    val literal_c = \<^const_name>\<open>String.Literal\<close>
    val literal_t = \<^type_name>\<open>String.literal\<close>
    val if_c = \<^const_name>\<open>HOL.If\<close>
    val empty = make_vars []
    val fact = Mapping.active ctxt tyco_syntax const_syntax includes
    fun operation c opn = fact (Constant c) = SOME (Mapping.Operation opn)
    val native_pair = fact (Type_Constructor prod_t) = SOME Mapping.Tuple andalso
      operation pair_c Mapping.Pair
    val native_if = operation if_c Mapping.Conditional
    fun mapped t = (case unfold_const_app t of
        SOME ({sym = Constant c, ...}, _) => is_some (const_syntax c)
      | _ => false)
    val thy = Proof_Context.theory_of ctxt
    fun declaration sym =
      (case node sym of Fun ((scheme as (_, t), eqs), NONE) =>
        let
          val rows = map prune (normalize scheme (active eqs))
          val arity =
            case rows of [] => length (fst (unfold_fun t)) | ((ps, _), _) :: _ => length ps
        in SOME (sym, (scheme, rows, arity)) end
      | _ => NONE)
    val functions = Tab.make (map_filter declaration syms)
    fun lookup_fun c = Tab.lookup functions (Constant c)

    (* Consumption can force a callback even when the same node is
       harmless as a stored field. Keep the three analyses independent. *)
    fun check_values group =
      let
        fun strict _ (IConst {sym, ...}) = member (op =) group sym
          | strict _ (IVar _) = false
          | strict go (h `$ x) = go h orelse go x
          | strict go (_ `|=> (b, _)) = go b
          | strict go (ICase {term, clauses, ...}) =
              go term orelse exists (fn (p, b) => go p orelse go b) clauses
        val consume_now = term_memo strict
        fun stored _ go (ICase {term, clauses, ...}) =
              consume_now term orelse exists (fn (p, b) => consume_now p orelse go b) clauses
          | stored field _ t =
              (case unfold_const_app t of
                SOME ({sym = Constant c, dom, ...}, args) =>
                  if is_some (lookup c) andalso length dom = length args
                  then exists field args else consume_now t
              | _ => consume_now t)
        val field = term_memo (fn go => fn _ `|=> _ => false | t => stored go go t)
        val eager = term_memo (stored field)
        fun check sym = (case Tab.lookup functions sym of
            SOME (((vs, _), [(([], b), _)], 0)) =>
              if forall (null o snd) vs andalso eager b then
                error ("Rust target does not support self-referential nullary values: " ^
                  Code_Symbol.quote ctxt sym)
              else ()
          | _ => ())
      in List.app check group end
    val components = G.strong_conn program
    val _ = List.app check_values components

    fun fields_of c s =
      (case (lookup c, s) of
        (SOME {params, fields, ...}, App (_, xs)) =>
          map (instantiate (Symtab.make (params ~~ xs)) o fst) fields
      | (_, App (_, xs)) => xs
      | _ => error ("Cannot destructure " ^ c))
    fun bind_pat (IVar (SOME x)) s = Symtab.update (x, s)
      | bind_pat (IVar NONE) _ = I
      | bind_pat p s = (case unfold_const_app p of
          SOME ({sym = Constant c, dom, ...}, ps) =>
            fold2 bind_pat ps (if is_some (lookup c) orelse (native_pair andalso c = pair_c)
              then fields_of c s else map default dom)
        | _ => error "Expected constructor")
    fun from_hol ty =
      memo (fn go => fn Type (k, ts) => k `%% map go ts
        | TFree (v, _) => ITyVar ("free:" ^ v)
        | TVar ((v, i), _) => ITyVar (string_of_int i ^ ":" ^ v)) ty
    val templates = Unsynchronized.ref Symtab.empty
    fun template f =
      case Symtab.lookup (!templates) f of
        SOME t => t
      | NONE => let val t = Option.map from_hol (Sign.const_type thy f)
          in templates := Symtab.update (f, t) (!templates); t end
    fun const_type ({dom, range, ...}: const) = dom `--> range
    fun infer_subst c d =
      let
        val t = const_type c
        val tab = bind d (default t)
      in if compatible (instantiate tab d) t then (d, tab) else (t, Symtab.empty) end
    fun refine s opt = (case opt of SOME target =>
          if compatible target (erase s) then target else s
      | NONE => s)
    fun contextual d actual expected tab =
      (case expected of
        NONE => tab
      | SOME s =>
          if compatible s actual then merge_env (bind d s) tab
          else case (d, actual) of
            ("fun" `%% [_, r], "fun" `%% [_, u]) => contextual r u expected tab
          | _ => tab)

    (* Resolve method identity from class metadata, never from
       the spelling of a specialized function. *)
    val classes = Symtab.make (map_filter (fn sym => case (sym, node sym) of
        (Type_Class cl, Class info) => SOME (cl, info) | _ => NONE) syms)
    fun class_info cl = the (Symtab.lookup classes cl)
    fun parents cl =
      case Symtab.lookup classes cl of SOME (_, (rels, _)) => map snd rels | NONE => []
    (* A class without operations may still add laws. Use its registered
       instances and their bounds, just as for a class with methods. *)
    fun local_class cl = Symtab.defined classes cl andalso is_none (class_syntax cl)
    val params = Symtab.make (maps (fn (cl, (self, (_, ms))) =>
      map (fn (p, t) => (p, (cl, self, t))) ms) (Symtab.dest classes))
    fun receiver "fun" [a, b] = Fn ([a], b)
      | receiver k xs = App (k, xs)
    fun carrier k vs = receiver k (map (V o fst) vs)
    fun instance (sym as Class_Instance (_, cl)) =
          (case node sym of
            Classinst {vs, inst_params, ...} =>
              if not (local_class cl) then NONE else
              SOME (sym, (vs, map_filter (fn ((p, (c, _)), (_, live)) =>
                if live then SOME (p, c) else NONE) inst_params))
          | _ => NONE)
      | instance _ = NONE
    (* Complete superclass obligations only after collecting the explicit
       implementations. Intersect entailed bounds across all descendants. *)
    fun supers cs =
      let fun visit cl acc = if member (op =) acc cl then acc
            else fold visit (parents cl) (cl :: acc)
      in fold visit cs [] end
    val explicit = Tab.make (map_filter instance syms)
    (* Instance identity is always the source tyco and class. A declared
       target path can witness a collision, never justify sharing an impl.
       Output-only syntax has no such witness and is never probed. *)
    fun check_receiver (Class_Instance (k, cl)) seen =
          let
            fun check (root, parts) =
              let
                val key = (root = Mapping.Crate, parts)
                val receivers = Symtab.lookup_list seen cl
              in case AList.lookup (op =) receivers key of
                  SOME other => error ("Conflicting Rust receivers for " ^ cl ^
                    ": " ^ other ^ " and " ^ k)
                | NONE => Symtab.cons_list (cl, (key, k)) seen
              end
          in case fact (Type_Constructor k) of
              SOME (Mapping.Runtime p) => check p
            | SOME (Mapping.Carrier p) => check p
            | _ => seen
          end
      | check_receiver _ seen = seen
    val ancestors = Symtab.map (fn c => fn _ =>
      filter local_class (supers (parents c))) classes
    fun required (Class_Instance (k, c)) =
          map (fn s => Class_Instance (k, s)) (Symtab.lookup_list ancestors c)
      | required _ = []
    val obligations = Tab.fold (fn (id, _) =>
      fold (fn parent => Tab.cons_list (parent, id)) (required id)) explicit Tab.empty
    (* A superclass implementation supplied by code_printing must stay external. *)
    val printings = Code_Target.get_printings ctxt target
    fun supplied (id as Class_Instance key) =
          Tab.defined explicit id orelse
            is_some (Code_Symbol.lookup_class_instance_data printings key)
      | supplied _ = false
    val missing = filter_out supplied (Tab.keys obligations)
    fun descendants id = Tab.lookup_list obligations id
    fun synthesize id =
      let
        val contexts = map (fst o the o Tab.lookup explicit) (descendants id)
        fun common (i, (v, cs)) =
          let
            val shared =
              fold (fn vs => inter (op =) (supers (snd (nth vs i)))) (tl contexts) (supers cs)
            fun redundant c = exists (fn s => member (op =) (supers (parents s)) c) shared
          in (v, filter_out redundant shared) end
      in Tab.update (id, (map_index common (hd contexts), [])) end
    val instances = fold synthesize missing explicit
    val _ = fold check_receiver (Tab.keys instances) Symtab.empty

    val registered_methods = Tab.fold (fn (id, (_, ms)) =>
      fold (fn (p, c) => Tab.default (#sym c, (p, id))) ms) instances Tab.empty
    fun identity f =
      (case Axclass.inst_of_param thy f of
        SOME (p, k) =>
          Option.map (fn cl => (p, Class_Instance (k, cl))) (Axclass.class_of_param thy p)
      | NONE => Tab.lookup registered_methods (Constant f))
    (* A registered nullary constructor may also fill a method slot.
       Keep it out of the projection table so patterns still see a variant. *)
    fun constructor_method (Constant f) =
          (case lookup f of
            SOME {parent, fields = [], ...} =>
              (case identity f of
                SOME (p, id as Class_Instance (k, _)) =>
                  if parent = k andalso Tab.defined instances id then SOME ((id, p), f) else NONE
              | _ => NONE)
          | _ => NONE)
      | constructor_method _ = NONE
    val constructor_methods = map_filter constructor_method syms
    fun projection (sym as Constant f) =
          (case identity f of SOME (p, id) =>
              if Tab.defined functions sym andalso Tab.defined instances id
                andalso Symtab.defined params p
              then SOME (sym, (p, id)) else NONE
          | NONE => NONE)
      | projection _ = NONE
    val projections = Tab.make (map_filter projection syms)
    (* Only additional bounds cross ordinary call edges. *)
    fun same_pred ((t, c), (u, d)) =
      c = d andalso (pointer_eq (t, u) orelse same (default t) (default u))
    type bounds = (string * sort) list * (itype * class) list
    val changed = Unsynchronized.ref false
    fun add (ITyVar v, cl) (vs, bs) =
          let fun insert_at (x, cs) =
                if x <> v orelse member (op =) cs cl then (x, cs)
                else (changed := true; (x, cs @ [cl]))
          in (map insert_at vs, bs) end
      | add pred (vs, bs) =
          if null (tyvars (fst pred)) orelse member same_pred bs pred then (vs, bs)
          else (changed := true; (vs, pred :: bs))
    fun analyze sym ((vs, _), eqs, _) =
      let
        val projected = Tab.defined projections sym
        fun record ({sym, dictss, typargs, ...}:const) (calls, vars) =
          (if Tab.defined functions sym then (sym, typargs) :: calls else calls,
           if projected then add_distinct_dict_vars dictss vars else vars)
        val scan = fold_distinct_iterm_constants record
        val (calls, vars) = fold (fn ((ps, b), _) => fold scan (b :: ps)) eqs ([], [])
      in (calls, fold (fn (v, c) => add (ITyVar v, c)) vars (vs, [])) end
    val analysis = Tab.map analyze functions
    val components = Tab.make (maps (fn (i, group) => map (rpair i) group) (map_index I components))
    fun cycle f g = Tab.lookup components f = Tab.lookup components g
    fun transfer recursive actual ((vs, bs):bounds) demand =
      if length vs <> length actual then I
      else
        let
          val sub = Symtab.make (map2 (fn (v, _) => fn t => (v, t)) vs actual)
          fun expanding v = (case Symtab.lookup sub v of
            SOME (t as _ `%% _) => not (null (tyvars t)) | _ => false)
          fun predicate (t, c) =
            if recursive andalso exists expanding (tyvars t) then
              error "Expanding recursive Rust where predicate"
            else add (erase (instantiate (Symtab.map (K default) sub) t), c)
        in fold2 (fn (_, cs) => fn t => fold (fn c => demand (t, c)) cs) vs actual
          #> fold predicate bs end
    fun demand table (t as k `%% ts, c) =
          (case Tab.lookup table (Class_Instance (k, c)) of
            SOME b => transfer false ts b (demand table)
          | NONE => add (t, c))
      | demand _ pred = add pred
    fun extra g (vs, bs) =
      if Tab.defined projections g then (vs, bs) else
        let val ((orig, _), _, _) = the (Tab.lookup functions g)
        in (map2 (fn (v, cs) => fn (_, os) => (v, subtract (op =) (supers os) cs)) vs orig, bs) end
    val members = Tab.fold (fn (f, (_, id)) => Tab.cons_list (id, f)) projections Tab.empty
    fun related id = Tab.lookup_list members id
    fun solve fs is =
      let
        val _ = changed := false
        fun propagate f b =
          let
            fun edge (g, ts) = transfer (cycle f g) ts (extra g (the (Tab.lookup fs g))) (demand is)
          in fold edge (fst (the (Tab.lookup analysis f))) b end
        val fs' = Tab.map propagate fs
        fun inherit (id as Class_Instance _) (b as (vs, _)) =
              let
                val args = map (ITyVar o fst) vs
                fun merge q = transfer false args q add
                val above = required id
              in b |> fold (merge o the o Tab.lookup fs') (related id)
                |> fold merge (map_filter (Tab.lookup is) above) end
          | inherit _ _ = error "Expected instance bounds"
        val is' = Tab.map inherit is
      in if !changed then solve fs' is' else (fs', is') end
    val (function_bounds, impl_bounds) = solve (Tab.map (K snd) analysis)
      (Tab.map (fn _ => fn (vs, _) => (vs, [])) instances)
    fun needs_standalone f =
      (case Tab.lookup projections f of
        NONE => true
      | SOME (_, id) =>
          let
            val (vs, bs) = the (Tab.lookup function_bounds f)
            val source = the (Tab.lookup impl_bounds id)
            val own = (map (apsnd supers) vs, bs)
            val _ = changed := false
            val _ = transfer false (map (ITyVar o fst) vs) source add own
          in !changed end)

    val standalone_functions = Tab.map (fn sym => fn _ => needs_standalone sym) projections
    fun standalone sym = the_default true (Tab.lookup standalone_functions sym)
    fun impl_of f = if standalone (Constant f) then NONE else Tab.lookup projections (Constant f)
    fun method_of f =
      (case impl_of f of
        SOME (p, id) => SOME (p, SOME id, the (Symtab.lookup params p))
      | NONE => Option.map (fn info => (f, NONE, info)) (Symtab.lookup params f))
    fun method_signature self d receiver =
      let val (ds, r) = unfold_fun d
          val apply = instantiate (Symtab.make [(self, receiver)])
      in (map apply ds, apply r) end
    fun method_call (c as {sym = Constant f, typargs, dictss, ...}: const) expected =
          (case method_of f of NONE => NONE
          | SOME (p, id, (cl, self, d)) =>
              let
                val actual = default (const_type c)
                val recv = the (Symtab.lookup (bind d actual) self)
                val ev = evidence typargs dictss
                val s = case id of
                    SOME (Class_Instance (k, _)) =>
                      let
                        val ((vs, ty), _, _) = the (lookup_fun f)
                        val sub = contextual ty (const_type c)
                          (if null (fst (unfold_fun d)) then expected else NONE)
                            (snd (infer_subst c ty))
                        val sub' = if length vs = length ev andalso length vs = length dictss then
                            fold (fn ((v, _), (u, ds)) =>
                              if null ds then I else Symtab.update (v, u))
                              (vs ~~ (ev ~~ dictss)) sub else sub
                        val template = the (Symtab.lookup (bind d (default ty)) self)
                        val parts = (case erase template of _ `%% ts => ts | _ => [])
                      in receiver k (map (instantiate sub') parts) end
                  | _ => the_default recv (find_first (fn u => compatible u (erase recv)) ev)
                val (ds, r) = method_signature self d s
              in SOME (p, cl, s, ds, r) end)
      | method_call _ _ = NONE

    fun source_for id p =
      get_first (fn f => case Tab.lookup projections f of
          SOME (q, _) => if q = p then Tab.lookup functions f else NONE
        | NONE => NONE) (related id)

    (* Choose each method body once, including methods whose implementation
       was removed by projection. *)
    datatype method_body = Equations of equation list | Native of const
      | Constructor of string | Missing
    fun prepare_methods (id as Class_Instance (k, cl)) (_, sources) =
          let
            val (vs, _) = the (Tab.lookup impl_bounds id)
            val recv = carrier k vs
            val (self, (_, ms)) = class_info cl
            fun method (p, d) =
              let
                val (ds, r) = method_signature self d recv
                fun fallback () = (case (ds, AList.lookup (op =) constructor_methods (id, p)) of
                    ([], SOME f) => Constructor f
                  | _ => Missing)
                val body = (case source_for id p of
                    SOME ((_, ty), rows as _ :: _, _) =>
                      Equations (method_rows self d vs ty ds r rows)
                  | _ => (case AList.lookup (op =) sources p of
                      SOME (c as {sym = Constant f, ...}) =>
                        if is_some (const_syntax f) andalso is_some (tyco_syntax k)
                        then Native c else fallback ()
                    | _ => fallback ()))
              in (p, ds, r, body) end
          in (recv, map method ms) end
      | prepare_methods _ _ = error "Expected a Rust class instance"
    val implementations = Tab.map prepare_methods instances

    (* The arity here is the equation boundary, not the number of
       arrows in an instantiation of the result. *)
    val boundaries = Tab.map (fn _ => fn ((_, ty), _, k) =>
      let val (ds, r) = unfold_fun_n k ty in (map default ds, default r) end) functions

    datatype dispatch =
        Direct of Code_Symbol.T * shape option list
      | Project of string * class * shape
      | Construct of string
      | Conditional | Product | Abort
      | Mapped of string * const_printer * bool
      | Expand of int
      | Indirect of shape
    fun invocation dispatch ds r expected xs =
      let
        val n = length xs
        val k = length ds
        val remaining = if n < k then arrow_shape (drop n ds) r else consume (n-k) r
        val inputs = take n (ds @ fst (flat_shape r))
      in {dispatch = dispatch, inputs = inputs, prefix = k, groups = r,
          produced = remaining, wanted = refine remaining expected} end

    (* A query shares results only for the same producer environment and the
       same declaration lookup. Expected shapes are supplied at uses only. *)
    fun inference result =
      let
        val producers = Unsynchronized.ref Symtab.empty
        fun producer env t =
          let
            val key = term_key t
            fun match (u, scope, answer) =
              if pointer_eq (u, t) andalso pointer_eq (scope, env) then SOME answer else NONE
          in case get_first match (Symtab.lookup_list (!producers) key) of
            SOME s => s
          | NONE =>
              let val answer = infer env t
              in producers := Symtab.cons_list (key, (t, env, answer)) (!producers); answer end
          end
        and infer env t =
          (case unfold_app t of
            (IConst c, xs) => SOME (#produced (application env NONE c xs))
          | (IVar (SOME x), xs) => Option.map (consume (length xs)) (Symtab.lookup env x)
          | ((v, a) `|=> (b, r), []) =>
              let val env' = bind_pat (IVar v) (default a) env
                  val u = refine (default r) (producer env' b)
              in SOME (if nondefault u then Fn ([default a], u) else default (a `-> r)) end
          | (ICase {term, clauses = [(p, b)], primitive, ...}, []) =>
              if mapped primitive then producer env primitive else
              (case producer env term of SOME s => producer (bind_pat p s env) b | NONE => NONE)
          | _ => Option.map default (recovered env t))
        and application env expected
          (c as {sym = Constant f, dom, range, typargs, dictss, ...}) xs =
          let
            val syntax = const_syntax f
            val method = if is_some syntax then NONE else method_call c expected
            val n = length dom
            val m = length xs
            val w = case (syntax, method) of (SOME (w, _), _) => w
              | (_, SOME (_, _, _, ds, _)) => length ds | _ => n
            val partial = m < w orelse (is_some syntax andalso w < m andalso m < n)
            fun plan dispatch ds r =
              let val use = if partial then Expand (if is_some method then w else n) else dispatch
              in invocation use ds r expected xs end
            fun ordinary () =
              let
                val fun_info = if is_some syntax then NONE else lookup_fun f
                val (d, initial) = infer_subst c (case fun_info of
                    SOME ((_, t), _, _) => t
                  | NONE => the_default (const_type c) (template f))
                val (vs, k, res) = (case fun_info of
                    SOME ((vs, _), _, k) => (map fst vs, k, result (Constant f))
                  | NONE => ([], Int.min (n, length (fst (unfold_fun d))), NONE))
                val (ds, rd) = unfold_fun_n k d
                val (_, u) = unfold_fun_n k (const_type c)
                val tab = contextual rd u expected initial
                val ev = if length vs = length typargs andalso length dictss = length vs
                  then filter (fn (_, (_, ds)) => not (null ds))
                    (vs ~~ (evidence typargs dictss ~~ dictss))
                  else []
                fun impose acc = fold (fn (v, (s, _)) => Symtab.update (v, s)) ev acc
                fun improve (a, x) acc = (case x of
                    IVar _ => adjust a x acc
                  | _ `|=> _ => adjust a x acc
                  | _ => (case unfold_const_app x of SOME ({sym = Constant g, ...}, _) =>
                      if is_some (lookup_fun g) then adjust a x acc else acc | _ => acc))
                and adjust a x acc = (case producer env x of
                    SOME s => if nondefault s then merge_env (bind a s) acc else acc
                  | NONE => acc)
                val given_count = Int.min (length ds, length xs)
                (* An opaque printer is free to ignore any of its arguments. *)
                val sub = if is_none fun_info then tab
                  else impose (fold improve (take given_count ds ~~ take given_count xs)
                    (impose tab))
                val args = map (instantiate sub) ds
                val ret = subst sub (the_default (default rd) res)
                val (given, rest) = unfold_fun_n n d
                val extra = subtract (op =) (maps tyvars given) (tyvars rest)
                val types = if null extra orelse is_none fun_info then []
                  else map (Symtab.lookup sub) (tyvars d)
              in case syntax of
                  SOME (_, print) =>
                    let
                      val annotate = case range of k `%% (_ :: _) =>
                          m = n andalso is_some (tyco_syntax k) | _ => false
                      val dispatch = if native_if andalso f = if_c andalso m = 3 then Conditional
                        else if native_pair andalso f = pair_c andalso m = 2 then Product
                        else Mapped (f, print, annotate)
                    in plan dispatch (take w args) (arrow_shape (drop w args) ret) end
                | NONE => plan (Direct (Constant f, types)) args ret
              end
          in if f = abort_c andalso (is_none syntax orelse
                (operation f Mapping.Abort andalso is_none (tyco_syntax literal_t)))
              then invocation (if m < 2 then Expand 2 else Abort)
                (map default dom) (default range) expected xs
            else case method of
                SOME (p, cl, recv, ds, r) => plan (Project (p, cl, recv)) ds r
              | NONE => (case lookup f of
                  SOME _ => let val r = refine (default range) expected
                    in plan (Construct f) (fields_of f r) r end
                | NONE => ordinary ())
          end
          | application _ _ _ _ = error "Expected a constant symbol"
      in (producer, application) end

    (* Do not publish results obtained by cutting a recursive call as facts
       for another query. Only completed roots define declaration signatures. *)
    val signatures =
      let
        (* Only an arrow returning another arrow can be regrouped. A result
           without such a position has a unique shape after erasure. *)
        fun flexible s = memo (fn go => fn
              Fn (xs, r) => length xs > 1 orelse exists go xs orelse go r
            | App (_, xs) => exists go xs
            | V _ => false) s
        val fixed = Tab.fold (fn (sym, (_, s)) =>
          if flexible s then I else Tab.update (sym, s)) boundaries Tab.empty
        val complete = Unsynchronized.ref fixed
        val cuts = Unsynchronized.ref 0
        fun result stack sym =
          (case Tab.lookup (!complete) sym of
            SOME s => SOME s
          | NONE => if member (op =) stack sym then (cuts := !cuts + 1; NONE) else
              let
                val start = !cuts
                val (_, eqs, _) = the (Tab.lookup functions sym)
                val (ds, ordinary) = the (Tab.lookup boundaries sym)
                val (producer, _) = inference (result (sym :: stack))
                fun shape ((ps, b), _) =
                  refine ordinary (producer (fold2 bind_pat ps ds Symtab.empty) b)
                val s = case map shape eqs of
                  [] => ordinary
                | x :: xs => if (case x of App _ => true | _ => nondefault x)
                    andalso forall (same x) xs then x else ordinary
                val _ = if !cuts = start then complete := Tab.update (sym, s) (!complete) else ()
              in SOME s end)
      in Tab.map (fn sym => fn (ds, _) => (ds, the (result [] sym))) boundaries end
    val (producer, application) = inference (Option.map snd o Tab.lookup signatures)
    fun indirect env expected h xs =
      let
        val s = case producer env h of SOME s => s | NONE => error "Cannot recover Rust callee"
        val (ds, r) = flat_shape s
      in if length xs < length ds then invocation (Expand (length ds)) ds r expected xs
        else invocation (Indirect s) [] s expected xs end

    val ids = if module_name = "" then identifiers
      else fold (force (Long_Name.explode module_name)) syms identifiers
    val reserved = distinct (op =) (reserved_syms @ map fst includes)
    fun generic_names sym = (case node sym of
        Datatype (vs, _) => vs
      | Fun (((vs, _), _), _) => map fst vs
      | Classinst {vs, ...} => map fst vs
      | _ => [])
    val type_names = map upper (maps generic_names syms) @
      ["Rc", "PhantomData", "Clone", "Sized", "Fn", "BigInt", "T"]
    (* Each input symbol owns at most one namespace slot. Several impls
       can live there alongside the original function or data declaration. *)
    datatype item = Original of stmt | Implementation of Code_Symbol.T
    fun representative id = case related id of f :: _ => f | [] => id
    fun host (id as Class_Instance (k, _)) =
          if Tab.defined explicit id then representative id
          else (case Symtab.lookup decls k of
            SOME (_, _ :: _) => Type_Constructor k
          | _ => representative (hd (descendants id)))
      | host _ = error "Expected an instance host"
    val hosted =
      fold (fn id => Tab.cons_list (host id, Implementation id)) (Tab.keys instances) Tab.empty
    fun modify (sym, (ex, stmt)) =
      let
        val keep = case stmt of
            Fun (_, NONE) => standalone sym
          | Class _ => true
          | Datatype _ => true
          | _ => false
        val items = (if keep then [Original stmt] else []) @ Tab.lookup_list hosted sym
      in if null items then NONE else SOME (ex, items) end
    val {deresolver, hierarchical_program} = Code_Namespace.hierarchical_program ctxt
      {module_name = module_name, reserved = Name.make_context reserved, identifiers = ids,
       empty_nsp = (Name.make_context reserved, Name.make_context (type_names @ reserved)),
       namify_module = pair, namify_stmt = namify, cyclic_modules = true,
       class_transitive = false, class_relation_public = true, empty_data = (),
       memorize_data = K I, modify_stmts = map modify} exports program
    (* Keep the logical path assigned by Code_Namespace. Resolve only
       after all the documents of the owning module have contributed. *)
    val logical =
      Tab.make (map (fn s => (s, split_last (Long_Name.explode (deresolver [] s)))) syms)
    fun locate s = the (Tab.lookup logical s)
    val base = snd o locate
    fun reference prefix sym =
      let val (owner, b) = locate sym
      in if owner = prefix then str b else path_doc (Mapping.Crate, owner @ [b]) end
    fun reserve prefix b = Symtab.map_default (Long_Name.implode prefix, Symtab.empty)
      (Symtab.update (b, ()))
    fun child [] = I
      | child xs = let val (parent, m) = split_last xs in reserve parent m #> child parent end
    fun register_local sym =
      let val (prefix, b) = locate sym
      in child prefix #> (case modify (sym, (Code_Namespace.Public, node sym)) of
          SOME (_, Original _ :: _) => reserve prefix b | _ => I) end
    val occupied = fold register_local syms Symtab.empty
    fun local_names prefix = the_default Symtab.empty
      (Symtab.lookup occupied (Long_Name.implode prefix))
    val unavailable = Name.make_context (reserved @ map upper (maps generic_names syms))
    fun resolution prefix paths =
      let
        fun unique (b, [p]) =
              if Name.is_declared unavailable b orelse Symtab.defined (local_names prefix) b
              then NONE else SOME (b, p)
          | unique _ = NONE
        val shorts = Symtab.make (map_filter unique (Symtab.dest paths))
        fun resolve p = let val b = basename p in
          if Symtab.lookup shorts b = SOME p then b else Mapping.spelling p end
        fun import (_, p) =
          if p = box_path then NONE
          else if p = rc_path orelse p = marker_path then SOME (space_implode "::" (snd p))
          else SOME (Mapping.spelling p)
      in (resolve, sort_strings (map_filter import (Symtab.dest shorts))) end

    fun packages sym = (case fact sym of
        SOME (Mapping.Requires ps) => ps
      | SOME (Mapping.Value_Pattern ps) => ps
      | SOME (Mapping.Carrier path) => Mapping.packages path
      | SOME (Mapping.Operation (Mapping.Associated (path, _))) => Mapping.packages path
      | _ => [])


    (* Statements *)

    fun translate prefix (sym, item) =
      let
        val name = reference prefix
        fun trait cl = (case class_syntax cl of SOME s => str s | NONE => name (Type_Class cl))
        fun bounds cs = join " + " (str "Clone" :: map trait cs @ [str "'static"])
        fun shape_ty (V "$Self") = str "Self"
          | shape_ty (V v) = str (upper v)
          | shape_ty (Fn (ds, r)) = fn_type (map shape_ty ds) (shape_ty r)
          | shape_ty (App (k, xs)) =
              (case tyco_syntax k of
                SOME (_, print) =>
                  let
                    val slots = map_index (fn (i, x) => (string_of_int i, x)) xs
                    fun slot embed _ (ITyVar v) =
                      embed (shape_ty (the (AList.lookup (op =) slots v)))
                      | slot _ _ _ = error "Expected a Rust type slot"
                    val sym = Type_Constructor k
                  in case fact sym of
                      SOME (Mapping.Runtime path) => cat [path_doc path, generic (map shape_ty xs)]
                    | SOME Mapping.Tuple => args (map shape_ty xs)
                    | _ => requires (packages sym)
                      (opaque (fn embed => print (slot embed) NOBR (map (ITyVar o fst) slots)))
                  end
              | NONE => cat [name (Type_Constructor k), generic (map shape_ty xs)])
        val ty = shape_ty o default
        fun construct c range ps =
          let
            val {parent, params, hidden, fields, ...} = layout c
            val ts = (case range of App (_, us) => us | _ => error "Expected constructor result")
            val subst = the o AList.lookup (op =) (params ~~ ts)
            val used = hidden @ maps (tyvars o fst) fields
            fun slot v = if member (op =) used v then str "_" else shape_ty (subst v)
            val types = if forall (member (op =) used) params then [] else map slot params
            val values = map2 (fn (_, b) => if b then box else I) fields ps
            fun phantom_value v = cat [phantom, fish [shape_ty (subst v)]]
          in cat [name (Type_Constructor parent), fish types, str ("::" ^ base (Constant c)),
            suffix (values @ map phantom_value hidden)] end
        fun variant c ps = (case lookup c of
            SOME {parent, hidden, ...} => cat [name (Type_Constructor parent), str ("::" ^
              base (Constant c)), suffix (ps @ map (K phantom) hidden)]
          | NONE => if native_pair andalso c = pair_c then args ps else
              (case const_syntax c of
                SOME (_, Plain_printer text) => cat [str text, suffix ps]
              | SOME (_, Complex_printer print) =>
                  let
                    val slots = map_index (fn (i, x) => (string_of_int i, x)) ps
                    fun slot embed _ _ (IVar (SOME v)) = embed (the (AList.lookup (op =) slots v))
                      | slot _ _ _ _ = error "Invalid mapped pattern slot"
                  in opaque (fn embed => print (slot embed) NONE empty NOBR
                    (map (fn (v, _) => (IVar (SOME v), ITyVar v)) slots)) end
              | _ => error ("Unsupported mapped pattern " ^ c)))
        fun parts p = (case unfold_const_app p of
            SOME ({sym = Constant c, ...}, ps) => (c, ps)
          | _ => error "Expected a constructor pattern")
        fun boxes c ps = (case lookup c of SOME d => map snd (#fields d)
          | NONE => replicate (length ps) false)
        fun direct (IVar _) = true
          | direct p = let val (c, ps) = parts p
              in case lookup c of SOME {single, fields, ...} =>
                single andalso not (exists snd fields) andalso forall direct ps
              | NONE => false end
        fun fresh x vars =
          let val vars' = intro_vars [x] vars in (lookup_var vars' x, vars') end
        fun temporary x (env, used) =
          let val (v, used') = Name.variant x used in (v, (env, used')) end
        fun guarded c = (case fact (Constant c) of
            SOME (Mapping.Value_Pattern _) => true | _ => false)
        fun needs_matrix (IVar _) = false
          | needs_matrix p = let val (c, ps) = parts p
              in guarded c orelse exists (fn (b, u) =>
                if b then not (is_IVar u) else needs_matrix u) (boxes c ps ~~ ps) end
        fun pattern (IVar NONE) vars = ((str "_", []), vars)
          | pattern (IVar (SOME x)) vars =
              let val (v, vars') = fresh x vars in ((str v, []), vars') end
          | pattern p vars =
              let
                val (c, ps) = parts p
                fun field (_, IVar NONE) vs = ((str "_", []), vs)
                  | field (false, u) vs = pattern u vs
                  | field (true, u) vs =
                      let
                        val (z, vs') = temporary "p0" vs
                        val ((pat, pre), vs'') = pattern u vs'
                      in ((str z, let_value pat (str ("*" ^ z)) :: pre), vs'') end
                val (docs, vars') = fold_map field (boxes c ps ~~ ps) vars
              in ((variant c (map fst docs), maps snd docs), vars') end

        (* Each row carries its own substitutions. Split in source order,
           retaining wildcard rows both in every specialization and by default. *)
        fun matrix emit value vars subjects eqs =
          let
            (* A mapped numeral is one closed value. Distinguish its digits
               before specializing rows, and pass the intact Thingol term
               to the numeral syntax only when building the guard. *)
            fun digits t = (case parts t of
                (k, []) => [k]
              | (k, [u]) => k :: digits u
              | _ => error "Expected a numeral pattern")
            fun head p =
              let val (c, fields) = parts p
              in if guarded c then ((c, maps digits fields), [], p)
                else ((c, []), fields, p) end
            fun column (IVar (SOME x), e) bs = (x, e) :: bs
              | column (IVar NONE, _) bs = bs
              | column _ _ = error "Expected a pattern variable"
            fun finish vs bs payload =
              let
                fun bind (x, (_, SOME alias)) ((env, used), docs) =
                      ((Symtab.update (x, alias) env, used), docs)
                  | bind (x, (e, NONE)) (env, docs) =
                  let val (v, env') = fresh x env
                  in (env', let_value (str v) e :: docs) end
                val (vs', prefix) = fold bind bs (vs, [])
              in block prefix (emit vs' payload) end
            fun compile _ _ [] = failure
              | compile vs [] ((_, bs, payload) :: _) = finish vs bs payload
              | compile vs ((e, alias) :: es) rs =
                let
                  val ps = map (hd o #1) rs
                  val heads = distinct (fn ((k, _, _), (h, _, _)) => k = h)
                    (map head (filter_out is_IVar ps))
                  val save = not (null heads) andalso
                    exists (fn IVar (SOME _) => true | _ => false) ps
                  val (whole, vs') = if save then temporary "whole0" vs else ("", vs)
                  val saved = if save then (str whole, SOME whole) else (e, alias)
                  fun specialize key blanks (ps, bs, payload) =
                    let val (p, tail) = (hd ps, tl ps)
                    in if is_IVar p then SOME (blanks @ tail, column (p, saved) bs, payload)
                      else let val (id, fields, _) = head p in
                        if SOME id = key then SOME (fields @ tail, bs, payload) else NONE end end
                  fun branch (id as (c, _), fields, p) =
                    let
                      val next = map_filter (specialize (SOME id) (map (K (IVar NONE)) fields)) rs
                      fun split (i, boxed) env =
                        let
                          val pats = map (fn (us, _, _) => nth us i) next
                          val inline = forall is_IVar pats andalso not boxed
                          val stem = if inline then the_default "p0"
                            (get_first (fn IVar v => v | _ => NONE) pats) else "p0"
                          val (x, env') = temporary stem env
                          val doc = str (if boxed then "*" ^ x else x)
                        in ((str x, (doc, if boxed then NONE else SOME x)), env') end
                    in if guarded c then
                        let
                          val (x, inner) = temporary "value" vs'
                          val pat = cat [str x, str " if ", str x, str " == ", value p]
                        in arm pat (compile inner es next) end
                      else
                        let val (docs, inner) = fold_map split (map_index I (boxes c fields)) vs'
                        in arm (variant c (map fst docs))
                          (compile inner (map snd docs @ es) next) end
                    end
                  val other = compile vs' es (map_filter (specialize NONE []) rs)
                in if null heads then other
                  else if save then block [let_value (str whole) e]
                    (matching (clone whole) (map branch heads) other)
                  else matching e (map branch heads) other end
          in compile vars (map (rpair NONE) subjects)
            (map (fn ((ps, b), th) => (ps, [], (ps, b, th))) eqs) end

        (* An adapter owns its input exactly once. Local conversion
           functions are entered before their fields, including mutual recursion. *)
        fun convert vars source target value =
          if same source target then value
          else if not (compatible source (erase target)) then
            error "Rust conversion changes HOL type"
          else
          let
            val names = Unsynchronized.ref (snd vars)
            fun alloc stem = let val (v, ns) = Name.variant stem (!names)
              in names := ns; v end
            val helpers = Unsynchronized.ref []
            val defs = Unsynchronized.ref []
            fun depth s = memo (fn go => fn V _ => 0
              | App (_, xs) => 1 + fold (Integer.max o go) xs 0
              | Fn (xs, r) => 1 + fold (Integer.max o go) xs (go r)) s
            fun adapt path a b e =
              if same a b then e else
              (case (a, b) of
                (Fn _, Fn _) =>
                  let
                    val f = alloc "callback"
                    val (inputs, out) = flat_shape a
                    fun wrap held (s as Fn (ds, r)) =
                          let
                            val args = map (fn d => (alloc "arg", d)) ds
                            val params = map (fn (x, d) => typed x (shape_ty d)) args
                            val copies = if null held then [] else map (fn v =>
                              let_value (str v) (clone v)) (f :: map fst held)
                            val body = wrap (held @ args) r
                          in block copies (cat [rc, str "::new(move |", join ", " params,
                            str "| -> ", shape_ty r, str " ", braces [body],
                              str ") as ", shape_ty s]) end
                      | wrap held r =
                          let val xs =
                            map2 (fn (x, d) => fn u => adapt path d u (clone x)) held inputs
                          in adapt path out r (apply_groups (str f) a xs) end
                  in block [let_value (str f) e] (wrap [] b) end
              | (App (k, xs), App (h, ys)) =>
                  if k <> h orelse length xs <> length ys then error "Incompatible Rust containers"
                  else
                    let
                      fun found (u, v, helper) =
                        if same a u andalso same b v then SOME helper else NONE
                      fun generate () =
                        let
                          val id = alloc "rust_convert"
                          val _ = helpers := (a, b, id) :: !helpers
                          val d = depth a
                          val _ = if exists (fn (key, n) => k = key andalso n < d) path then
                              error ("Growing container conversion " ^ k) else ()
                          fun field (x, boxed) u v =
                            let val doc =
                              adapt ((k, d) :: path) u v (str (if boxed then "*" ^ x else x))
                            in doc end
                          fun rebuild c =
                            let
                              val ds = fields_of c a
                              val es = fields_of c b
                              val fields = map (fn _ => alloc "field") ds
                              val ps = variant c (map str fields)
                              val docs = map2 (fn (x, u) => field x u)
                                ((fields ~~ boxes c fields) ~~ ds) es
                            in arm ps (if c = pair_c andalso native_pair then args docs
                              else construct c b docs) end
                          val cs = if k = prod_t andalso native_pair then [pair_c]
                            else (case Symtab.lookup decls k of SOME (_, cs) => map (fst o fst) cs
                              | NONE => [])
                          val _ = if null cs then error ("Opaque Rust container " ^ k) else ()
                          val generics =
                            map (fn v => str (upper v ^ ": Clone + 'static")) (tyvars (erase a))
                          val body = matching (str "value") (map rebuild cs) failure
                          val def = cat [str ("fn " ^ id), generic generics,
                            args [typed "value" (shape_ty a)],
                            str " -> ", shape_ty b, str " ", braces [body]]
                        in defs := def :: !defs; id end
                      val helper =
                        case get_first found (!helpers) of SOME id => id | NONE => generate ()
                    in call (str helper) [e] end
              | _ => error "Incompatible Rust representation")
            val expr = adapt [] source target value
          in block (!defs) expr end

        (* Diverging expressions need the operand type even in an
           overloaded operation. The delayed computation is never printed. *)
        fun annotate (vars:var_ctxt) s e =
          let
            val id = if Name.is_declared (snd vars) (basename identity_path)
              then str (Mapping.spelling identity_path) else path_doc identity_path
          in call (cat [id, fish [shape_ty s]]) [e] end
        fun abort vars s message =
          let
            val _ = if is_some (lookup literal_c) andalso is_none (const_syntax literal_c) then ()
              else error "Rust abort requires the standard String.Literal constructor"
            val tail = if snd (List.last (#fields (layout literal_c))) then "*rest" else "rest"
            val bits = map (fn i => "bit" ^ string_of_int i) (0 upto 6)
            val pattern = variant literal_c (map str (bits @ ["rest"]))
            val byte = space_implode " | " (map_index (fn (i, b) =>
              "((" ^ b ^ " as u8) << " ^ string_of_int i ^ ")") bits)
            val body = braces [cat [str "let mut text = ", message, str ";"],
              str "let mut message = ::std::string::String::new();",
              cat [str "while let ", pattern, str " = text ", braces [
                str ("message.push(::std::primitive::char::from(" ^ byte ^ "));"),
                str ("text = " ^ tail ^ ";")]], str "panic!(\"{}\", message)"]
          in annotate vars s body end

        fun known env t = (case producer env t of SOME s => s
          | NONE => error "Cannot recover Rust value layout")
        fun distribute t [] = t
          | distribute (ICase {term, typ, clauses, primitive}) xs =
              if mapped primitive then primitive `$$ xs else
                ICase {term = term, typ = typ,
                  clauses = map (apsnd (fn b => distribute b xs)) clauses,
                  primitive = IVar NONE}
          | distribute t xs = t `$$ xs

        (* The operand flag is separate from Isabelle fixity: an opaque
           syntax can request NOBR even on the left of an infix operator. *)
        fun term th (ctx as (vars, env)) expected operand fx t =
          let
            fun sub s = term th ctx s false NOBR
            fun grouped p = if operand then par p else p

            fun actual s = refine s expected
            fun deliver s e = convert vars s (actual s) e
            fun app h xs =
              let
                val {dispatch, inputs, prefix, groups, produced, wanted} =
                  (case h of IConst c => application env expected c xs
                    | _ => indirect env expected h xs)
                fun result value = convert vars produced wanted value
                fun arguments () = map2 (sub o SOME) inputs xs
                fun ordinary head =
                  let val (args, more) = chop prefix (arguments ())
                  in result (apply_groups (call head args) groups more) end
                fun registered f print =
                  let
                    val (front, rest) = chop prefix xs
                    val (ds, more) = chop prefix inputs
                    val slots = front ~~ ds
                    val pending = Unsynchronized.ref slots
                    (* A callback may reorder, duplicate, or omit requests. Consume
                       a shared occurrence at most once before reusing its slot. *)
                    fun request embed vs fxy u =
                      let
                        val s = case AList.lookup pointer_eq (!pending) u of
                            NONE => AList.lookup pointer_eq slots u
                          | SOME a => (pending := AList.delete pointer_eq u (!pending); SOME a)
                      in embed (term th (vs, env) s true fxy u) end
                    val head = case (h, print) of
                        (_, Plain_printer s) => if prefix = 0 then str s else
                          call (str s) (map2 (sub o SOME) ds front)
                      | (IConst {dom, ...}, Complex_printer p) =>
                          (case fact (Constant f) of
                            SOME (Mapping.Operation (Mapping.Associated (path, m))) =>
                              call (cat [path_doc path, str ("::" ^ m)])
                                (map2 (fn d => term th ctx (SOME d) true NOBR) ds front)
                          | _ => opaque (fn embed =>
                            p (request embed) th vars fx (front ~~ take prefix dom)))
                      | _ => error "Expected mapped constant"
                  in apply_groups head groups (map2 (sub o SOME) more rest) end
              in case dispatch of
                  Expand n => closure false th ctx wanted
                    (case h of IConst c => saturated_application n (c, xs) | _ => t)
                | Abort => abort vars wanted (sub NONE (hd xs))
                | Conditional => grouped (cond (sub NONE (hd xs))
                    (sub (SOME wanted) (nth xs 1)) (sub (SOME wanted) (nth xs 2)))
                | Product => args (arguments ())
                | Mapped (f, print, typed) =>
                    let val doc = requires (packages (Constant f)) (registered f print)
                    in result (if typed then annotate vars produced doc else doc) end
                | Construct f => construct f produced (arguments ())
                | Direct (sym, types) =>
                    let val generics = map (fn SOME s => shape_ty s | NONE => str "_") types
                    in ordinary (cat [name sym, fish generics]) end
                | Project (p, cl, recv) => ordinary (cat [str "<", shape_ty recv,
                    str " as ", trait cl, str (">::" ^ base (Constant p))])
                | Indirect s =>
                    let val callee = case h of IVar (SOME v) => str (lookup_var vars v)
                          | _ `|=> _ => closure true th ctx s h
                          | _ => term th ctx (SOME s) true NOBR h
                    in result (apply_groups callee groups (arguments ())) end
              end
          in case t of
            IVar (SOME x) => deliver (the (Symtab.lookup env x)) (clone (lookup_var vars x))
          | IVar NONE => error "Anonymous Rust value"
          | _ `|=> _ => closure false th ctx (actual (known env t)) t
          | ICase {term = scrut, typ, clauses, primitive} =>
              if mapped primitive then term th ctx expected operand fx primitive
              else if null clauses then
                let val e = str "panic!(\"empty case\")"
                in case expected of SOME s => annotate vars s e
                 | NONE =>
                   (case recovered env t of SOME u => annotate vars (default u) e | NONE => e) end
              else
                let val s = refine (default typ) (producer env scrut)
                in grouped (rows ctx expected [s] [sub (SOME s) scrut]
                  (map (fn (p, b) => prune (([p], b), th)) clauses)) end
          | _ => uncurry app (unfold_app t)
          end
        and closure immediate th (vars, env) (s as Fn (ds, r)) t =
          let
            val free = add_distinct_varnames t []
            (* Keep the owned-capture suffix recognizable to downstream consumers. *)
            fun capture x (names, used) =
              let
                val source = lookup_var (names, used) x
                val (v, used') = Name.variant (source ^ "_cap") used
              in (let_value (str v) (clone source), (Symtab.update (x, v) names, used')) end
            val (pre, vs) = fold_map capture (filter (Symtab.defined env) free) vars
            fun peel [] b = ([], b)
              | peel (args as _ :: rest) b =
                let fun expand () =
                  let
                    val used = Name.make_context (all_names b [])
                    val ps = map (IVar o SOME) (Name.invent used "a" (length args))
                  in (ps, distribute b ps) end
                in case split_distinct_pat_abs b of
                  SOME ((p, _), u) => if direct p then apfst (cons p) (peel rest u)
                    else (case b of (v, _) `|=> (body, _) =>
                      apfst (cons (IVar v)) (peel rest body) | _ => expand ())
                | NONE => expand () end
            val (ps, b) = peel ds t
            val (pats, vs') = fold_map pattern ps vs
            val env' = fold2 bind_pat ps ds env
            val params = map2 (fn (p, _) => fn a => cat [p, str ": ", shape_ty a]) pats ds
            val body = tail_body th (vs', env') r b
            val lambda = cat [rc, str "::new(move |", join ", " params, str "|",
              if immediate then str "" else cat [str " -> ", shape_ty r], str " ", braces [body],
              str ")", if immediate then str "" else cat [str " as ", shape_ty s]]
          in block pre lambda end
          | closure _ _ _ _ _ = error "Expected Rust function type"
        and tail_body th (ctx as (vars, env)) result t =
          let
            fun step (ic as ICase {primitive, ...}) =
                  if mapped primitive then NONE else split_let ic
              | step _ = NONE
            val (bindings, body) = unfoldr step t
            fun bind_one ((p, typ), u) (vs, scope) =
              let
                val s = refine (default typ) (producer scope u)
                val doc = term th (vs, scope) (SOME s) false NOBR u
                val ((pat, _), vs') = pattern p vs
              in (let_value pat doc, (vs', bind_pat p s scope)) end
          in if null bindings orelse not (forall (direct o fst o fst) bindings)
            then term th ctx (SOME result) false NOBR t
            else
              let val (docs, inner) = fold_map bind_one bindings (vars, env)
              in lines (docs @ [term th inner (SOME result) false NOBR body]) end
          end
        and rows (vars, env) expected shapes subjects eqs =
          let
            fun emit vs (ps, rhs, th) =
              term th (vs, fold2 bind_pat ps shapes env) expected false NOBR rhs
            fun row ((ps, rhs), th) =
              let val (docs, vs) = fold_map pattern ps vars
              in (tuple (map fst docs), block (maps snd docs) (emit vs (ps, rhs, th))) end
          in if exists (exists needs_matrix o fst o fst) eqs then
              matrix emit (term NONE (vars, env) NONE true NOBR) vars subjects eqs
            else case eqs of
            [e as ((ps, _), _)] =>
              if forall direct ps then
                let val (pat, expr) = row e
                in block [let_value pat (tuple subjects)] expr end
              else matching (tuple subjects) [uncurry arm (row e)] failure
          | _ => matching (tuple subjects) (map (uncurry arm o row) eqs) failure end

        fun binding head generics predicates shapes ret equations fallback =
          let
            val k = length shapes
            fun reserve_calls ((ps, b), _) =
              let
                fun called (s as Constant f) =
                      if Tab.defined functions s andalso is_none (impl_of f)
                        then SOME (base s) else NONE
                  | called _ = NONE
              in map_filter called (fold add_distinct_constsyms (b :: ps) []) end
            val init = make_vars (distinct (op =) (reserved @ maps reserve_calls equations))
            val lhs = map (fst o fst) equations
            val names = if null lhs then Name.invent Name.context "x" k else aux_params init lhs
            val vars = intro_vars names init
            val params = map2 (fn v => typed v o shape_ty) names shapes
            fun dispatch () = rows (vars, Symtab.empty) (SOME ret) shapes (map str names) equations
            val body = (case equations of
              [] => fallback (map str names)
            | [((ps, rhs), th)] => if forall is_IVar ps then
                tail_body th (intro_vars (map2 (fn IVar (SOME x) => K x | _ => I) ps names) init,
                  fold2 bind_pat ps shapes Symtab.empty) ret rhs
                else dispatch ()
            | _ => dispatch ())
          in cat [str head, generics, str " ", args params, str " -> ", shape_ty ret, str " ",
            predicates, braces [body]] end
        fun where_doc [] = str ""
          | where_doc docs = cat [str "where ", join ", " docs, str " "]
        fun bound (v, cs) = cat [str (upper v ^ ": "), bounds cs]
        fun compound bs = map (fn (t, c) => cat [ty t, str ": ", trait c]) bs
        fun tagged [] p = p
          | tagged _ p = lines [str "// @isabelle2rust:compound_where", p]
        fun function () =
          let
            val ((declared, typ), eqs, k) = the (Tab.lookup functions sym)
            val (vs, bs) = the (Tab.lookup function_bounds sym)
            val (ds, ret) = the (Tab.lookup signatures sym)
            val f = case sym of Constant f => f | _ => base sym
            val head = "pub fn " ^ base sym
            val generics = generic (map (str o upper) (tyvars typ))
            val predicates = where_doc (map bound vs @ compound bs)
            val panic = panic_message f
            (* Exception stubs take a parameter for each nonempty sort.
               Ordinary calls use the arity of the equations. *)
            val sorted = length (filter_out (null o snd) declared)
            val doc = if null eqs andalso sorted > 0 then
                let
                  val ts = take (k + sorted) (map erase ds @ [snd (unfold_fun typ)])
                  val ps = map_index (fn (i, t) => typed ("x" ^ string_of_int i) (ty t)) ts
                in cat [str head, generics, args ps, str " -> ! ", predicates, braces [panic]] end
              else binding head generics predicates ds ret eqs (K panic)
          in tagged bs doc end

        fun implementation id cl =
          let
            val (vs, bs) = the (Tab.lookup impl_bounds id)
            val (recv, ms) = the (Tab.lookup implementations id)
            fun method (p, ds, r, body) =
              let
                val eqs = case body of Equations rows => rows | _ => []
                fun fallback _ = (case body of
                    Constructor f => construct f r []
                  | Native c =>
                      let
                        val xs = Name.invent Name.context "x" (length ds)
                        val ctx = (intro_vars xs (make_vars reserved), Symtab.make (xs ~~ ds))
                      in term NONE ctx (SOME r) false NOBR (IConst c `$$ map (IVar o SOME) xs) end
                  | _ => panic_message ("unimplemented instance method: " ^ p))
              in binding ("fn " ^ base (Constant p)) (str "") (str "") ds r eqs fallback end
          in tagged bs (cat [str "impl", generic (map bound vs), str " ", trait cl, str " for ",
            shape_ty recv, str " ", where_doc (compound bs),
            if null ms then str "{}" else braces (map method ms)]) end
        fun trait_decl cl =
          let
            val (self, (_, ms)) = class_info cl
            val inherit = case map trait (parents cl) of
                [] => str "" | ts => cat [str ": ", join " + " ts]
            fun proto (p, d) =
              let val (ds, r) = method_signature self d (V "$Self")
              in cat [str ("fn " ^ base (Constant p)),
                args (map_index (fn (i, s) => typed ("x" ^ string_of_int i) (shape_ty s)) ds),
                str " -> ", shape_ty r, str " where Self: Sized;"] end
          in cat [str "pub trait ", trait cl, inherit, str " ", braces (map proto ms)] end
      in
        (case item of
          Original (Fun _) => function ()
        | Original (Datatype (vs, cs)) => data_decl base ty (case sym of Type_Constructor k => k
            | _ => error "Expected type symbol") vs cs layout
        | Original (Class _) => trait_decl
          (case sym of Type_Class c => c | _ => error "Expected class")
        | Implementation (id as Class_Instance (_, cl)) => implementation id cl
        | _ => error "Unsupported Rust item")
      end


    (* Namespace traversal constructs documents bottom up. Resolving a child
       seals its imports; only Cargo requirements flow to its parent. *)
    fun statement prefix (sym, (_, items)) =
      ("", decorate lexical (lines (map (fn item => translate prefix (sym, item)) items)))
    fun print_module prefix m _ children =
      let
        val items = lines (map snd children)
        val (paths, ps) = demands items (Symtab.empty, [])
        val (resolve, imports) = resolution prefix paths
        val uses = map (fn p => str ("use " ^ p ^ ";")) imports
        val body = lines (uses @ [raw (emit resolve items)])
        val doc = if length prefix = 1 then body
          else cat [str ("pub mod " ^ m ^ " "), braces [body]]
      in (m, requires ps doc) end
    val modules = Code_Namespace.print_hierarchical {print_module = print_module,
      print_stmt = statement, lift_markup = apsnd o decorate} hierarchical_program
    val raw_modules = map (fn (m, p) => (m, requires (packages (Module m))
      (lines [str "// @isabelle2rust:raw_code_module", raw p]))) includes
    val produced = raw_modules @ modules
    val empty_modules = subtract (op =) (map fst produced) (Symtab.keys (local_names []))
    val files = produced @ map (rpair (str "")) empty_modules
    val names = rev (distinct (op =) (map fst files))
    val lib = lines (map (fn m => str ("pub mod " ^ m ^ ";")) names)
    val selected = snd (fold (demands o snd) files (Symtab.empty, []))
    val uses = member (op =) selected
    val dependencies =
        (if uses Mapping.BigInt then ["num-bigint = \"0.4.6\""] else []) @
        (if uses Mapping.BigInt orelse uses Mapping.NumTraits
          then ["num-traits = \"0.2.19\""] else []) @
        (if uses Mapping.Dashu then ["dashu-int = \"0.4\""] else [])
    val manifest = lines (map str (["[package]", "name = \"isabelle_exported\"",
      "version = \"0.1.0\"", "edition = \"2024\"", "", "[lints.rust]",
      "unused = \"allow\"", "nonstandard_style = \"allow\"",
      "unreachable_patterns = \"allow\"", "", "[dependencies]"] @ dependencies))
    val cargo = ([\<^verbatim>\<open>Cargo.toml\<close>], qualified manifest)
    val library = (["src", \<^verbatim>\<open>lib.rs\<close>], qualified lib)
    fun module_file (m, d) = (["src", m ^ ".rs"], qualified d)
  in
    (Code_Target.Hierarchy (cargo :: library :: map module_file files), try (deresolver []))
  end;

fun number n =
  let fun bytes m = (if m < 256 then [] else bytes (m div 256)) @ [string_of_int (m mod 256)]
  in (if n < 0 then "-" else "") ^
    "num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &["
      ^ Library.commas (bytes (abs n)) ^ "])" end;


(** Isar setup **)

val serializer : Code_Target.serializer =
  Code_Target.parse_args (Scan.succeed ()) #> K serialize;

val literals = Literals {literal_string = literal, literal_numeral = number,
  literal_list = Pretty.enum ";" "[" "]", infix_cons = (6, "::")};

fun arrow print _ [a, b] =
  Pretty.enclose "Rc<dyn Fn(" ">" [print NOBR a, Pretty.str ") -> ", print NOBR b]
  | arrow _ _ _ = error "Invalid function type";

val keywords = ["extern crate", "if let"] @ space_explode " "
  ("async await dyn gen Self abstract alignof and any as assert become begin box break " ^
   "case chan class const constraint continue crate default defer do done downto else end " ^
   "enum exception extern external fallthrough false final fn for fun func function " ^
   "functor go goto if impl import in include inherit initializer interface lazy let loop " ^
   "macro map match method mod module move mut mutable new object of offsetof open or " ^
   "override package priv private proc pub pure range rec ref return select self sig " ^
   "sizeof static struct super switch then to trait true try type typeof unsafe unsized " ^
   "use val var virtual when where while with yield failwith Z");

val _ = Theory.setup
  (Code_Target.add_language
    (target, {serializer = serializer, literals = literals,
      check = {env_var = "ISABELLE_CARGO", make_destination = I,
        run_command = Code_Target.run_command_bash (fn _ =>
          \<^verbatim>\<open>env -u RUSTC_BOOTSTRAP "$ISABELLE_CARGO" build\<close>)},
      evaluation_args = []})
  #> Code_Target.set_printings (Type_Constructor ("fun", [(target, SOME (2, arrow))]))
  #> fold (Code_Target.add_reserved target) keywords);

end;

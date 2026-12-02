(*  Title:      Tools/Code/code_rust.ML
    Serializer for Isabelle code generation to Rust.
*)

signature CODE_RUST =
sig
  val target: string
  (* Resolve an absolute mapped type from a custom syntax printer in this module. *)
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

structure Code_Rust : CODE_RUST =
struct

open Basic_Code_Symbol;     
open Basic_Code_Thingol;
open Code_Printer;

infixr 5 @@;
infixr 5 @|;


(** generic **)

val target = "Rust";

(* Isabelle's syntax callbacks receive no module namespace. Bind the resolver
   while rendering that module; diagnostics outside it use the absolute path. *)
val runtime_names = Thread_Data.var (): (string -> string) Thread_Data.var;
fun runtime_path path =
  (case Thread_Data.get runtime_names of SOME resolve => resolve path | NONE => path);
val runtime_type = runtime_path;
val heap_box = "::std::boxed::Box";

fun map_runtime_type {tyco, arity, path, calls} =
  let
    val _ = if String.isPrefix "crate::" path orelse String.isPrefix "::" path then ()
      else error ("Expected an absolute Rust type path: " ^ quote path);
    fun type_syntax print _ args = Pretty.block
      (str (runtime_type path) ::
        (if null args then [] else [str "<", Pretty.block (Pretty.commas (map (print NOBR) args)), str ">"]));
    fun call_syntax (constant, method, n) =
      let
        fun print_call _ print _ vars _ args = Pretty.block
          ([str (runtime_type path ^ "::" ^ method ^ "(")] @
            Pretty.commas (map (print vars NOBR o fst) args) @ [str ")"]);
      in Code_Target.set_printings (Code_Symbol.Constant
        (constant, [(target, SOME (complex_const_syntax (n, print_call)))])) end;
  in Code_Target.set_printings (Code_Symbol.Type_Constructor
      (tyco, [(target, SOME (arity, type_syntax))])) #> fold call_syntax calls end;

(** Intermediate binding representation: a single function definition. **)
datatype binding =
    Function of string * (typscheme * ((iterm list * iterm) * (thm option * bool)) list);

(** Intermediate statement IR: groups bindings into Rust-level declarations,
    produced from Code_Thingol stmts by modify_stmts before printing.
    Inst models a type-class instance as a Rust `impl Trait for Type { .. }`.
    Classinst nodes describe dictionary dependencies; executable methods arrive
    as specialized `<class>_<Type>_inst.<method>` projection functions, from which
    this backend reconstructs the Rust implementation. Inst carries (class,
    tyco), the instance type variables vs (for the impl generics/bounds), and
    one entry per trait method (classparam name + the implementing constant's
    symbol, whose body is inlined at print time). **)
datatype stmt =
    Exc of string * (typscheme * int)
  | Val of binding
  | Funs of (Code_Namespace.export * binding) list * Code_Symbol.T list
  | Datas of (string * (vname list * ((string * vname list) * itype list) list)) list
  | Class of string * (vname * ((class * class) list * (string * itype) list))
  | Inst of (class * string) * ((vname * sort) list * (string * Code_Symbol.T) list)
  (* A bundle of reconstructed impls emitted in a SINGLE statement slot.
     Code_Namespace.hierarchical_program requires modify_stmts to return no more
     entries than it received (code_namespace.ML:423 pads with a `replicate` that
     raises Subscript on a negative count). A datatype's missing superclass-closure
     impls are "extra" statements with no input sym of their own, so a small
     datatype group (e.g. single-constructor `RBT.rbt` needing two closures) would
     overflow. Packing every closure impl of a group into one InstGroup keeps the
     datatype group's output at two statements (Datas + InstGroup). *)
  | InstGroup of ((class * string) * ((vname * sort) list * (string * Code_Symbol.T) list)) list
  | With_Inst of stmt * stmt;

(** Join Pretty.T items with ", " using fixed spaces (no line breaks).
    Reprocesses Pretty.commas output to replace soft breaks with hard spaces. **)
fun commas_append prts = 
  let 
    fun combine (x1::x2::_::l) =
          Pretty.markup_open Markup.empty [x1, x2, str " "] :: combine l
      | combine [x] = [x]
      | combine [] = []
  in
    combine (Pretty.commas prts)
  end

(** Rust layout helpers.  They keep syntactic printers responsible for tokens
    and centralise only indentation / line breaking for braced Rust forms. **)
fun comma_lines [] = []
  | comma_lines [p] = [p]
  | comma_lines (p :: ps) =
      Pretty.markup_open Markup.empty [p, str ","] :: comma_lines ps;

(* Only structural Rust indentation establishes the baseline of forced lines.
   Generic syntax printers also introduce Pretty blocks for precedence and soft
   wrapping; those must not shift an embedded match/if by their token width. *)
val rust_indent_context = ML_Pretty.ContextProperty ("rust_indent", "");
fun rust_indent prts = Pretty.markup_open Markup.empty
  [str "    ", Pretty.from_ML
    (ML_Pretty.PrettyBlock (0, false, [rust_indent_context],
      map Pretty.to_ML (Pretty.fbreaks prts)))];

fun rust_layout pretty =
  let
    fun structural (ML_Pretty.ContextProperty ("rust_indent", _)) = true
      | structural _ = false;
    fun layout (ML_Pretty.PrettyBlock (ind, consistent, context, body)) =
          let
            val children = map layout body;
            val multiline = exists fst children;
            val transparent = multiline andalso not (exists structural context);
            val context' = if transparent andalso not (ML_Pretty.open_block_detect context)
              then context @ ML_Pretty.open_block_context true else context;
          in (multiline, ML_Pretty.PrettyBlock
            (if transparent then 0 else ind, consistent, context', map snd children)) end
      | layout ML_Pretty.PrettyLineBreak = (true, ML_Pretty.PrettyLineBreak)
      | layout p = (false, p);
  in Pretty.from_ML (#2 (layout (Pretty.to_ML pretty))) end;

(* Concatenate layout fragments without making the current output column a new
   indentation baseline.  This matters for multiline expressions nested after
   tokens such as a dereference prefix, `((`, or `Constructor (`: their hard breaks
   should remain relative to the surrounding Rust block, not drift right by
   the width of every syntactic wrapper. *)
fun rust_open prts = Pretty.markup_open Markup.empty prts;

fun rust_open_chunks prts = rust_open (Pretty.fbreaks prts);

fun rust_parens prts =
  rust_open (str "(" :: commas_append prts @ [str ")"]);

fun rust_multiline_parens prts =
  rust_open_chunks [str "(", rust_indent (comma_lines prts), str ")"];

fun rust_block header body =
  rust_open_chunks [rust_open [header, str " {"], rust_indent body, str "}"];

fun rust_bare_block body =
  rust_open_chunks [str "{", rust_indent body, str "}"];

fun rust_closure params return_type body =
  rust_open_chunks [
    Pretty.block
      (str "Rc::new(move |" :: params @ [str "|"] @ (case return_type of
          NONE => []
        | SOME typ => [str " -> ", typ]) @ [str " {"]),
    rust_indent [body],
    str "})"
  ];

fun rust_match scrutinee arms =
  rust_block (Pretty.block [str "match ", scrutinee]) (comma_lines arms);

fun rust_arm pat body =
  rust_open [pat, str " => ", body];

fun rust_if cond then_body else_body =
  rust_open_chunks [
    rust_open [str "if ", cond, str " {"],
    rust_indent [then_body],
    str "} else {",
    rust_indent [else_body],
    str "}"
  ];

fun rust_where [] = []
  | rust_where bounds = [str "where", rust_indent (comma_lines bounds)];

fun rust_fn sig_head bounds body =
  if null bounds
  then rust_block sig_head body
  else Pretty.chunks ([sig_head] @ rust_where bounds @ [str "{", rust_indent body, str "}"]);

(** Return the distinct type-variable names in the existing Rust declaration
    order: last source occurrence first. Visit type arguments right-to-left so
    the first encounter of a shared subtree has the same priority as its last
    occurrence in a left-to-right expansion. Constructor names only choose
    physical-identity buckets; different applications in one bucket still
    contribute their own variables. Both visited sets belong to this query. **)
fun itype_variables ty =
  let
    val seen_types = Unsynchronized.ref Symtab.empty;
    val seen_vars = Unsynchronized.ref Symtab.empty;
    fun collect (ITyVar v) vars =
          if Symtab.defined (!seen_vars) v then vars
          else (seen_vars := Symtab.update (v, ()) (!seen_vars); v :: vars)
      | collect (ty as (tyco `%% tys)) vars =
          let val nodes = the_default [] (Symtab.lookup (!seen_types) tyco) in
            if member pointer_eq nodes ty then vars
            else
              (seen_types := Symtab.update (tyco, ty :: nodes) (!seen_types);
               fold_rev collect tys vars)
          end;
  in rev (collect ty []) end;

(** Fold f over every IConst payload in a Thingol term, including constants in
    applications, abstractions, case scrutinees, primitives, patterns and bodies.
    The final argument is the initial accumulator; the result is the final one. **)
fun fold_iterm_constants f (IConst const) acc = f const acc
  | fold_iterm_constants _ (IVar _) acc = acc
  | fold_iterm_constants f (t1 `$ t2) acc =
      acc |> fold_iterm_constants f t1 |> fold_iterm_constants f t2
  | fold_iterm_constants f (_ `|=> (body, _)) acc =
      fold_iterm_constants f body acc
  | fold_iterm_constants f (ICase {term, clauses, primitive, ...}) acc =
      acc
      |> fold_iterm_constants f term
      |> fold_iterm_constants f primitive
      |> fold (fn (pat, body) =>
           fold_iterm_constants f pat #> fold_iterm_constants f body) clauses;

(* A bounded-depth discriminator keeps unrelated physical nodes out of the
   same lookup list. It is only a bucket key: collisions are resolved exclusively
   with pointer_eq, never structural equality. Inspect at most two child levels,
   and never unfold the primitive or a whole clause list while forming a key. *)
fun iterm_query_bucket term =
  let
    fun key _ (IConst {sym, ...}) = Code_Symbol.marker sym
      | key _ (IVar v) = "v:" ^ the_default "" v
      | key 0 (_ `$ _) = "a"
      | key 0 (_ `|=> _) = "l"
      | key 0 (ICase _) = "m"
      | key depth (left `$ right) =
          "a:" ^ key (depth - 1) left ^ ":" ^ key (depth - 1) right
      | key depth ((v, _) `|=> (body, _)) =
          "l:" ^ the_default "" v ^ ":" ^ key (depth - 1) body
      | key depth (ICase {term, clauses, ...}) =
          "m:" ^ key (depth - 1) term ^ ":" ^
            (case clauses of [] => "" | (pat, _) :: _ => key (depth - 1) pat);
  in key 2 term end;

(** Collect constants for set-like analyses of immutable Thingol terms.
    ICase keeps both a recognized match and its primitive application; these
    representations can share whole continuation subgraphs. Visit each physical
    node once, in the original depth-first order, without dropping constants that
    occur only in the primitive. Identity, rather than structural equality,
    avoids recursively comparing the very graph being traversed.

    The seen buckets belong to this invocation: different accumulators, callbacks
    and fixed-point iterations must observe the graph afresh. This deliberately
    does not change the occurrence-sensitive fold above. Shallow bucket keys
    avoid scanning unrelated nodes on each visit; only physical identity inside
    the bucket can suppress a visit. Equal symbols with different type arguments
    or dictionaries remain separate payloads. A collision-heavy bucket may still
    require quadratic lookup, but sharing never expands into a larger tree. **)
fun fold_distinct_iterm_constants f term acc =
  let
    val seen = Unsynchronized.ref Symtab.empty;
    fun visit t acc =
      let
        val key = iterm_query_bucket t;
        val nodes = the_default [] (Symtab.lookup (!seen) key);
      in
        if member pointer_eq nodes t then acc
        else
          let
            val _ = seen := Symtab.update (key, t :: nodes) (!seen);
          in
            (case t of
              IConst const => f const acc
            | IVar _ => acc
            | t1 `$ t2 => acc |> visit t1 |> visit t2
            | _ `|=> (body, _) => visit body acc
            | ICase {term, clauses, primitive, ...} =>
                acc |> visit term |> visit primitive
                |> fold (fn (pat, body) => visit pat #> visit body) clauses)
          end
      end;
  in visit term acc end;

(** Collect the variable/class requirements carried by instance dictionaries.
    Product instances can reuse the same child evidence in both parameter slots.
    Relations and argument types do not contribute requirements here; retain the
    original left-to-right traversal of Dict_Var leaves without expanding shared
    Dict_Const evidence as a tree. Cache only physical plain-dictionary identity,
    bucketed by instance, so separate payloads for one instance are not merged.
    Each invocation owns its seen state and preserves the caller's accumulator. **)
fun add_distinct_dict_vars dictss bounds =
  let
    val seen = Unsynchronized.ref Code_Symbol.Table.empty;
    fun add (Code_Thingol.Dict (_, Code_Thingol.Dict_Var {var, class, ...})) acc =
          insert (op =) (var, class) acc
      | add (Code_Thingol.Dict (_, plain as Code_Thingol.Dict_Const (inst, dss))) acc =
          let
            val key = Code_Symbol.Class_Instance inst;
            val nodes = the_default [] (Code_Symbol.Table.lookup (!seen) key);
          in
            if member pointer_eq nodes plain then acc
            else
              let val _ = seen := Code_Symbol.Table.update (key, plain :: nodes) (!seen)
              in fold (fn (_, ds) => fold add ds) dss acc end
          end;
  in fold (fold add) dictss bounds end;

(** Name reservation follows the same case projection as add_constsyms:
    scrutinees, patterns and bodies, without the alternate primitive. Repeated
    physical compound nodes need not contribute their symbols twice. Atomic
    leaves do not recurse and need no identity cache. Preserve insertion order
    and the caller's initial accumulator so local Rust names stay stable. **)
fun add_distinct_constsyms term symbols =
  let
    val seen = Unsynchronized.ref Symtab.empty;
    fun visit (IConst {sym, ...}) acc = insert (op =) sym acc
      | visit (IVar _) acc = acc
      | visit t acc =
          let
            val key = iterm_query_bucket t;
            val nodes = the_default [] (Symtab.lookup (!seen) key);
          in
            if member pointer_eq nodes t then acc
            else
              let val _ = seen := Symtab.update (key, t :: nodes) (!seen) in
                (case t of
                  left `$ right => acc |> visit left |> visit right
                | _ `|=> (body, _) => visit body acc
                | ICase {term, clauses, ...} =>
                    acc |> visit term
                    |> fold (fn (pat, body) => visit pat #> visit body) clauses
                | _ => acc)
              end
          end;
  in visit term symbols end;

(** A shared term may occur under different pattern or lambda binders. Cache its
    intrinsic free-variable list, not the result of visiting it under one outer
    scope: each parent removes its own binders before combining child results.
    Lists have add_varnames' reverse first-occurrence order. Reversing a child's
    list before insertion preserves that order, including when an existing seed
    already contains a name. Each query owns its cache and ignores primitives. **)
fun add_distinct_varnames term names =
  let
    val memo = Unsynchronized.ref Symtab.empty;
    fun merge added existing = fold (insert (op =)) (rev added) existing;
    fun free (IConst _) = []
      | free (IVar NONE) = []
      | free (IVar (SOME v)) = [v]
      | free t =
          let val key = iterm_query_bucket t in
            (case AList.lookup pointer_eq (the_default [] (Symtab.lookup (!memo) key)) t of
              SOME names => names
            | NONE =>
                let
                  val names =
                    (case t of
                      left `$ right => merge (free right) (free left)
                    | (v, _) `|=> (body, _) =>
                        (case v of NONE => free body
                         | SOME name => remove (op =) name (free body))
                    | ICase {term, clauses, ...} =>
                        fold (fn (pat, body) =>
                          merge (subtract (op =) (free pat) (free body)))
                            clauses (free term)
                    | _ => []);
                  (* Recursive children may have populated this same bucket. *)
                  val _ = memo := Symtab.map_default (key, []) (cons (t, names)) (!memo);
                in names end)
          end;
  in merge (free term) names end;

(* A one-clause case on a lambda binder can supply its parameter pattern when
   the pattern rebinds that name or the body no longer uses it freely. Keep the
   upstream split_pat_abs conditions, including blank binders and scrutinee
   identity; only replace its occurrence-based exists_var scans. The resulting
   pattern still needs the Rust-specific irrefutability and Box-field checks. *)
fun split_distinct_pat_abs ((NONE, ty) `|=> (body, _)) =
      SOME ((IVar NONE, ty), body)
  | split_distinct_pat_abs ((SOME v, ty) `|=> (body, _)) =
      let
        fun occurs term = member (op =) (add_distinct_varnames term []) v;
      in
        SOME (case body of
          ICase {term = IVar (SOME w), clauses = [(pat, rest)], ...} =>
            if v = w andalso (occurs pat orelse not (occurs rest))
            then ((pat, ty), rest)
            else ((IVar (SOME v), ty), body)
        | _ => ((IVar (SOME v), ty), body))
      end
  | split_distinct_pat_abs _ = NONE;

(* Use the upstream reservation policy with the bounded shared-graph query.
   Declaration order and filtering of mapped/qualified constants stay unchanged. *)
fun intro_base_names_for no_syntax deresolve ts =
  let
    fun base_name sym =
      if (case sym of Constant const => no_syntax const | _ => true)
      then
        let val name = deresolve sym in
          if Long_Name.is_qualified name then NONE else SOME name
        end
      else NONE;
  in
    [] |> fold add_distinct_constsyms ts |> map_filter base_name |> intro_vars
  end;

(** Return the final or penultimate component of a dot-qualified name. **)
fun after_last_dot s =
  (case List.rev (String.fields (fn c => c = #".") s) of [] => s | x :: _ => x);

fun before_last_dot s =
  (case List.rev (String.fields (fn c => c = #".") s) of _ :: x :: _ => x | _ => s);

(** Convert CamelCase identifier to snake_case (for Rust function/variable names). **)
fun to_snake_case s =
  let
    val cs = String.explode s
    fun is_upper c = Char.isUpper c;
    fun is_lower c = Char.isLower c;
    fun aux [] = []
      | aux [c] = [Char.toLower c]
      | aux (c1 :: c2 :: cs) =
           if is_upper c1 andalso is_lower c2 then
             #"_" :: Char.toLower c1 :: aux (c2 :: cs)
           else if is_upper c1 andalso is_upper c2 then
             Char.toLower c1 :: aux (c2 :: cs)
           else
             Char.toLower c1 :: aux (c2 :: cs)
    fun auxx [] = []
      | auxx [c] = [Char.toLower c]
      | auxx (c :: cs) = Char.toLower c :: aux cs
  in String.implode (auxx cs) end;

(** Convert snake_case identifier to UpperCamelCase (for Rust type/enum names). **)
fun to_upper_camel_case s =
  let
    val cs = String.explode s
    fun aux [] = []
      | aux [c] = [c]
      | aux (c1 :: c2 :: cs) =
        if (c1 = #"_") then Char.toUpper c2 :: aux cs
        else c1 :: aux (c2 :: cs)
    fun auxx [] = []
      | auxx [c] = [Char.toUpper c]
      | auxx (c :: cs) = Char.toUpper c :: aux cs
  in String.implode (auxx cs) end;

(** Rust serializer **)

(** Escape a string into a valid Rust string literal. **)
val print_rust_string =
  let
    fun unicode i = "\\u{" ^ Int.toString i ^ "}"
    fun char "\"" = "\\\""
      | char "\\" = "\\\\"
      | char c =
         let val i = ord c
         in if i < 32 orelse i > 126
          then unicode i
          else if i >= 128
          then error "non-ASCII byte in Rust string literal"
          else c
        end;
  in quote o translate_string char end;

(** Extract parameter and return types from a function itype as a flat list.
    e.g. fun(A, fun(B, C)) -> [A, B, C] **)
fun extract_typ print_typ ("fun"`%%[ty1, ty2]) = 
  print_typ (INFX (1, X)) ty1
  :: (case ty2 
    of fs as ("fun"`%%[_, _]) => extract_typ print_typ fs
    | _ => [print_typ (INFX (1, X)) ty2])
  | extract_typ print_typ ty = [print_typ (INFX (1, X)) ty]

(** Render a HOL function type as the cloneable trait object
    `Rc<dyn Fn(params) -> ret>`. Used both for the `fun` type-constructor syntax
    and for a function definition whose Rust signature returns a function, so the
    two stay identical. `Rc` (not `Box`) because every datatype derives Clone and
    the backend emits `+ Clone` bounds; `Rc<dyn Fn>` is Clone but `Box<dyn Fn>` is
    not (E0277). The default object lifetime is `'static`, which holds for the
    `move` closures we emit (they capture owned clones). **)
fun rc_dyn_fn params ret =
  Pretty.block (
    str "Rc<dyn Fn"
    :: enum "," "(" ")" params
    :: str " -> "
    :: ret
    :: [str ">"]
  )

(** Main statement printer: given syntaxes and lookup functions, returns print_stmt.
    Contains all local printers for types, terms, patterns, cases, defs, and stmts.
    Parameters:
      tyco_syntax/const_syntax: user-registered custom syntax overrides
      reserved: reserved name context
      is_constr: test if a symbol is a constructor
      deresolve: resolve qualified symbol to its printed Rust name
      box_table: precomputed map from a data constructor to a bool list (one per
        field) saying which fields need Box<> indirection (used both for the enum
        declaration and for construction/pattern term printing)
      lookup_constant_typeco: look up which type constructor a constant belongs to
      lookup_constructor_fields: look up a constructor's polymorphic result
        parameters and field types, used to propagate an expected type into fields
      is_single_constr: true if a data constructor is the only constructor of its datatype
      lookup_constant_fun: look up the exact definition of
      lookup_method_class: SOME class if the symbol is a class parameter (trait
        method), NONE otherwise
      inst_method_info: SOME (tyco, classparam) if the symbol is a reconstructed
        instance method living in an `impl` block, NONE otherwise
      constr_method_of: SOME constructor-sym if (classparam, tyco) is a class
        method realised by a nullary data constructor (e.g. `0::int`), so the
        Inst printer fills its body with the constructor instead of a panic stub **)
fun print_rust_stmt class_syntax tyco_syntax const_syntax reserved is_constr deresolve
  box_table phantom_table
  lookup_constant_typeco lookup_constructor_fields lookup_datatype is_single_constr lookup_constant_fun
  lookup_constant_decl
  lookup_method_class inst_method_info lookup_class_methods constr_method_of
  function_predicates instance_predicates =
  let
    val deresolve_const = deresolve o Constant;
    val deresolve_typco = deresolve o Type_Constructor;
    val deresolve_class = deresolve o Type_Class;
    fun class_name class =
      (case class_syntax class of NONE => deresolve_class class | SOME name => name);
    (** The bare base name of a symbol (last path segment of its possibly
        crate-qualified deresolved name). Used in Rust "suffix" positions that
        must stay unqualified -- enum variants after `Enum::` and trait methods
        after `Type::` -- where the qualified path is carried by the prefix. **)
    fun deresolve_base sym = List.last (String.fields (fn c => c = #":") (deresolve sym));
    fun box p = Pretty.block [str (runtime_type heap_box ^ "<"), p, str ">"]
    fun clone p = Pretty.block [p, str ".clone()"]
    fun box_new p = Pretty.block [str (runtime_type heap_box ^ "::new("), p, str ")"]
    fun to_upper s = (String.implode (map Char.toUpper (String.explode s)))
    (** Print a type constructor application `Tyco<args>`. Box<> wrapping of a
        recursive datatype field is applied by print_datatype_decl from the
        precomputed box_table, so type printing itself is box-agnostic. **)
    fun print_tyco_expr_gen (sym, tys) =
      let
        val tyconame = deresolve sym
      in
        (case tys
        of [] => str tyconame
        | _ =>
          Pretty.block(
            str tyconame
            :: str "<"
            :: enum "," "" "" (map (print_typ_gen BR) tys)
            :: [str ">"]
          ))
      end
    (** Print an itype to Rust type syntax.
        Dispatches to custom tyco_syntax or default print_tyco_expr_gen. **)
    and print_typ_gen fxy (tyco `%% tys) = (case tyco_syntax tyco
         of NONE => print_tyco_expr_gen (Type_Constructor tyco, tys)
          | SOME (_, print) => print print_typ_gen fxy tys)
      | print_typ_gen _ (ITyVar v) =
        (* "Self" is a sentinel injected by print_trait_typ for a class's own type
           variable; keep it verbatim (Rust keyword), uppercase everything else. *)
        if v = "Self" then str "Self" else str (to_upper v);
    (* A type constructor must honour user code_printing (tyco_syntax) here too,
       not only in print_typ_gen: an instance header `impl Class for Tyco` prints
       its `Tyco` through this function, and a code_printing-mapped type (e.g.
       int/nat -> BigInt) has no program node, so a bare deresolve would raise
       "Unknown statement name". Route Type_Constructor through print_typ_gen
       (which dispatches on tyco_syntax); other symbols (classes) deresolve. *)
    fun print_tyco_expr (Type_Constructor t, tys) = print_typ_gen NOBR (t `%% tys)
      | print_tyco_expr (Type_Class class, _) = str (class_name class)
      | print_tyco_expr (sym, tys) = print_tyco_expr_gen (sym, tys);
    (* The printed name of a type constructor for use as a path prefix
       (`Tyco::method`) or enum qualifier (`Tyco::Variant`). A code_printing-mapped
       type (e.g. int/nat -> BigInt) has no program node, so deresolve would raise
       "Unknown statement name"; fall back to its tyco_syntax rendering. *)
    fun tyco_name_str t =
      (case tyco_syntax t of
          SOME (_, pr) => Pretty.unformatted_string_of (pr print_typ_gen NOBR [])
        | NONE => deresolve (Type_Constructor t));
    fun print_typ fxy ty = print_typ_gen fxy ty;
    fun print_compound_bound (ty, cls) =
      rust_open [print_typ NOBR ty, str ": ", str (class_name cls)];
    val compound_bounds_marker = str "// @isabelle2rust:compound_where";
    fun mark_compound_bounds [] p = p
      | mark_compound_bounds _ p = Pretty.chunks [compound_bounds_marker, p];
    fun print_dicttyp (class, ty) = print_tyco_expr (Type_Class class, []); (*omit generic param Self*)
    (** Print one Rust generic bound from an Isabelle type variable and sort.
        The result is shared by function where-clauses and impl headers. Every
        parameter is Clone + 'static because emitted Rc<dyn Fn> values capture
        owned values and use Rust's default 'static object lifetime. **)
fun print_type_param_bound (vname, sort) =
      Pretty.block (
        str (to_upper vname ^ " : Clone")
        :: (if null sort then []
            else [enum " +" " + " ""
              (map (fn class => print_tyco_expr (Type_Class class, [])) sort)])
        @ [str " + 'static"]);
    (** Print a method signature "fn name(x0: T0, ..) -> Ret <tail>", with the
        class's own type variable `self_var` replaced by the sentinel "Self"
        everywhere it occurs — including NESTED positions such as the `'a` of
        `'a itself` in `len_of :: 'a itself => nat`, which must print as
        `Itself<Self>`, not `Itself<A>` (A is unbound in the trait). `tail` is the
        suffix after the return type: a trait declaration uses
        " where Self: Sized;"; an inlined/stub method body uses " { .. }". **)
    fun print_method_sig method_name ty self_var tail =
      let
        (* A method may repeat shared type arguments below an erased or
           phantom container. Substitute Self once per physical compound node
           in this signature, keeping unrelated type variables unchanged. *)
        val self_memo = Unsynchronized.ref Symtab.empty;
        fun subst_self (ITyVar u) = ITyVar (if u = self_var then "Self" else u)
          | subst_self (ty as (tyco `%% tys)) =
              (case AList.lookup pointer_eq
                  (the_default [] (Symtab.lookup (!self_memo) tyco)) ty of
                SOME result => result
              | NONE =>
                  let
                    val result = tyco `%% map subst_self tys;
                    val _ = self_memo :=
                      Symtab.map_default (tyco, []) (cons (ty, result)) (!self_memo);
                  in result end);
        val ts = extract_typ print_typ (subst_self ty)
        val param_num = (List.length ts) - 1
        val ret_typ = List.last ts
        val param_typs = List.take (ts, param_num)
        val dummy_params = List.tabulate (param_num, fn i => "x" ^ Int.toString i)
        val params = map (fn (s, p) => Pretty.block[str (s^": "), p])
          (ListPair.zip (dummy_params, param_typs))
      in
        Pretty.block(
          str "fn "
          :: str method_name
          :: enum "," " (" ")" params
          :: str " -> "
          :: ret_typ
          :: tail
        )
      end;
    (* `where Self: Sized`: in a trait, Self is implicitly `?Sized`. Rust adds
       this bound automatically for a method taking Self DIRECTLY by value, but
       not when Self is nested in another by-value type such as `Itself<Self>`
       (len_of), which then fails E0277. All our instances are sized, so make the
       bound explicit on every trait method declaration. *)
    fun print_trait_typ class ty self_var =
      print_method_sig (deresolve_const class) ty self_var [str " where Self: Sized;"];
    (** Print the generic parameter list with trait bounds for an `impl` header,
        e.g. <A : Clone + Semigroup, B : Clone + Semigroup>, from the instance's
        type variables and their sort (superclass) constraints. **)
    fun print_impl_generics vs =
      if List.null vs then str ""
      else enum "" "<" ">" (commas_append (map print_type_param_bound vs));

    fun fun_typs ("fun"`%%[ty1, ty2]) =
          let val (tys, ret) = fun_typs ty2 in (ty1 :: tys, ret) end
      | fun_typs ty = ([], ty);
    fun arrow_arity ("fun"`%%[_, ty2]) = 1 + arrow_arity ty2
      | arrow_arity _ = 0;
    fun mk_fun_ty ([], ret) = ret
      | mk_fun_ty (ty :: tys, ret) = "fun"`%%[ty, mk_fun_ty (tys, ret)];
    (** A HOL itype does not record how its adjacent arrows are grouped into Rust
        trait objects: both `Fn(A, B) -> C` and `Fn(A) -> Fn(B) -> C` erase to
        `A => B => C`.  Keep that representation choice alongside the semantic
        type while printing terms.  Ordinary concrete function types use one
        flat Rust_Fn group; nested groups arise only where a polymorphic result
        variable is itself instantiated by a function in an enclosing context. **)
    datatype rust_shape =
        Rust_Var of string
      | Rust_Tyco of string * rust_shape list
      | Rust_Fn of rust_shape list * rust_shape;
    type expected_type = {hol_type: itype, rust_shape: rust_shape};
    (* Equality of erased HOL types ignores Rust function grouping. Remember
       pairs of physical compound nodes, since two independently constructed
       shared types need not share their nodes with each other. Only completed
       equal pairs are retained, and each comparison starts a fresh table. *)
    fun equal_shape_types (left, right) =
      let
        val memo = Unsynchronized.ref Symtab.empty;
        fun same_pair ((a, b), (c, d)) =
          pointer_eq (a, c) andalso pointer_eq (b, d);
        fun equal (left, right) =
          pointer_eq (left, right) orelse
          (case (left, right) of
            (ITyVar a, ITyVar b) => a = b
          | (a `%% args, b `%% others) =>
              a = b andalso
              (member same_pair (the_default [] (Symtab.lookup (!memo) a))
                  (left, right) orelse
                (length args = length others
                  andalso ListPair.allEq equal (args, others)
                  andalso (memo := Symtab.map_default (a, [])
                    (cons (left, right)) (!memo); true)))
          | _ => false);
      in equal (left, right) end;
    (* Representation equality also retains each Rust_Fn argument group.
       Erased type equality cannot replace it: Fn(A, B) -> C and
       Fn(A) -> Fn(B) -> C have equal HOL types but require different adapters.
       Independently selected equation shapes may each contain shared subgraphs,
       so memoize completed equal node pairs for this comparison as well. *)
    fun equal_rust_shapes (left, right) =
      let
        val memo = Unsynchronized.ref Symtab.empty;
        fun same_pair ((a, b), (c, d)) =
          pointer_eq (a, c) andalso pointer_eq (b, d);
        fun equal (left, right) =
          pointer_eq (left, right) orelse
          (case (left, right) of
            (Rust_Var a, Rust_Var b) => a = b
          | _ =>
              let
                val key = (case left of Rust_Tyco (tyco, _) => tyco | _ => "fun");
              in
                member same_pair (the_default [] (Symtab.lookup (!memo) key))
                  (left, right) orelse
                ((case (left, right) of
                    (Rust_Tyco (a, args), Rust_Tyco (b, others)) =>
                      a = b andalso ListPair.allEq equal (args, others)
                  | (Rust_Fn (args, ret), Rust_Fn (others, result)) =>
                      ListPair.allEq equal (args, others) andalso equal (ret, result)
                  | _ => false)
                  andalso (memo := Symtab.map_default (key, [])
                    (cons (left, right)) (!memo); true))
              end);
      in equal (left, right) end;
    (* Erasing a selected representation retains shared child shapes while
       forgetting only Rust function-group boundaries. The memo belongs to this
       conversion; constructor names choose buckets and physical identity
       distinguishes different applications within each bucket. *)
    fun shape_type root =
      let
        val memo = Unsynchronized.ref Symtab.empty;
        fun erase (Rust_Var v) = ITyVar v
          | erase shape =
              let
                val key = (case shape of Rust_Tyco (tyco, _) => tyco | _ => "fun");
              in
                (case AList.lookup pointer_eq
                    (the_default [] (Symtab.lookup (!memo) key)) shape of
                  SOME result => result
                | NONE =>
                    let
                      val result =
                        (case shape of
                          Rust_Tyco (tyco, shapes) => tyco `%% map erase shapes
                        | Rust_Fn (args, ret) => mk_fun_ty (map erase args, erase ret)
                        | Rust_Var v => ITyVar v);
                      val _ = memo :=
                        Symtab.map_default (key, []) (cons (shape, result)) (!memo);
                    in result end)
              end;
      in erase root end;
    (* Default representation has no dictionary-selected grouping. Preserve
       shared compound types while retaining one flat Rust_Fn group for adjacent
       codomain arrows. Each query maps physical nodes independently; constructor
       names only choose buckets, so different function/container applications
       with the same name cannot reuse one another's shapes. *)
    fun default_rust_shape ty =
      let
        val memo = Unsynchronized.ref Symtab.empty;
        fun shape (ITyVar v) = Rust_Var v
          | shape (ty as (tyco `%% tys)) =
              (case AList.lookup pointer_eq
                  (the_default [] (Symtab.lookup (!memo) tyco)) ty of
                SOME result => result
              | NONE =>
                  let
                    val result =
                      (case ty of
                        "fun" `%% [_, _] =>
                          let val (args, ret) = fun_typs ty
                          in Rust_Fn (map shape args, shape ret) end
                      | _ => Rust_Tyco (tyco, map shape tys));
                    (* Child conversions may have populated this same bucket. *)
                    val _ = memo :=
                      Symtab.map_default (tyco, []) (cons (ty, result)) (!memo);
                  in result end);
      in shape ty end;
    (** Print every level of a selected representation shape.  Falling back to
        `print_typ (shape_type shape)` for a non-function outer constructor would
        erase non-default function groupings in its arguments, for example turning
        `Set<Rc<dyn Fn(A) -> Fn(B)>>` back into `Set<Rc<dyn Fn(A, B)>>`.

        Registered type syntax still owns the outer spelling.  Feed it distinct
        placeholder type variables and resolve each placeholder with the matching
        child shape, so positional syntaxes such as native Rust tuples retain both
        their existing layout and each argument's independent representation. **)
    fun print_rust_shape (Rust_Fn (args, ret)) =
          rc_dyn_fn (map print_rust_shape args) (print_rust_shape ret)
      | print_rust_shape (Rust_Tyco (tyco, shapes)) =
          (case tyco_syntax tyco of
            NONE =>
              (case shapes of
                [] => str (deresolve_typco tyco)
              | _ => Pretty.block
                  (str (deresolve_typco tyco) :: str "<"
                    :: enum "," "" "" (map print_rust_shape shapes)
                    :: [str ">"]))
          | SOME (_, print) =>
              let
                val placeholders = map_index (fn (i, _) =>
                  "__rust_shape_" ^ Int.toString i) shapes;
                val placeholder_shapes = ListPair.zip (placeholders, shapes);
                fun print_placeholder fxy (ITyVar v) =
                      (case AList.lookup (op =) placeholder_shapes v of
                        SOME shape => print_rust_shape shape
                      | NONE => print_typ_gen fxy (ITyVar v))
                  | print_placeholder fxy ty = print_typ_gen fxy ty;
              in
                print print_placeholder NOBR (map ITyVar placeholders)
              end)
      | print_rust_shape (Rust_Var v) = print_typ NOBR (ITyVar v);
    fun rust_shape_groups (Rust_Fn (args, ret)) =
          length args :: rust_shape_groups ret
      | rust_shape_groups _ = [];
    (** Variable bindings retain both their semantic HOL type and their selected
        Rust representation.  A lambda parameter introduced at a dictionary
        boundary may be a nested unary function even though its itype is the same
        arrow chain as an ordinary flat parameter; later uses and applications of
        that variable must not discard this distinction. **)
    type rust_var_ctxt =
      Code_Printer.var_ctxt * (itype * rust_shape) Symtab.table;
    fun rv_names (vars: rust_var_ctxt) = #1 vars;
    fun rv_types (vars: rust_var_ctxt) = #2 vars;
    fun rv_intro_base_names_for no_syntax deresolve ts (vars: rust_var_ctxt) =
      (intro_base_names_for no_syntax deresolve ts (rv_names vars), rv_types vars);
    fun rv_lookup_var vars v = lookup_var (rv_names vars) v;
    fun typed_identity vars shape value =
      let
        val path = "::std::convert::identity";
        (* Function calls share the value namespace with parameters and pattern
           binders. A shadowed occurrence must not request a module import. *)
        val name = if Name.is_declared (snd (rv_names vars)) "identity"
          then path else runtime_path path;
      in rust_open [str (name ^ "::<"), print_rust_shape shape, str ">", rust_parens [value]] end;
    fun rv_lookup_type vars v = Option.map fst (Symtab.lookup (rv_types vars) v);
    fun rv_lookup_shape vars v = Option.map snd (Symtab.lookup (rv_types vars) v);
    fun term_type vars (IConst {dom, range, ...}) = SOME (mk_fun_ty (dom, range))
      | term_type vars (IVar (SOME v)) = rv_lookup_type vars v
      | term_type _ (IVar NONE) = NONE
      | term_type vars (t1 `$ _) =
          (case term_type vars t1 of
            SOME ("fun"`%%[_, ty2]) => SOME ty2
          | _ => NONE)
      | term_type vars ((_, ty) `|=> (_, rty)) = SOME ("fun"`%%[ty, rty])
      | term_type vars (ICase {clauses, primitive, ...}) =
          (* The primitive records the whole case application's result, including
             arrows. A branch body may refer to pattern variables that are not
             in the surrounding context. Synthesized cases without a primitive
             retain the branch-body fallback. *)
          (case term_type vars primitive of
            SOME ty => SOME ty
          | NONE => (case clauses of
              (_, body) :: _ => term_type vars body
            | [] => NONE));
    fun term_requires_multiline_layout (_ `|=> _) = true
      | term_requires_multiline_layout (ICase _) = true
      | term_requires_multiline_layout _ = false;
    fun rust_term_parens terms prts =
      if exists term_requires_multiline_layout terms
      then rust_multiline_parens prts
      else rust_parens prts;
    (* Precedence alone does not describe Rust's statement boundary: a leading
       if/match/block operand may be parsed as a complete statement. Keep its
       position alongside Code_Printer's fixity. Complex syntax printers expose
       only fixity, so their holes conservatively require block grouping. *)
    datatype rust_expr_position =
      Rust_Tail | Rust_Delimited | Rust_Condition | Rust_Callee | Rust_Syntax;
    val rust_tail = (Rust_Tail, NOBR);
    val rust_delimited = (Rust_Delimited, NOBR);
    val rust_condition = (Rust_Condition, NOBR);
    val rust_callee = (Rust_Callee, NOBR);
    fun rust_syntax fxy = (Rust_Syntax, fxy);
    fun rust_block_expr (position, _) p =
      (case position of
        Rust_Tail => p
      | Rust_Delimited => p
      | Rust_Condition => p
      | Rust_Callee => rust_parens [p]
      | Rust_Syntax => rust_parens [p]);
    (* Declaration matching keeps the first binding for each variable. A shared
       declaration/occurrence pair contributes no new bindings on later visits,
       so visit each physical compound pair once per query. Keep both identities:
       the same declaration node can occur with distinct instantiated nodes. *)
    fun add_default_shape_subst decl inst subst =
      let
        val seen = Unsynchronized.ref Symtab.empty;
        fun same_pair ((a, b), (c, d)) =
          pointer_eq (a, c) andalso pointer_eq (b, d);
        fun add (ITyVar v) inst subst =
              if AList.defined (op =) subst v then subst
              else (v, default_rust_shape inst) :: subst
          | add (decl as (decl_tyco `%% decl_tys))
              (inst as (inst_tyco `%% inst_tys)) subst =
              if decl_tyco = inst_tyco andalso length decl_tys = length inst_tys
              then
                if member same_pair
                    (the_default [] (Symtab.lookup (!seen) decl_tyco)) (decl, inst)
                then subst
                else
                  let
                    val result = fold (fn (decl, inst) => add decl inst)
                      (ListPair.zip (decl_tys, inst_tys)) subst;
                    val _ = seen := Symtab.map_default (decl_tyco, [])
                      (cons (decl, inst)) (!seen);
                  in result end
              else subst
          | add _ _ subst = subst;
      in add decl inst subst end;
    (** Match an enclosing representation against a declaration result.  A type
        variable receives the complete contextual shape, rather than merely its
        erased itype; this is what lets successive applications of a polymorphic
        one-step operator accumulate `[A][B][C]` instead of stopping at
        `[A][B,C]`. **)
    (* A binding summary retains the final value for each variable in reverse
       first-encounter order, as AList.update does on an empty substitution.
       Replaying it with fold_rev preserves both the positions of existing
       entries and the last binding's priority. Reapply cached summaries at
       every occurrence: an intervening subtree may bind the same variable to
       another representation. The cache is local to this matching query. *)
    fun bind_expected_shape decl shape subst =
      let
        val memo = Unsynchronized.ref Symtab.empty;
        fun same_pair ((a, b), (c, d)) =
          pointer_eq (a, c) andalso pointer_eq (b, d);
        fun apply bindings subst = fold_rev (AList.update (op =)) bindings subst;
        fun bindings (ITyVar v) shape = [(v, shape)]
          | bindings (decl as (tyco `%% _)) shape =
              (case AList.lookup same_pair
                  (the_default [] (Symtab.lookup (!memo) tyco)) (decl, shape) of
                SOME result => result
              | NONE =>
                  let
                    val result = compound decl shape;
                    val _ = memo := Symtab.map_default (tyco, [])
                      (cons ((decl, shape), result)) (!memo);
                  in result end)
        and compound ("fun" `%% [decl_arg, decl_result])
              (Rust_Fn (arg_shape :: arg_shapes, ret_shape)) =
              let val tail = if null arg_shapes then ret_shape
                else Rust_Fn (arg_shapes, ret_shape)
              in []
                |> apply (bindings decl_arg arg_shape)
                |> apply (bindings decl_result tail)
              end
          | compound (decl_tyco `%% decl_tys) (Rust_Tyco (shape_tyco, arg_shapes)) =
              if decl_tyco = shape_tyco andalso length decl_tys = length arg_shapes
              then fold (fn (decl, shape) => apply (bindings decl shape))
                (ListPair.zip (decl_tys, arg_shapes)) []
              else []
          | compound _ _ = [];
      in apply (bindings decl shape) subst end;
    (** Instantiate a declaration template with both its concrete HOL types and
        the contextual shapes already bound for result variables.  All adjacent
        arrows explicitly written in the template remain one Rust_Fn parameter
        group; a bound result-variable shape becomes the returned group tree. **)
    (* The substitution is fixed for this query. Memoize each physical
       declaration/instance pair so repeated container arguments share their
       instantiated layout. Fn templates still consume exactly their explicitly
       declared arrows, leaving the substituted result's groups intact. *)
    fun instantiate_rust_shape subst decl inst =
      let
        val memo = Unsynchronized.ref Symtab.empty;
        fun same_pair ((a, b), (c, d)) =
          pointer_eq (a, c) andalso pointer_eq (b, d);
        fun instantiate (ITyVar v) inst =
              (case AList.lookup (op =) subst v of
                SOME shape => shape
              | NONE => default_rust_shape inst)
          | instantiate (decl as (tyco `%% _)) inst =
              (case AList.lookup same_pair
                  (the_default [] (Symtab.lookup (!memo) tyco)) (decl, inst) of
                SOME result => result
              | NONE =>
                  let
                    val result = compound decl inst;
                    val _ = memo := Symtab.map_default (tyco, [])
                      (cons ((decl, inst), result)) (!memo);
                  in result end)
        and compound (decl as ("fun" `%% [_, _])) inst =
              let
                val (decl_args, decl_ret) = fun_typs decl;
                val (inst_args, inst_ret) = fun_typs inst;
                val explicit = length decl_args;
              in
                if explicit > 0 andalso length inst_args >= explicit
                then
                  let
                    val inst_explicit = take explicit inst_args;
                    val inst_tail = mk_fun_ty (drop explicit inst_args, inst_ret);
                  in
                    Rust_Fn (map2 instantiate decl_args inst_explicit,
                      instantiate decl_ret inst_tail)
                  end
                else default_rust_shape inst
              end
          | compound (decl_tyco `%% decl_tys) (inst_tyco `%% inst_tys) =
              if decl_tyco = inst_tyco andalso length decl_tys = length inst_tys
              then Rust_Tyco (inst_tyco, map2 instantiate decl_tys inst_tys)
              else default_rust_shape (inst_tyco `%% inst_tys)
          | compound _ inst = default_rust_shape inst;
      in instantiate decl inst end;
    fun expected_from subst decl inst =
      SOME {hol_type = inst, rust_shape = instantiate_rust_shape subst decl inst};
    (* Constructor paths and phantom witnesses name the same instantiated
       datatype parameters. Both retain the contextual representation when its
       erased HOL type agrees with this constructor's result. *)
    fun constructor_result_shapes expected (result as (_ `%% tys)) =
          (case expected of
            SOME {rust_shape = shape as Rust_Tyco (_, shapes), ...} =>
              if equal_shape_types (shape_type shape, result) then shapes
              else map default_rust_shape tys
          | _ => map default_rust_shape tys)
      | constructor_result_shapes _ _ = [];
    (* Match the contextual result suffix without erasing any earlier returned
       function groups. Both inferred arguments and explicit generic arguments
       must use this same refinement; a result-only variable has no term
       argument from which Rust could recover its selected representation. *)
    fun refine_expected_result expected decl_result inst_result subst =
      (case expected of
        SOME {rust_shape, ...} =>
          let
            fun refine shape =
              if equal_shape_types (shape_type shape, shape_type rust_shape)
              then rust_shape
              else (case shape of
                Rust_Fn (args, result) => Rust_Fn (args, refine result)
              | _ => shape);
            val result_shape =
              instantiate_rust_shape subst decl_result inst_result;
          in bind_expected_shape decl_result (refine result_shape) subst end
      | NONE => subst);
    (** Derive each argument's Rust representation.  Besides declaration and
        instantiation types, an ordinary function now consumes the expected
        representation of its result.  Matching that result back to declaration
        variables makes the representation flow through nested calls, datatype
        fields and native tuple syntax without naming a particular constant such
        as Code_Evaluation.valapp. **)
    fun argument_expecteds expected sym dom range =
      let
        fun pad xs =
          if length xs = length dom then xs else replicate (length dom) NONE;
        fun constructor_expecteds (parent, vs, fields) =
          if length fields = length dom
          then
            let
              val decl_result = parent `%% map ITyVar vs;
              val subst0 = add_default_shape_subst decl_result range [];
              val subst =
                (case expected of
                  SOME {rust_shape, ...} =>
                    bind_expected_shape decl_result rust_shape subst0
                | NONE => subst0);
            in map2 (expected_from subst) fields dom end
          else replicate (length dom) NONE;
        fun function_expecteds () =
          (case lookup_constant_decl sym of
            SOME decl_ty =>
              let
                val inst_ty = mk_fun_ty (dom, range);
                val subst0 = add_default_shape_subst decl_ty inst_ty [];
                val (decl_args, decl_ret) = fun_typs decl_ty;
                val n = Int.min (length decl_args, length dom);
                val inst_result = mk_fun_ty (drop n dom, range);
                val subst =
                  refine_expected_result expected decl_ret inst_result subst0;
              in
                map2 (expected_from subst)
                  (take n decl_args) (take n dom)
                @ replicate (Int.max (0, length dom - length decl_args)) NONE
              end
          | NONE => replicate (length dom) NONE);
        val result = pad (case lookup_constructor_fields sym of
          SOME constructor =>
            (* The datatype declaration already fixes its fields' Rust function
               groups. Instantiate that template even when no outer expression
               supplies a result expectation: substituting a function for a
               result variable must not flatten its arrows into the field's own
               parameter group. An explicit surrounding shape still refines the
               declaration-variable substitution in constructor_expecteds. *)
            constructor_expecteds constructor
        | NONE => function_expecteds ());
      in result end;
    fun rv_intro_typed_pat_shape pat ty shape (vars: rust_var_ctxt) =
      let
        val vs = build (add_distinct_varnames pat);
        val names' = intro_vars vs (rv_names vars);
        val tys' =
          let
            fun add_pat_ty t ty shape =
              (case t of
                IVar (SOME v) => Symtab.update (v, (ty, shape))
              | IVar NONE => I
              | _ =>
                  (case Code_Thingol.unfold_const_app t of
                    SOME ({sym, dom, range, ...}, ts) =>
                      if length dom = length ts
                      then
                        let
                          (* Pattern fields use exactly the constructor's value-
                             side substitution. In particular, a product or list
                             parameter may carry nested function groups chosen
                             by a surrounding class dictionary. *)
                          val expected_fields = argument_expecteds
                            (SOME {hol_type = ty, rust_shape = shape}) sym dom range;
                        in
                          fold (fn ((t, field_ty), expected) =>
                            add_pat_ty t field_ty
                              (case expected of SOME {rust_shape, ...} => rust_shape
                              | NONE => default_rust_shape field_ty))
                            (ListPair.zip (ListPair.zip (ts, dom), expected_fields))
                        end
                      else fold (fn v => Symtab.update
                        (v, (ty, default_rust_shape ty))) vs
                  | NONE => fold (fn v => Symtab.update
                      (v, (ty, default_rust_shape ty))) vs))
          in add_pat_ty pat ty shape (rv_types vars) end
      in (names', tys') end;
    fun rv_intro_typed_pat pat ty vars =
      rv_intro_typed_pat_shape pat ty (default_rust_shape ty) vars;
    fun rv_intro_typed_pats pats_tys vars =
      fold (fn (pat, ty) => rv_intro_typed_pat pat ty) pats_tys vars;
    (* Rows merged into one Rust match share occupied target names, while each
       row retains its own source-variable and type maps. Allocate every row's
       binders before printing patterns or bodies, then reserve all those names
       in every row so generated temporaries cannot capture a later row's binder. *)
    fun prepare_match_rows bind_patterns rows (vars: rust_var_ctxt) =
      let
        fun prepare row namectxt =
          let
            val row_vars = bind_patterns row
              ((fst (rv_names vars), namectxt), rv_types vars);
          in ((row, row_vars), snd (rv_names row_vars)) end;
        val (prepared, namectxt) = fold_map prepare rows (snd (rv_names vars));
      in
        map (fn (row, row_vars) =>
          (row, ((fst (rv_names row_vars), namectxt), rv_types row_vars))) prepared
      end;
    fun classparam_decl cp =
      (case lookup_method_class (Constant cp) of
        SOME class =>
          (case lookup_class_methods class of
            SOME (self_var, cps) =>
              Option.map (fn mty => (class, self_var, mty)) (AList.lookup (op =) cps cp)
          | NONE => NONE)
      | NONE => NONE);
    fun classparam_arrow_arity cp =
      Option.map (fn (_, _, mty) => arrow_arity mty) (classparam_decl cp);
    fun trait_method_arity sym =
      (case inst_method_info sym of
        SOME (_, cp) => classparam_arrow_arity cp
      | NONE =>
          (case sym of
            Constant cp => classparam_arrow_arity cp
          | _ => NONE));
    (** Reconstruct the Rust representation selected by a type-class dictionary.
        A dictionary for an instance at HOL `fun` contains the domain evidence
        and, recursively, the codomain evidence.  That recursive instance path is
        represented in Rust by nested unary trait objects
        `Rc<dyn Fn(A) -> Rc<dyn Fn(B) -> C>>`, even though the same erased itype
        would ordinarily print as the flat `Rc<dyn Fn(A, B) -> C>`.  Non-function
        instances retain their ordinary type-constructor shape. **)
    fun dictionary_rust_shape root =
      let
        (* Repeated instance arguments can share their evidence even when the
           selected type is erased by target syntax. Preserve that sharing in
           the resulting shape. Instance names only choose buckets; each query
           compares physical dictionary payloads and owns its memo. *)
        val memo = Unsynchronized.ref Code_Symbol.Table.empty;
        fun shape (Code_Thingol.Dict (_, plain)) = plain_shape plain
        and plain_shape (Code_Thingol.Dict_Var {var, ...}) = SOME (Rust_Var var)
          | plain_shape (plain as Code_Thingol.Dict_Const (inst as (tyco, _), dss)) =
              let val key = Code_Symbol.Class_Instance inst in
                (case AList.lookup pointer_eq
                    (the_default [] (Code_Symbol.Table.lookup (!memo) key)) plain of
                  SOME result => result
                | NONE =>
                    let
                      val args = map (fn (ty, ds) => argument_shape ty ds) dss;
                      val result = SOME (case (tyco, args) of
                        ("fun", [arg_shape, result_shape]) =>
                          Rust_Fn ([arg_shape], result_shape)
                      | _ => Rust_Tyco (tyco, args));
                      val _ = memo := Code_Symbol.Table.map_default (key, [])
                        (cons (plain, result)) (!memo);
                    in result end)
              end
        and argument_shape ty ds =
          (case get_first (fn dict =>
              (case shape dict of
                SOME result =>
                  if equal_shape_types (shape_type result, ty) then SOME result else NONE
              | NONE => NONE)) ds of
            SOME result => result
          | NONE => default_rust_shape ty);
      in shape root end;
    fun trait_classparam sym =
      (case inst_method_info sym of
        SOME (_, cp) => SOME cp
      | NONE => (case sym of Constant cp => SOME cp | _ => NONE));
    (* Receiver discovery returns the first matching class variable in source
       order. A preceding shared subtree may contain no such variable; remember
       only failed physical declaration/occurrence pairs so those prefixes are
       not traversed again. Both Self and the failed-pair set are query-local. *)
    fun match_class_self self_var decl inst =
      let
        val failed = Unsynchronized.ref Symtab.empty;
        fun same_pair ((a, b), (c, d)) =
          pointer_eq (a, c) andalso pointer_eq (b, d);
        fun match (ITyVar v) inst = if v = self_var then SOME inst else NONE
          | match (decl as (decl_tyco `%% decl_tys))
              (inst as (inst_tyco `%% inst_tys)) =
              if decl_tyco = inst_tyco andalso length decl_tys = length inst_tys
              then
                if member same_pair
                    (the_default [] (Symtab.lookup (!failed) decl_tyco)) (decl, inst)
                then NONE
                else
                  (case get_first (fn (decl, inst) => match decl inst)
                      (ListPair.zip (decl_tys, inst_tys)) of
                    SOME result => SOME result
                  | NONE =>
                      (failed := Symtab.map_default (decl_tyco, [])
                        (cons (decl, inst)) (!failed); NONE))
              else NONE
          | match _ _ = NONE;
      in match decl inst end;
    (** Recover the semantic Self type of a class-method occurrence.  Self may
        occur inside a method argument such as `Set<Self>` or `Itself<Self>`, so
        it is found by structural matching rather than by selecting the first
        term argument. **)
    fun trait_receiver_type
        (const as {sym, dom, range, ...}: Code_Thingol.const) =
      let
        val instantiated_ty = mk_fun_ty (dom, range);
        val inferred_self =
          (case trait_classparam sym of
            SOME cp =>
              (case classparam_decl cp of
                SOME (_, self_var, method_ty) =>
                  match_class_self self_var method_ty instantiated_ty
              | NONE => NONE)
          | NONE => NONE);
        val wanted = the_default (length dom) (trait_method_arity sym);
      in
        (case inferred_self of
          SOME self_ty => self_ty
        | NONE =>
            (* Retain the legacy fallback for an incomplete class declaration in
               a partial export. *)
            if is_some (inst_method_info sym) andalso wanted = 0
            then instantiated_ty
            else if null dom then range else hd dom)
      end;
    fun typearg_dictionary_shape
        ({typargs, dicts, ...}: Code_Thingol.const) ty =
      if length typargs <> length dicts then NONE
      else get_first (fn (inst_ty, ds) =>
        if not (equal_shape_types (inst_ty, ty)) then NONE
        else get_first (fn dict =>
          (case dictionary_rust_shape dict of
            SOME shape =>
              if equal_shape_types (shape_type shape, ty) then SOME shape else NONE
          | NONE => NONE)) ds)
        (ListPair.zip (typargs, dicts));
    (** Ordinary dictionary-eliminated wrappers such as `HOL.eq` remain plain
        polymorphic Rust functions, but a function-typed generic argument must
        still use the representation selected by its instance dictionary.  When
        an instantiated domain is exactly one of the wrapper's type arguments,
        prefer that dictionary shape over the erased itype-derived expectation;
        this lets Rust infer the wrapper parameter as recursively unary Self
        instead of the flat function trait object for which no impl exists. **)
    fun dictionary_argument_expecteds expected
        (const as {sym, dom, range, ...}: Code_Thingol.const) =
      let
        val base = argument_expecteds expected sym dom range;
        (* Dictionary evidence is fixed for this call. Enrich each physical
           argument-shape node once, preserving sharing and all existing Fn
           groups when no dictionary selects a replacement. *)
        val shape_memo = Unsynchronized.ref Symtab.empty;
        fun enrich_shape shape =
          let
            val key = (case shape of
              Rust_Tyco (tyco, _) => tyco | Rust_Fn _ => "fun" | Rust_Var v => v);
          in
            (case AList.lookup pointer_eq
                (the_default [] (Symtab.lookup (!shape_memo) key)) shape of
              SOME result => result
            | NONE =>
                let
                  val result =
                    (case typearg_dictionary_shape const (shape_type shape) of
                      SOME evidenced => evidenced
                    | NONE =>
                        (case shape of
                          Rust_Fn (args, result) =>
                            Rust_Fn (map enrich_shape args, enrich_shape result)
                        | Rust_Tyco (tyco, args) =>
                            Rust_Tyco (tyco, map enrich_shape args)
                        | Rust_Var _ => shape));
                  val _ = shape_memo :=
                    Symtab.map_default (key, []) (cons (shape, result)) (!shape_memo);
                in result end)
          end;
        fun enrich ty fallback =
          let
            val original =
              (case fallback of
                SOME {rust_shape, ...} => rust_shape
              | NONE => default_rust_shape ty);
            val enriched = enrich_shape original;
          in
            if is_none fallback andalso equal_rust_shapes (enriched, original) then NONE
            else SOME {hol_type = ty, rust_shape = enriched}
          end;
      in map2 enrich dom base end;
    (** Recover the Rust Self shape selected at a trait call.  Reconstructed
        instance methods expose dictionaries for the instance type parameters,
        rather than one dictionary for the complete Self type, so rebuild the
        outer instance constructor and enrich each parameter from its evidence.
        A direct class-parameter call instead carries evidence for Self itself. **)
    fun trait_receiver_shape (const as {sym, ...}: Code_Thingol.const) =
      let
        val self_ty = trait_receiver_type const;
        fun argument_shape ty =
          the_default (default_rust_shape ty)
            (typearg_dictionary_shape const ty);
        fun instance_shape tyco tys =
          let val shapes = map argument_shape tys in
            (case (tyco, shapes) of
              ("fun", [arg_shape, result_shape]) =>
                Rust_Fn ([arg_shape], result_shape)
            | _ => Rust_Tyco (tyco, shapes))
          end;
      in
        (case inst_method_info sym of
          SOME (tyco, _) =>
            (case self_ty of
              self_tyco `%% tys =>
                if self_tyco = tyco then instance_shape tyco tys
                else default_rust_shape self_ty
            | _ => default_rust_shape self_ty)
        | NONE =>
            the_default (default_rust_shape self_ty)
              (typearg_dictionary_shape const self_ty))
      end;
    (** Instantiate the class parameter's declared result with the dictionary-
        selected Self shape.  For a method such as `inf :: Self -> Self -> Self`
        on binary relations, this makes both the call result and any subsequent
        applications follow `[A][B]`, matching the recursively reconstructed
        pointwise function impl. **)
    fun trait_result_shape_for receiver_shape
        (const as {sym, dom, range, ...}: Code_Thingol.const) =
      (case trait_classparam sym of
        SOME cp =>
          (case classparam_decl cp of
            SOME (_, self_var, method_ty) =>
              let
                val instantiated_ty = mk_fun_ty (dom, range);
                val (_, declared_result) = fun_typs method_ty;
                val subst =
                  add_default_shape_subst method_ty instantiated_ty []
                  |> bind_expected_shape (ITyVar self_var)
                       receiver_shape;
              in SOME (instantiate_rust_shape subst declared_result range) end
          | NONE => NONE)
      | NONE => NONE);
    fun trait_result_shape const =
      trait_result_shape_for (trait_receiver_shape const) const;
    fun rust_shape_argument_expecteds (Rust_Fn (args, result)) =
          map (fn shape => SOME {hol_type = shape_type shape,
            rust_shape = shape}) args
          @ rust_shape_argument_expecteds result
      | rust_shape_argument_expecteds _ = [];
    (** Expected representations for a trait call are governed by the class
        parameter, not by every arrow of the implementing pointwise equation.
        The first prefix is the trait method's declared arguments with Self bound
        to the dictionary-selected shape; any remaining term arguments apply the
        method's function-valued result group by group. **)
    fun trait_argument_expecteds
        (const as {sym, dom, ...}: Code_Thingol.const) =
      (case (trait_classparam sym, trait_method_arity sym,
          trait_result_shape const) of
        (SOME cp, SOME wanted, SOME result_shape) =>
          (case classparam_decl cp of
            SOME (_, self_var, method_ty) =>
              let
                val (declared_args, _) = fun_typs method_ty;
                val method_dom = take (Int.min (wanted, length dom)) dom;
                val instantiated_method_ty =
                  mk_fun_ty (method_dom, shape_type result_shape);
                val subst =
                  add_default_shape_subst method_ty instantiated_method_ty []
                  |> bind_expected_shape (ITyVar self_var)
                       (trait_receiver_shape const);
                val n = Int.min (length declared_args, length method_dom);
                val method_expecteds =
                  map2 (expected_from subst)
                    (take n declared_args) (take n method_dom)
                  @ replicate (Int.max (0, wanted - n)) NONE;
                val result_expecteds =
                  rust_shape_argument_expecteds result_shape;
                val extra = Int.max (0, length dom - wanted);
              in method_expecteds
                @ take (Int.min (extra, length result_expecteds)) result_expecteds
                @ replicate (Int.max (0, extra - length result_expecteds)) NONE
              end
          | NONE => argument_expecteds NONE sym dom (#range const))
      | _ => argument_expecteds NONE sym dom (#range const));
    fun drop_shape_arguments 0 shape = shape
      | drop_shape_arguments n (Rust_Fn (args, result)) =
          if n < length args
          then Rust_Fn (drop n args, result)
          else drop_shape_arguments (n - length args) result
      | drop_shape_arguments _ shape = shape;
    fun drop_fun_type 0 ty = ty
      | drop_fun_type n ("fun" `%% [_, result]) =
          drop_fun_type (n - 1) result
      | drop_fun_type _ ty = ty;
    (** The executable equations, rather than the fully instantiated occurrence
        type, determine how many arguments an ordinary Rust function item accepts.
        Keep this calculation shared by call printing and result-shape recovery:
        any remaining arrows belong to the returned function value. **)
    fun ordinary_function_arity sym fallback =
      (case lookup_constant_fun sym of
        SOME (((vs, ty), raw_eqs), _) =>
          let val eqs = filter (snd o snd) raw_eqs in
            (case eqs of
              [] => arrow_arity ty
            | [(([], _), _)] =>
                if null (filter_out (null o snd) vs)
                    andalso (not o null o fst o Code_Thingol.unfold_fun) ty
                then 1
                else 0
            | _ => length (hd (map (fst o fst) eqs)))
          end
      | NONE => fallback);
    (* A fixed substitution replaces variables without recursively substituting
       inside their replacement shapes. Preserve sharing of the declaration's
       compound shapes within this call, including each original Fn group. *)
    fun substitute_rust_shape subst root =
      let
        val memo = Unsynchronized.ref Symtab.empty;
        fun substitute (Rust_Var v) =
              the_default (Rust_Var v) (AList.lookup (op =) subst v)
          | substitute shape =
              let
                val key = (case shape of Rust_Tyco (tyco, _) => tyco | _ => "fun");
              in
                (case AList.lookup pointer_eq
                    (the_default [] (Symtab.lookup (!memo) key)) shape of
                  SOME result => result
                | NONE =>
                    let
                      val result =
                        (case shape of
                          Rust_Tyco (tyco, shapes) =>
                            Rust_Tyco (tyco, map substitute shapes)
                        | Rust_Fn (args, result) =>
                            Rust_Fn (map substitute args, substitute result)
                        | Rust_Var v =>
                            the_default (Rust_Var v) (AList.lookup (op =) subst v));
                      val _ = memo :=
                        Symtab.map_default (key, []) (cons (shape, result)) (!memo);
                    in result end)
              end;
      in substitute root end;
    (** Instantiate a function declaration's type variables with the concrete
        call occurrence and then refine those substitutions from its dictionaries.
        In particular, a variable instantiated by a multi-arrow HOL function may
        be represented by the recursive unary shape selected by its class instance. **)
    fun dictionary_shape_subst
        (const: Code_Thingol.const) decl_ty inst_ty =
      add_default_shape_subst decl_ty inst_ty []
      |> map (fn (v, shape) =>
          (v, the_default shape
            (typearg_dictionary_shape const (shape_type shape))));
    (* Prefer retaining an established container layout through ordinary calls.
       These positions constrain higher-order generic arguments just like other
       container arguments; a conflicting dictionary or fixed field is handled
       by an explicit structural conversion at the consuming boundary.
       Preserve sharing while inspecting nested function positions. *)
    fun has_selected_container shape =
      let
        val memo = Unsynchronized.ref Symtab.empty;
        fun selected shape =
          let
            val key = (case shape of
              Rust_Tyco (tyco, _) => tyco | Rust_Fn _ => "fun" | Rust_Var v => v);
          in
            (case AList.lookup pointer_eq
                (the_default [] (Symtab.lookup (!memo) key)) shape of
              SOME result => result
            | NONE =>
                let
                  val result = (case shape of
                    Rust_Tyco _ =>
                      not (equal_rust_shapes
                        (shape, default_rust_shape (shape_type shape)))
                  | Rust_Fn (args, result) => exists selected (result :: args)
                  | Rust_Var _ => false);
                  val _ = memo := Symtab.map_default (key, [])
                    (cons (shape, result)) (!memo);
                in result end)
          end;
      in selected shape end;
    fun instantiate_callable_shape subst decl_ty inst_ty wanted given result_shape =
      let
        val result = substitute_rust_shape subst result_shape;
        val (decl_args, _) = fun_typs decl_ty;
        val (inst_args, _) = fun_typs inst_ty;
      in
        if given < wanted
        then Rust_Fn
          (map2 (instantiate_rust_shape subst)
             (drop given (take wanted decl_args))
             (drop given (take wanted inst_args)), result)
        else drop_shape_arguments (given - wanted) result
      end;
    (* Declared result layouts are independent of caller bindings. Cache only
       queries that did not encounter a recursive fallback: such results do
       not depend on the current seen path. A cycle generation invalidates
       caching for every enclosing query, retaining the existing fallback. *)
    val result_shape_cache = Unsynchronized.ref Symtab.empty;
    val result_shape_cycles = Unsynchronized.ref (0: IntInf.int);
    (* Container-producing arguments and function values fix the input
       representation of an ordinary polymorphic call. Follow local bindings,
       callable result signatures and syntactic lambda results; case inference
       remains with the existing case printer.
       The memo belongs to this binding context and inference query. Shared
       physical expressions are evaluated once, including negative results;
       bounded bucket keys and pointer equality never unfold a shared subtree.
       No container value is rebuilt. Explicit dictionaries retain precedence. *)
    fun refine_container_argument_shapes seen vars const args decl_ty inst_ty subst =
      let
        val memo = Unsynchronized.ref Symtab.empty;
        fun argument_shape t =
          let val key = iterm_query_bucket t in
            (case AList.lookup pointer_eq
                (the_default [] (Symtab.lookup (!memo) key)) t of
              SOME result => result
            | NONE =>
                let
                  val result =
                    (case t of
                      IVar (SOME v) => rv_lookup_shape vars v
                    | _ `|=> _ => selected_term_rust_shape_seen seen vars t
                    | _ =>
                        (case Code_Thingol.unfold_const_app t of
                          SOME (const, args) => produced_shape const args
                        | NONE => NONE));
                  val _ = memo := Symtab.map_default (key, [])
                    (cons (t, result)) (!memo);
                in result end)
          end
        and produced_shape
            (const as {sym, dom, range, ...}: Code_Thingol.const) args =
          (case trait_method_arity sym of
            SOME wanted =>
              if length args < wanted then NONE
              else Option.map (drop_shape_arguments (length args - wanted))
                (trait_result_shape const)
          | NONE =>
              (case lookup_constant_fun sym of
                SOME (((_, decl_ty), _), _) =>
                  let
                    val wanted = ordinary_function_arity sym (length dom);
                    val inst_ty = mk_fun_ty (dom, range);
                    val declared_shape =
                      the_default (default_rust_shape (drop_fun_type wanted decl_ty))
                        (function_result_rust_shape seen sym);
                    val subst = dictionary_shape_subst const decl_ty inst_ty
                      |> refine const args decl_ty inst_ty;
                  in SOME (instantiate_callable_shape subst decl_ty inst_ty
                    wanted (length args) declared_shape) end
              | NONE => NONE))
        and refine (const: Code_Thingol.const) args decl_ty inst_ty subst =
          let
            val (decl_args, _) = fun_typs decl_ty;
            val (inst_args, _) = fun_typs inst_ty;
            val n = Int.min (length args, length decl_args);
            fun refine_argument ((decl, inst), arg) subst =
              (case argument_shape arg of
                SOME shape =>
                  if equal_shape_types (shape_type shape, inst) andalso
                      has_selected_container shape
                  then bind_expected_shape decl shape subst
                  else subst
              | _ => subst);
            val inferred = fold refine_argument
              (ListPair.zip (ListPair.zip (take n decl_args, take n inst_args),
                take n args)) subst;
          in
            map (fn (v, shape) =>
              (v, the_default shape
                (typearg_dictionary_shape const (shape_type shape)))) inferred
          end;
      in refine const args decl_ty inst_ty subst end
    and ordinary_argument_expecteds expected vars
        (const as {sym, dom, range, ...}: Code_Thingol.const) args =
      let val base = dictionary_argument_expecteds expected const in
        (case lookup_constant_fun sym of
          SOME (((_, decl_ty), _), _) =>
            let
              val inst_ty = mk_fun_ty (dom, range);
              val (decl_args, _) = fun_typs decl_ty;
              val n = Int.min (length decl_args, length dom);
              val contextual = fold (fn (decl, some_expected) =>
                  case some_expected of
                    SOME {rust_shape, ...} => bind_expected_shape decl rust_shape
                  | NONE => I)
                (ListPair.zip (take n decl_args, take n base))
                (dictionary_shape_subst const decl_ty inst_ty);
              val subst = refine_container_argument_shapes [] vars const args
                decl_ty inst_ty contextual;
            in map2 (expected_from subst) (take n decl_args) (take n dom)
              @ drop n base end
        | NONE => base)
      end
    (** Source representation of a saturated trait call, used before an
        enclosing expected type is applied.  Extra HOL applications consume the
        returned function according to its dictionary-selected Rust groups. **)
    and trait_term_rust_shape t =
      (case Code_Thingol.unfold_const_app t of
        SOME (const as {sym, ...}, ts) =>
          (case trait_method_arity sym of
            SOME wanted =>
              if length ts < wanted then NONE
              else Option.map
                (drop_shape_arguments (length ts - wanted))
                (trait_result_shape const)
          | NONE => NONE)
      | NONE => NONE)
    (** Recover the representation produced by an ordinary polymorphic call.
        Rust traits attach dictionary evidence to the concrete type used for a
        declaration variable.  That evidence affects occurrences of the variable
        in the result as well as in arguments: `collect :: (A => bool) => Set<A>`
        called at a function-valued A therefore produces `Set<nested-Fn>`, not the
        same container with the backend's unrelated default flat Fn spelling.

        A callee whose own equations already selected a non-default result shape
        contributes that shape as the declaration template.  The `seen` guard
        makes mutually recursive definitions fall back to their ordinary declared
        representation instead of recursively inspecting bodies forever. **)
    and selected_term_rust_shape_seen seen vars t =
      let val (callee, args) = Code_Thingol.unfold_app t in
        (case callee of
          IVar (SOME v) => Option.map
            (drop_shape_arguments (length args)) (rv_lookup_shape vars v)
        | IConst const =>
            (case trait_term_rust_shape t of
              SOME shape => SOME shape
            | NONE => ordinary_term_rust_shape seen vars const args)
        | _ `|=> _ =>
            let
              val (raw_binds, body) = Code_Thingol.unfold_abs callee;
              val binds = map (apfst IVar) raw_binds;
              val vars' = rv_intro_typed_pats binds vars;
            in
              (case selected_term_rust_shape_seen seen vars' body of
                SOME result =>
                  let val shape = drop_shape_arguments (length args)
                    (Rust_Fn (map (default_rust_shape o snd) binds, result))
                  in if has_selected_container shape then SOME shape else NONE end
              | NONE => NONE)
            end
        | _ => trait_term_rust_shape t)
      end
    and ordinary_term_rust_shape seen vars
        (const as {sym, dom, range, ...}: Code_Thingol.const) args =
      (case lookup_constant_fun sym of
        SOME (((_, decl_ty), _), _) =>
          let
            val wanted = ordinary_function_arity sym (length dom);
            val inst_ty = mk_fun_ty (dom, range);
            val declared_shape =
              the_default (default_rust_shape (drop_fun_type wanted decl_ty))
                (function_result_rust_shape seen sym);
            val subst = dictionary_shape_subst const decl_ty inst_ty
              |> refine_container_argument_shapes seen vars const args decl_ty inst_ty;
            val shape = instantiate_callable_shape subst decl_ty inst_ty
              wanted (length args) declared_shape;
          in
            if not (equal_shape_types
                (shape_type shape, drop_fun_type (length args) inst_ty))
            then NONE
            else
              (* Keep ordinary function grouping contextual while retaining
                 container layouts fixed by the function declaration. *)
              (case shape of Rust_Tyco _ => SOME shape
              | _ => if has_selected_container shape then SOME shape else NONE)
          end
      | NONE => NONE)
    and function_result_rust_shape seen sym =
      if member (op =) seen sym then
        (result_shape_cycles := !result_shape_cycles + 1; NONE)
      else
        let val key = Code_Symbol.marker sym in
          (case Symtab.lookup (!result_shape_cache) key of
            SOME result => result
          | NONE =>
              let
                val generation = !result_shape_cycles;
                val result =
                  (case lookup_constant_fun sym of
                    SOME (((_, ty), raw_eqs), _) =>
                      let
                        val wanted = ordinary_function_arity sym (arrow_arity ty);
                        val result_ty = drop_fun_type wanted ty;
                        val eqs = filter (snd o snd) raw_eqs;
                        val arg_tys = fst (fun_typs ty);
                        fun equation_shape ((pats, body), _) =
                          let
                            val vars =
                              (reserved, Symtab.empty)
                              |> rv_intro_typed_pats
                                  (ListPair.zip (pats, take (length pats) arg_tys));
                          in
                            (case selected_term_rust_shape_seen (sym :: seen) vars body of
                              SOME shape =>
                                if equal_shape_types (shape_type shape, result_ty) then shape
                                else default_rust_shape result_ty
                            | NONE => default_rust_shape result_ty)
                          end;
                        val shapes = map equation_shape eqs;
                        (* Ordinary function grouping stays canonical unless a
                           container position fixes its layout. Preserve that
                           layout in returned closures, and convert only at a
                           consumer that requires a different representation. *)
                        fun signature_shape (shape as Rust_Tyco _) = shape
                          | signature_shape shape =
                              if has_selected_container shape then shape
                              else default_rust_shape result_ty;
                      in
                        (case shapes of
                          [] => SOME (default_rust_shape result_ty)
                        | shape :: rest =>
                            if forall (fn other => equal_rust_shapes (other, shape)) rest
                            then SOME (signature_shape shape)
                            else SOME (default_rust_shape result_ty))
                      end
                  | NONE => NONE);
                val _ = if generation = !result_shape_cycles
                  then result_shape_cache := Symtab.update (key, result) (!result_shape_cache)
                  else ();
              in result end)
        end;
    fun selected_term_rust_shape vars t =
      selected_term_rust_shape_seen [] vars t;
    (* A registered template obeys its code declaration's type variables, not
       the positions of equally instantiated domains and result arguments.
       Repeated result variables still denote one Rust type. Recover the shape
       that this single substitution can construct; a conflicting surrounding
       container shape is handled by the ordinary structural adapter. *)
    fun syntax_term_rust_shape expected t =
      (case Code_Thingol.unfold_const_app t of
        SOME ({sym = sym as Constant name, dom, range, ...}, args) =>
          if is_none (const_syntax name) then NONE
          else (case lookup_constant_decl sym of
            SOME decl_ty =>
              let
                val (decl_args, decl_ret) = fun_typs decl_ty;
                val n = Int.min (length decl_args, length dom);
                val inst_result = mk_fun_ty (drop n dom, range);
                val subst = add_default_shape_subst decl_ty (mk_fun_ty (dom, range)) []
                  |> refine_expected_result expected decl_ret inst_result;
                val result = instantiate_rust_shape subst decl_ret inst_result;
                val given = length args;
              in SOME (if given < n then Rust_Fn
                (map2 (instantiate_rust_shape subst)
                  (take (n - given) (drop given decl_args))
                  (take (n - given) (drop given dom)), result)
                else drop_shape_arguments (given - n) result) end
          | NONE => NONE)
      | _ => NONE);
    (* Probe the active mappings with distinct holes to preserve argument order.
       A registered printer that cannot handle a probe still uses its ordinary
       printing path when invoked with the real terms and types. *)
    fun native_syntax render expected =
      (case Exn.capture (fn () =>
          String.translate (fn c => if Char.isSpace c then "" else String.str c)
            (Pretty.unformatted_string_of (render ()))) () of
        Exn.Res text => text = expected
      | Exn.Exn exn => if Exn.is_interrupt exn then Exn.reraise exn else false);
    fun native_const name slots expected =
      (case const_syntax name of
        SOME (arity, Complex_printer print) =>
          arity = length slots andalso native_syntax (fn () =>
            print (fn _ => fn _ => fn IVar (SOME v) => str v
              | _ => error "Unexpected term in Rust syntax probe")
              NONE reserved NOBR (map (fn v => (IVar (SOME v), ITyVar v)) slots))
            expected
      | _ => false);
    val use_native_tuple =
      not (is_constr (Constant "Product_Type.Pair")) andalso
        (case tyco_syntax "Product_Type.prod" of
          SOME (2, print) =>
            native_syntax (fn () =>
              print (fn _ => fn ITyVar v => str v
                | _ => error "Unexpected type in Rust syntax probe")
                NOBR [ITyVar "First", ITyVar "Second"]) "(First,Second)"
        | _ => false) andalso
        native_const "Product_Type.Pair" ["first", "second"] "(first,second)";
    val use_native_if =
      native_const "HOL.If" ["cond", "yes", "no"] "ifcond{yes}else{no}";
    (** Shared constructor-pattern helpers. They recognize native tuple syntax,
        recover constructor metadata, append phantom markers and allocate fresh
        binders for Box fields. Each helper returns only printing metadata; the
        callers retain their distinct shallow/frontier matching behavior. **)
    fun is_native_tuple (Constant "Product_Type.Pair") = use_native_tuple
      | is_native_tuple _ = false;
    (* Adapted nullary boolean constructors retain their registered literal
       syntax even though code adaptation removes their Datatypecons nodes. *)
    fun native_bool_pattern (Constant c) =
          if c = "HOL.True" orelse c = "HOL.False" then
            (case const_syntax c of
              SOME (0, Plain_printer literal) => SOME (str literal)
            | _ => NONE)
          else NONE
      | native_bool_pattern _ = NONE;
    fun constructor_pat pat =
      (case Code_Thingol.unfold_const_app pat of
        SOME ({sym, dom, ...}, ts) =>
          if (is_constr sym orelse is_native_tuple sym
              orelse is_some (native_bool_pattern sym)) andalso length dom = length ts
          then SOME (sym, dom, ts)
          else NONE
      | NONE => NONE);
    fun constructor_name sym =
      (case lookup_constant_typeco sym of
        SOME parent => tyco_name_str parent ^ "::" ^ deresolve_base sym
      | NONE => deresolve_base sym);
    fun constructor_pattern sym field_prts =
      let
        val phantom_count =
          (case lookup_constant_typeco sym of
            SOME parent => length (phantom_table (Type_Constructor parent))
          | NONE => 0);
        val args = field_prts @ replicate phantom_count (str "PhantomData");
      in
        (case native_bool_pattern sym of
          SOME literal => literal
        | NONE =>
            if is_native_tuple sym then rust_parens field_prts
            else if null args then str (constructor_name sym)
            else Pretty.block [str (constructor_name sym), str " ", rust_parens args])
      end;
    fun fresh_box_binder (index, namectxt) =
      let val (name, namectxt') = Name.variant ("p" ^ Int.toString index) namectxt
      in (name, (index + 1, namectxt')) end;
    fun constructor_field_boxes sym ts =
      if is_constr sym then
        let val boxes = box_table sym
        in if length boxes = length ts then boxes else map (K false) ts end
      else map (K false) ts;
    fun wildcard_unused_pattern used_vars =
      let
        fun wildcard (IVar (SOME v)) =
              if member (op =) used_vars v then IVar (SOME v) else IVar NONE
          | wildcard (t1 `$ t2) = wildcard t1 `$ wildcard t2
          | wildcard ((v, ty) `|=> (t, rty)) = (v, ty) `|=> (wildcard t, rty)
          | wildcard (ICase {term, typ, clauses, primitive}) =
              ICase {
                term = wildcard term,
                typ = typ,
                clauses = map (fn (pat, body) => (wildcard pat, body)) clauses,
                primitive = primitive
              }
          | wildcard t = t
      in wildcard end;
    (** Main term printer. Handles all iterm constructors:
        IConst (constants/constructors), IVar (variables), `$ (application),
        `|=> (lambda/pattern abstraction), ICase (case/let/match).
        The triple (need_box, box_prcs, clone_prcs) controls Box/clone wrapping:
          need_box: whether to wrap the result in Box
          box_prcs: Box wrapping function for expressions
          clone_prcs: clone wrapping function (clone for exprs, I for patterns) **)
    fun print_term_gen is_pseudo_fun wrappers some_thm vars context t =
          print_term_expected NONE is_pseudo_fun wrappers some_thm vars context t
    and print_term_expected expected is_pseudo_fun
        (wrappers as (need_box, box_prcs, clone_prcs)) some_thm vars context t =
          let
            (* Dictionary-selected functions may need an implicit adapter
               back to the ordinary flat grouping when no context is supplied.
               Preserve fixed container positions in the source shape to avoid
               unnecessary structural conversions; the function item uses that
               same result layout. A real contextual expectation takes precedence. *)
            val effective_expected =
              (case (t, expected) of
                (_, SOME _) => expected
              | (ICase {clauses = [], ...}, NONE) =>
                  (* The original case application retains its result type even
                     after all undefined branches have been erased. *)
                  Option.map (fn ty => {hol_type = ty,
                    rust_shape = default_rust_shape ty}) (term_type vars t)
              | (_, NONE) =>
                  (case (term_type vars t, selected_term_rust_shape vars t) of
                    (SOME source_ty, SOME (source_shape as Rust_Fn _)) =>
                      let val target_shape = default_rust_shape source_ty in
                        if equal_shape_types (shape_type source_shape, source_ty)
                            andalso not (equal_rust_shapes (source_shape, target_shape))
                        then SOME {hol_type = source_ty,
                          rust_shape = if has_selected_container source_shape
                            then source_shape else target_shape}
                        else NONE
                      end
                  | _ => NONE));
          in
          (case (t, effective_expected) of
            (ICase {clauses = [], ...}, SOME {rust_shape, ...}) =>
              (* An empty case has no surviving branch to supply Rust's operand
                 type. Keep its contextual shape on the diverging expression,
                 particularly before overloaded native operators, and apply any
                 recursive-field Box outside that typed result. *)
              let
                val printed = print_term_raw effective_expected is_pseudo_fun
                  (false, box_prcs, clone_prcs) some_thm vars rust_delimited t;
                val typed = typed_identity vars rust_shape printed;
              in if need_box then box_prcs typed else typed end
          | (_, SOME {rust_shape = target_shape as Rust_Fn _, ...}) =>
              (case term_type vars t of
                SOME source_ty =>
                  let
                    val source_shape =
                      (case selected_term_rust_shape vars t of
                        SOME shape =>
                          if equal_shape_types (shape_type shape, source_ty)
                          then shape else default_rust_shape source_ty
                      | NONE => default_rust_shape source_ty);
                  in
                  if not (equal_rust_shapes (source_shape, target_shape))
                  then
                    let
                      val adapted = print_function_adapter target_shape
                        is_pseudo_fun some_thm vars t
                    in if need_box then box_prcs adapted else adapted end
                  else print_term_raw effective_expected is_pseudo_fun wrappers some_thm vars context t
                  end
              | NONE => print_term_raw effective_expected is_pseudo_fun wrappers some_thm vars context t)
          | (_, SOME {rust_shape = target_shape as Rust_Tyco _, ...}) =>
              (case (case selected_term_rust_shape vars t of
                  SOME shape => SOME shape
                | NONE => syntax_term_rust_shape effective_expected t) of
                SOME source_shape =>
                  if equal_shape_types (shape_type source_shape, shape_type target_shape)
                      andalso not (equal_rust_shapes (source_shape, target_shape))
                  then
                    let val adapted = print_container_adapter source_shape target_shape
                      is_pseudo_fun some_thm vars t
                    in if need_box then box_prcs adapted
                      else rust_block_expr context adapted end
                  else print_term_raw effective_expected is_pseudo_fun wrappers some_thm vars context t
              | NONE => print_term_raw effective_expected is_pseudo_fun wrappers some_thm vars context t)
          | _ => print_term_raw effective_expected is_pseudo_fun wrappers some_thm vars context t)
          end
    and print_term_raw expected is_pseudo_fun (need_box, box_prcs, clone_prcs)
        some_thm vars context (IConst const) =
          let
            fun print_const f =
              print_app_with_clone expected is_pseudo_fun
                (box_prcs, clone_prcs) some_thm vars f (const, [])
          in
            print_term_with_cons_and_box expected (need_box, box_prcs) print_const context (IConst const)
          end
      | print_term_raw _ _ _ _ _ _ (IVar NONE) =
          str "_"
      | print_term_raw _ _ (need_box, box_prcs, clone_prcs) _ vars _ (IVar (SOME v)) =
          if need_box
          then box_prcs (clone_prcs (str (rv_lookup_var vars v)))
          else clone_prcs (str (rv_lookup_var vars v))
      | print_term_raw expected is_pseudo_fun (need_box, box_prcs, clone_prcs)
          some_thm vars context (t as _ `$ _) =
          let
            fun print_app_term f =
              (case Code_Thingol.unfold_const_app t
              of SOME app => (*function or typeco*)
                print_app_with_clone expected is_pseudo_fun
                  (box_prcs, clone_prcs) some_thm vars f app
              | NONE => (*closure*)
                let
                  val (t', ts') = Code_Thingol.unfold_app t
                  val closure_expecteds =
                    (case selected_term_rust_shape vars t' of
                      SOME shape => rust_shape_argument_expecteds shape
                    | NONE => []);
                  val params = map_index (fn (i, arg) =>
                    print_term_expected
                      (if i < length closure_expecteds then nth closure_expecteds i else NONE)
                      is_pseudo_fun (false, box_prcs, clone_prcs) some_thm vars rust_delimited arg) ts'
                  val representation_groups =
                    (case t' of
                      IVar (SOME v) => Option.map rust_shape_groups
                        (rv_lookup_shape vars v)
                    | _ => NONE);
                  val (partial, over_arity) =
                    (case term_type vars t' of
                      SOME callee_ty =>
                        let
                          val (arg_tys, ret_ty) = fun_typs callee_ty
                          val explicit_arity =
                            (case unfold_rust_pat_abs t' of
                              ([], _) => length arg_tys
                            | (binds, _) => length binds)
                          val given = length ts'
                        in
                          if given < explicit_arity
                          then
                            let
                              val rem_tys = drop given arg_tys
                              val names =
                                Name.invent (rv_names vars |> snd) "a" (length rem_tys)
                                |> map SOME
                              val rem_vars = map IVar names
                              val full_app = Library.foldl (op `$) (t', ts' @ rem_vars)
                              val lambda_t =
                                (ListPair.zip (names, rem_tys)) `|==> (full_app, ret_ty)
                            in (SOME lambda_t, NONE) end
                          else if given > explicit_arity andalso explicit_arity > 0
                          then (NONE, SOME explicit_arity)
                          else (NONE, NONE)
                        end
                    | NONE => (NONE, NONE))
                in
                  case partial of
                    SOME lambda_t => print_lambda is_pseudo_fun some_thm vars lambda_t
                  | NONE =>
                      let
                        fun print_callee t =
                          (case t of
                            _ `|=> _ =>
                              (* A lambda used immediately as the callee of a
                                 function-value application is already being
                                 split by the surrounding call printer.  Print
                                 only its syntactic binders here; adding
                                 type-level eta binders would consume arguments
                                 that this application boundary is meant to
                                 pass explicitly. *)
                              print_lambda_gen false is_pseudo_fun some_thm vars t
                          | IVar (SOME v) =>
                              (* The surrounding application already consumes
                                 the variable according to its recorded Rust
                                 groups.  Printing it through the standalone-term
                                 path would first normalize a non-default shape
                                 back to flat, recursively constructing the same
                                 adapter while trying to print its own callee. *)
                              str (rv_lookup_var vars v)
                          | _ =>
                              (* A computed callee (e.g. an If returning a
                                 function) evaluates expressions before it yields
                                 the Rc. Preserve expression cloning there: its
                                 condition can consume a value that a branch
                                 subsequently captures. Only the direct variable
                                 above is merely borrowed as the call target. *)
                              print_term_app is_pseudo_fun some_thm vars rust_callee t)
                        fun call callee args =
                          rust_open(
                            str "(*"
                            :: callee
                            :: str ")("
                            :: commas_append args
                            @ [str ")"])
                        fun call_groups callee [] args =
                              if null args then callee else call callee args
                          | call_groups callee (n :: ns) args =
                              let
                                val split_at = Int.min (n, length args);
                                val (args1, args2) = chop split_at args;
                                val next = call callee args1;
                              in
                                if null args2 then next
                                else call_groups next ns args2
                              end;
                      in
                        (case representation_groups of
                          SOME groups => call_groups (print_callee t') groups params
                        | NONE =>
                            (case over_arity of
                              SOME n =>
                                let
                                  val (params1, params2) = chop n params
                                  val first = call (print_callee t') params1
                                in call first params2 end
                            | NONE =>
                                (* The callee is a function value of type
                                   Rc<dyn Fn(..)>, which is not directly callable
                                   (unlike Box, Rc has no Fn impl). Dereference
                                   the Rc before applying the arguments. *)
                                call (print_callee t') params))
                      end
                end)
          in
            print_term_with_cons_and_box expected (need_box, box_prcs) print_app_term context t
          end
      | print_term_raw expected is_pseudo_fun (need_box, box_prcs, _)
          some_thm vars context (t as _ `|=> _) =
          (* A lambda is the term-level representation of a HOL function value.
             When such a value inhabits a recursive datatype field, the same
             constructor-field Box decision used for constants and applications
             must also wrap the Rc<dyn Fn(..)> closure. *)
          let
            fun print_abs _ =
              (case expected of
                SOME {rust_shape = shape as Rust_Fn _, ...} =>
                  if has_selected_container shape
                  then print_function_adapter shape is_pseudo_fun some_thm vars t
                  else print_lambda is_pseudo_fun some_thm vars t
              | _ => print_lambda is_pseudo_fun some_thm vars t)
          in print_term_with_cons_and_box expected (need_box, box_prcs) print_abs context t end
      | print_term_raw expected is_pseudo_fun (need_box, box_prcs, clone_prcs)
          some_thm vars context (ICase case_expr) =
          case Code_Thingol.unfold_const_app (#primitive case_expr)
              of SOME (app as ({ sym = Constant const, ... }, _)) =>
                  if is_none (const_syntax const)
                  then print_case expected is_pseudo_fun (need_box, box_prcs, clone_prcs) some_thm vars context case_expr
                  else
                    let
                      fun print_syntax f =
                        print_app_with_clone expected is_pseudo_fun
                          (box_prcs, clone_prcs) some_thm vars f app
                    in
                      (* A case expression whose primitive has registered syntax
                         (in particular HOL.If) can itself occupy a recursively
                         boxed constructor field.  The syntax printer handles the
                         branches, but the field's Box belongs around the complete
                         conditional expression, just as it does around an ordinary
                         application or lambda in the same constructor position. *)
                      print_term_with_cons_and_box expected
                        (need_box, box_prcs) print_syntax context (ICase case_expr)
                    end
              | NONE => print_case expected is_pseudo_fun (need_box, box_prcs, clone_prcs) some_thm vars context case_expr
    (** Print a term without Box or clone wrapping (for declarations/signatures). **)
    and print_term_decl is_pseudo_fun some_thm vars fxy t =
      print_term_gen is_pseudo_fun (false, I, I) some_thm vars (rust_syntax fxy) t
    (** Print a pattern that has no boxed fields.  Boxed constructor fields are
        handled explicitly by print_shallow_box_patterns or stable_match_compile;
        the generic term printer must never emit a Box dereference pattern. **)
    and print_term_pattern expected is_pseudo_fun some_thm vars fxy t =
      let
        (* A pattern names its fields; it cannot contain representation adapters.
           Retain the selected shapes in the branch context, but print binder
           occurrences with the constructor declaration's own field layout.
           Flattening each binder independently would disagree with a field
           whose result variable has been instantiated by a function. A case
           supplies its scrutinee shape, which also qualifies nullary variants
           such as None consistently with that value's selected type. *)
        val pattern_types =
          (case term_type vars t of
            SOME ty => rv_types (rv_intro_typed_pat_shape
              t ty (case expected of
                SOME {rust_shape, ...} => rust_shape
              | NONE => default_rust_shape ty) vars)
          | NONE => rv_types vars);
        val pattern_vars = (rv_names vars, pattern_types);
      in print_term_expected expected is_pseudo_fun
        (false, I, I) some_thm pattern_vars (rust_syntax fxy) t end
    (** Print a term as an expression (uses box_new and clone). **)
    and print_term_app is_pseudo_fun some_thm vars context t =
      print_term_gen is_pseudo_fun (false, box_new, clone) some_thm vars context t
    (** Prepend type constructor prefix (e.g. "List::") and apply Box wrapping if needed. **)
    and print_term_with_cons_and_box expected (need_box, box_prcs) print_term context t =
      let
        fun lookup_typeco t =
          (case (Code_Thingol.unfold_const_app t)
            of (SOME ((const as {sym as (Constant c), ...}), _))
              => lookup_constant_typeco sym
            | _ => NONE)
        (* A constructor occurrence carries its fully instantiated result type.
           A parameter absent from this variant's fields has no value-level
           witness, even when another variant uses it. Supply that parameter in
           Enum::<...>::; let Rust infer field-witnessed parameters using "_".
           Existing typed PhantomData markers already provide their witnesses.
           This avoids repeating large types on every Cons/Some/etc. Contextual
           Rust shapes preserve the selected grouping of function-valued
           parameters. These qualified paths are legal in patterns as well. *)
        fun print_cons (SOME parent) =
              let
                val type_args =
                  (case Code_Thingol.unfold_const_app t of
                    SOME ({sym, range = result as (tyco `%% tys), ...}, _) =>
                      if tyco = parent then
                        let
                          val shapes = constructor_result_shapes expected result;
                          val needs_witness =
                            (case lookup_constructor_fields sym of
                              SOME (_, vs, fields) =>
                                if length vs = length tys then
                                  let
                                    val witnessed = maps itype_variables fields
                                      @ phantom_table (Type_Constructor parent);
                                  in map (fn v => not (member (op =) witnessed v)) vs end
                                else replicate (length tys) true
                            | NONE => replicate (length tys) true);
                        in
                          if exists I needs_witness then
                            map2 (fn needed => fn shape =>
                              if needed then print_rust_shape shape else str "_")
                              needs_witness shapes
                          else []
                        end
                      else []
                  | _ => []);
                val args =
                  if null type_args then []
                  else [enum "," "::<" ">" type_args];
              in SOME (rust_open (str (tyco_name_str parent) :: args)) end
          | print_cons NONE = NONE
        (* An UNDER-applied constructor -- given fewer arguments than its domain,
           including the zero-argument case -- is eta-expanded into a closure by
           print_app_expr (saturated_application), so it must NOT get the `Tyco::`
           prefix: that belongs only on a fully-applied constructor reference.
           A partial application such as `Cons x` (1 of 2 args) would otherwise
           print as the invalid `List::{ ..closure.. }`. *)
        val is_eta_constr =
          (case Code_Thingol.unfold_const_app t
            of SOME (({ dom, ... }), ts) => length ts < length dom
            | _ => false)
        (* When a constructor has registered const_syntax (e.g. Product_Type.Pair
           mapped to native tuple syntax "!(_, _)"), the template already encodes
           the full printed form.  Prepending Tyco:: would produce malformed output
           like "Prod::(a, b)".  Suppress the prefix whenever custom syntax is in use. *)
        val has_const_syntax =
          (case Code_Thingol.unfold_const_app t
            of SOME ({sym = Constant c, ...}, _) => is_some (const_syntax c)
            | _ => false)
        val typeco_prefix =
          if is_eta_constr orelse has_const_syntax then NONE
          else print_cons (lookup_typeco t)
        (* When a `Tyco::` prefix is prepended, the constructor application is
           atomic (`Tyco::Cons(args)` never needs outer brackets), so print it at
           NOBR -- otherwise gen_print_app may brackify it at BR and the prefix
           lands outside the parens, producing the invalid `Tyco::(Cons(args))`.
           A Box wrapper also supplies an argument boundary. Other terms keep
           their enclosing position and precedence. *)
        val term = print_term
          (if need_box orelse is_some typeco_prefix then rust_delimited else context)
        val term_with_cons =
          (case typeco_prefix of
            NONE => term
          | SOME prefix => rust_open [prefix, str "::", term])
        val term_with_box =
          if need_box
          then (box_prcs term_with_cons)
          else term_with_cons
      in
        term_with_box
      end
    (** Print a function/constructor application expression.
        Handles constructors (with Box wrapping per argument),
        pseudo-functions, and regular functions (with generic prefix for trait dispatch). **)
    and print_app_expr expected is_pseudo_fun (box_prcs, clone_prcs)
       some_thm vars (app as ((const as { sym, dicts, dom, range, ... }), ts)) =
        if is_constr sym then
          let
            val wanted = length dom
            val need_box_list = box_table sym
            val expected_args = argument_expecteds expected sym dom range
            (* One PhantomData marker per phantom param of the parent datatype,
               appended after the real args.  Recover each marker's concrete
               type from this constructor occurrence's instantiated result.  A
               phantom constructor has no ordinary field from which Rust can
               infer that type: when it is passed to another generic function,
               a bare `PhantomData` otherwise introduces an unrelated inference
               variable and triggers E0283 even though HOL fixed the type.  The
               explicit `PhantomData::<T>` path remains valid as both an
               expression and an irrefutable pattern. *)
            val phantom_vs =
              (case lookup_constant_typeco sym of
                SOME parent => phantom_table (Type_Constructor parent)
              | NONE => [])
            val phantom_shapes =
              (case (lookup_constructor_fields sym, range) of
                (SOME (parent, vs, _), result as (range_parent `%% range_args)) =>
                  if parent = range_parent andalso length vs = length range_args
                  then
                    let
                      val subst = ListPair.zip
                        (vs, constructor_result_shapes expected result)
                    in map (fn v => AList.lookup (op =) subst v) phantom_vs end
                  else replicate (length phantom_vs) NONE
              | _ => replicate (length phantom_vs) NONE)
            fun print_phantom_arg (SOME shape) =
                  Pretty.block [str "PhantomData::<", print_rust_shape shape, str ">"]
              | print_phantom_arg NONE = str "PhantomData"
            val phantom_args = map print_phantom_arg phantom_shapes
            val phantom_count = length phantom_args
          in
            if wanted = 0
            then
              if phantom_count = 0
              then [(str o deresolve_base) sym]
              else [Pretty.block [(str o deresolve_base) sym, str " ", rust_parens phantom_args]]
            else if length ts = wanted
            then
              [rust_open [
                (str o deresolve_base) sym,
                str " ",
                rust_term_parens ts
                  (map2
                    (fn (t, need_box) => fn expected_arg =>
                      print_term_expected expected_arg is_pseudo_fun
                        (need_box, box_prcs, clone_prcs) some_thm vars rust_delimited t)
                    (ListPair.zip (ts, need_box_list)) expected_args
                   @ phantom_args)]]
            else 
              let 
                val saturated_t = Code_Thingol.saturated_application wanted app
              in
                [print_term_expected expected is_pseudo_fun
                  (false, box_prcs, clone_prcs) some_thm vars rust_delimited saturated_t]
              end
          end
        else if is_pseudo_fun sym
          then (str o deresolve) sym @@ str "()"
        else
          let 
            val method_arity = trait_method_arity sym
            val is_trait_method_call = is_some method_arity
            val wanted_app =
              if is_trait_method_call
              then
                (* Trait method signatures are governed by the class parameter's
                   declared arity. This is deliberately independent of the
                   implementing constant's instantiated Rust type: for an instance
                   at HOL `fun`, the method result/arguments may themselves be
                   function values and must remain a single `Self` parameter or
                   result in Rust, not leak extra closure arguments into the method
                   call. *)
                the method_arity
              else length dom
            val expected_args =
              if is_trait_method_call
              then trait_argument_expecteds const
              else ordinary_argument_expecteds expected vars const ts
            (** Mirror the eta-expansion in binding_of_stmt: a single equation with
                empty LHS (e.g., [size_list = gen_length zero_nat]) is eta-expanded
                to one argument before being emitted as a Rust function. **)
            val wanted_fn =
              if is_trait_method_call
              then
                (* Class parameters and reconstructed concrete instance methods
                   are emitted through Rust trait methods (`A::method` or
                   `Tyco::method`) whose signatures consume every top-level HOL
                   arrow as one uncurried Rust parameter.  A concrete instance
                   equation may be eta-reduced (for example one pattern returning
                   a closure for a two-arrow method), but print_inst_impl
                   eta-expands the impl body to the trait arity.  Calls printed as
                   trait methods must therefore use the instantiated method arity,
                   not the raw equation's LHS length, so `m x y` prints as
                   `T::m(x, y)` rather than as a call of a returned
                   `Rc<dyn Fn(..)>`. *)
                wanted_app
              else ordinary_function_arity sym wanted_app
            (** After the Rust function's equation parameters are consumed, the
                remaining HOL arrows describe calls on its returned function
                value.  Preserve a polymorphic result boundary here as well: for
                `comp`, a result variable instantiated by `A => A` changes the
                residual shape from `[Nat, A]` to `[Nat][A]`, so the two arguments
                must be emitted as successive Rc<dyn Fn> calls. **)
            val ordinary_returned_shape =
              (case lookup_constant_fun sym of
                SOME (((_, decl_ty), _), _) =>
                  let
                    val decl_tail = drop_fun_type wanted_fn decl_ty;
                    val inst_tail = mk_fun_ty (drop wanted_fn dom, range);
                    (* The ordinary function's generic result is the same
                       concrete Rust type as its dictionary-adapted arguments.
                       Reuse their dictionary substitution: a function instance
                       can select unary groups even when the erased result
                       arrows would otherwise form one flat parameter group. *)
                    val inst_ty = mk_fun_ty (dom, range);
                    val subst = dictionary_shape_subst const decl_ty inst_ty
                      |> refine_container_argument_shapes [] vars const ts decl_ty inst_ty;
                  in SOME (instantiate_rust_shape subst decl_tail inst_tail) end
              | NONE => NONE)
            (* A nullary concrete method constructs its result at the selected
               instance type. Its unconstrained instance parameters must retain
               the surrounding result layout, just like result-only parameters
               of an ordinary function. Match the implementation's declaration
               so fixed receiver constructors/Fn boundaries remain fixed, then
               restore explicit dictionary evidence. No existing receiver value
               or container argument is converted. *)
            val prefix_target_shape =
              let
                val fallback = trait_receiver_shape const;
              in
                if is_trait_method_call andalso wanted_app = 0 then
                  (case (inst_method_info sym, lookup_constant_fun sym) of
                    (SOME (_, cp), SOME (((_, decl_ty), _), _)) =>
                      (case classparam_decl cp of
                        SOME (_, self_var, method_ty) =>
                          (case match_class_self self_var method_ty decl_ty of
                            SOME decl_self =>
                              let
                                val inst_ty = mk_fun_ty (dom, range);
                                val subst = dictionary_shape_subst const decl_ty inst_ty
                                  |> refine_expected_result expected decl_ty inst_ty
                                  |> map (fn (v, shape) =>
                                    (v, the_default shape (typearg_dictionary_shape const
                                      (shape_type shape))));
                              in instantiate_rust_shape subst decl_self
                                (trait_receiver_type const) end
                          | NONE => fallback)
                      | NONE => fallback)
                  | _ => fallback)
                else fallback
              end
            val returned_groups =
              if is_trait_method_call
              then
                (case trait_result_shape_for prefix_target_shape const of
                  SOME shape => rust_shape_groups shape
                | NONE => [])
              else (case ordinary_returned_shape of
                SOME shape => rust_shape_groups shape | NONE => [])
            (* For a class-method (classparam) call, the type to dispatch on is the
               class's own type variable, carried by the dictionary — NOT
               necessarily the first argument's type. For `equal :: 'a => ..` they
               coincide, but for `len_of :: 'a itself => nat` the argument is
               `'a itself` while dispatch is on the phantom `'a`. The leading
               Dict_Var names that type variable, giving `A::method(..)`. *)
            val classparam_dispatch_var =
              let
                fun plain_var (Code_Thingol.Dict_Var {var, ...}) = SOME var
                  | plain_var (Code_Thingol.Dict_Const _) = NONE
                fun dict_var (Code_Thingol.Dict (_, plain)) = plain_var plain
              in get_first dict_var (List.concat dicts) end
            (* Return-type polymorphism turbofish. When a generic parameter of the
               called function occurs ONLY in its result type and not in any
               argument type, the call site has nothing from which to infer that
               type argument, so rustc reports E0282 ("type annotations needed").
               Emit an explicit `name::<T..>(..)` reconstructed from the concrete
               types this IConst is instantiated to. Only plain (non-constructor,
               non-method, non-pseudo) `fun` definitions are affected; class
               methods dispatch through a `Receiver::` prefix instead. The type
               arguments are aligned to the declared generic order — the same
               traversal the fn declaration uses to print its `<..>` list — and
               each is filled from a substitution matching the declared
               polymorphic signature against the instantiated dom/range. *)
            val turbofish =
              if is_some (lookup_method_class sym) orelse is_some (inst_method_info sym)
              then NONE
              else
                (case lookup_constant_fun sym of
                    NONE => NONE
                  | SOME (((_, decl_ty), _), _) =>
                      let
                        val (decl_doms_all, decl_final) = Code_Thingol.unfold_fun decl_ty
                        val n = length dom
                        val decl_arg_tys = take n decl_doms_all
                        val decl_res_tys = drop n decl_doms_all @ [decl_final]
                        val tyvars_of_list =
                          List.foldl (fn (t, acc) => union (op =) (itype_variables t) acc) []
                        val arg_tyvars = tyvars_of_list decl_arg_tys
                        val res_tyvars = tyvars_of_list decl_res_tys
                        val return_only = subtract (op =) arg_tyvars res_tyvars
                        (* Declared generic parameters, in the order the fn decl
                           prints them (see print_generics_and_traits). *)
                        val gens = itype_variables decl_ty
                        (* declared tyvar -> instantiated itype, by structural
                           match of the declared full type vs. the instantiated one. *)
                        val inst_ty = mk_fun_ty (dom, range)
                        (* Generic argument inference keeps its first variable
                           binding and matches constructor argument positions.
                           Preserve that rule while visiting each shared physical
                           declaration/occurrence pair once for this call. *)
                        val seen = Unsynchronized.ref Symtab.empty
                        fun same_pair ((a, b), (c, d)) =
                          pointer_eq (a, c) andalso pointer_eq (b, d)
                        fun unify (ITyVar v, inst) subst =
                              if AList.defined (op =) subst v then subst
                              else (v, inst) :: subst
                          | unify (pair as (decl_tyco `%% ds, _ `%% is)) subst =
                              if length ds = length is then
                                if member same_pair
                                    (the_default [] (Symtab.lookup (!seen) decl_tyco)) pair
                                then subst
                                else
                                  let
                                    val result = List.foldl
                                      (fn ((d, i), s) => unify (d, i) s)
                                      subst (ListPair.zip (ds, is))
                                    val _ = seen := Symtab.map_default (decl_tyco, [])
                                      (cons pair) (!seen)
                                  in result end
                              else subst
                          | unify (_, _) subst = subst
                        val subst = unify (decl_ty, inst_ty) []
                        (* Printing a turbofish disables Rust's ordinary type
                           inference for every generic argument, not just the
                           result-only ones. Reuse the argument expectations and
                           contextual result that the call itself already uses,
                           including shapes below containers. Bound values and
                           explicit dictionary evidence retain their precedence. *)
                        val shape_subst =
                          if null return_only orelse null gens then []
                          else
                            let
                              val arg_count = Int.min
                                (length decl_doms_all, length expected_args)
                              val contextual_subst = fold
                                (fn (decl, SOME {rust_shape, ...}) =>
                                      bind_expected_shape decl rust_shape
                                  | (_, NONE) => I)
                                (ListPair.zip (take arg_count decl_doms_all,
                                  take arg_count expected_args))
                                (dictionary_shape_subst const decl_ty inst_ty)
                              val inst_result =
                                mk_fun_ty (drop (length decl_doms_all) dom, range)
                            in contextual_subst
                              |> refine_expected_result expected decl_final inst_result
                              |> refine_container_argument_shapes [] vars const ts decl_ty inst_ty
                            end
                      in
                        if null return_only orelse null gens then NONE
                        else SOME (enum "," "::<" ">"
                          (map (fn v =>
                             case AList.lookup (op =) subst v of
                               SOME ity =>
                                 print_rust_shape (the_default (default_rust_shape ity)
                                   (AList.lookup (op =) shape_subst v))
                             | NONE => str "_") gens))
                      end)
            (* Rust permits several traits in scope to expose the same associated
               function name (notably binary lattice `sup` and complete-lattice
               `sup`).  A bare `Receiver::method` is then ambiguous, and for a
               concrete receiver its trait may not be imported at all.  Whenever
               the class parameter identifies its declaring class, render the
               call as `<Receiver as Trait>::method`; this also handles mapped and
               mixfix receiver types without requiring a nominal path. *)
            fun qualified_trait_prefix recv_shape class =
              Pretty.block
                [str "<", print_rust_shape recv_shape, str " as ",
                 str (class_name class), str ">::"];
            (* Decide the printed callee and any fully-qualified trait prefix. *)
            val (generic_prefixs, funcname) =
              (case inst_method_info sym of
                  SOME (tyco_s, cp_s) =>
                    (case lookup_method_class (Constant cp_s) of
                        SOME class =>
                          ([qualified_trait_prefix prefix_target_shape class],
                           str (deresolve_base (Constant cp_s)))
                      | NONE =>
                          ([Pretty.block [str (tyco_name_str tyco_s), str "::"]],
                           str (deresolve_base (Constant cp_s))))
                | NONE =>
                    (case lookup_method_class sym of
                      SOME class =>
                        let
                          val recv_shape =
                            (case classparam_dispatch_var of
                              SOME v => Rust_Var v
                            | NONE => prefix_target_shape)
                        in
                          ([qualified_trait_prefix recv_shape class],
                           (str o deresolve_base) sym)
                        end
                    | NONE => ([], (str o deresolve) sym)))
          in
            if (if is_trait_method_call then length ts >= wanted_app else length ts = wanted_app)
            then
              let
                val (ts1, ts2) = chop wanted_fn ts
                val (expected1, remaining_expecteds) = chop wanted_fn expected_args
                (* Extra arguments consume the returned closure's actual
                   signature. A declaration result variable can hide container
                   layouts absent from the callee's top-level argument list. *)
                val returned_expecteds =
                  if is_trait_method_call then []
                  else (case ordinary_returned_shape of
                    SOME shape => rust_shape_argument_expecteds shape | NONE => []);
                val expected2 = map_index (fn (i, fallback) =>
                  if i < length returned_expecteds then nth returned_expecteds i
                  else fallback) remaining_expecteds;
                fun print_args expecteds args =
                  map2 (fn expected_arg => fn t =>
                    print_term_expected expected_arg is_pseudo_fun
                      (false, box_prcs, clone_prcs) some_thm vars rust_delimited t)
                    expecteds args
                fun call_rc callee args =
                  rust_open [str "(*", callee, str ")", rust_parens args]
                val call1 =
                  generic_prefixs
                  @ funcname
                  :: the_list turbofish
                   @ [rust_term_parens ts1
                       (print_args expected1 ts1)]
              in
                if List.null ts2
                then [rust_open call1]
                else
                  let
                    fun call_groups callee [] args expecteds =
                          call_rc callee (print_args expecteds args)
                      | call_groups callee (n :: ns) args expecteds =
                          let
                            val split_at = Int.min (n, length args);
                            val (args1, args2) = chop split_at args;
                            val (expected1, expected2) = chop split_at expecteds;
                            val next = call_rc callee
                              (print_args expected1 args1);
                          in
                            if null args2 then next
                            else call_groups next ns args2 expected2
                          end;
                    val result = call_groups (rust_open call1)
                      returned_groups ts2 expected2;
                  in [result] end
              end
            else
              let 
                val saturated_t = Code_Thingol.saturated_application wanted_app app
              in
                [print_term_expected expected is_pseudo_fun
                  (false, box_prcs, clone_prcs) some_thm vars rust_delimited saturated_t]
              end
          end
    (** Print an application, applying registered const_syntax if any and
        otherwise falling back to print_app_expr. The expected Rust shape and
        Box/clone wrappers are threaded through ordinary and syntax applications. **)
    and gen_print_app_rvars expected print_app_expr print_term some_thm vars
        (context as (_, fxy))
        (app as (const as { sym, dom, range, ... }, ts)) =
      (case sym of
        Constant name =>
          let
            val expected_args = argument_expecteds expected sym dom range
            fun print_args context expecteds args =
              map2 (fn expected_arg => fn t =>
                print_term expected_arg some_thm vars context t) expecteds args;
            (* A target-syntax function can hide every occurrence of a result-only
               type parameter from Rust inference.  This is common for adapted
               fixed-width words (`cast`, numerals, zero): Thingol still knows the
               concrete result width, but the printed runtime call otherwise only
               exposes an unconstrained `RustWord<_>`.  An explicit identity call
               preserves the expression while carrying the mapped result type to
               rustc. *)
            fun force_mapped_result_type p =
              (case (drop (length ts) dom, range) of
                ([], (tyco `%% (_ :: _))) =>
                  if is_some (tyco_syntax tyco)
                  then
                    let
                      val result_shape =
                        (case expected of
                          SOME {rust_shape, ...} =>
                            if equal_shape_types (shape_type rust_shape, range)
                            then rust_shape else default_rust_shape range
                        | NONE => default_rust_shape range);
                    in typed_identity vars result_shape p end
                  else p
              | _ => p);
            (* A syntax template consumes only its declared prefix. The
               remaining arrows describe the returned Rc function, not extra
               template arguments. If only part of that function is applied,
               eta-expand the missing arguments before emitting one uncurried
               call. Expected types are paired only with arguments present at
               this application, never with all domains of a function result. *)
            fun print_syntax_application wanted print_prefix =
              if length ts < wanted orelse
                  (length ts > wanted andalso length ts < length dom)
              then print_term expected some_thm vars context
                (Code_Thingol.saturated_application (length dom) app)
              else
                let
                  val (ts1, ts2) = chop wanted ts;
                  val expected1 = take wanted expected_args;
                  val expected2 = take (length ts2) (drop wanted expected_args);
                  val prefix = print_prefix expected1 ts1
                    (if null ts2 then fxy else NOBR);
                  val result =
                    if null ts2 then prefix
                    else rust_open [str "(*(", prefix, str "))",
                      rust_term_parens ts2 (print_args rust_delimited expected2 ts2)];
                in force_mapped_result_type result end;
            fun print_registered_syntax () =
              (case const_syntax name of
                NONE => brackify fxy (print_app_expr some_thm vars app)
              | SOME (wanted, Plain_printer s) =>
                  (* A plain path denotes a Rust item. Saturated calls use
                     comma-separated argument lists; as a first-class function
                     it goes through the same Rc eta wrapper as other terms. *)
                  print_syntax_application wanted
                    (fn expecteds => fn args => fn _ =>
                      if wanted = 0 then str s
                      else rust_open [str s,
                        rust_term_parens args (print_args rust_delimited expecteds args)])
              | SOME (wanted, Complex_printer print) =>
                  print_syntax_application wanted
                    (fn expecteds => fn args => fn context =>
                      let
                        (* Standard mixfix/infix templates print each argument
                           occurrence once in hole order. Two holes
                           may contain the same shared term while requiring
                           different representations. Consume each supplied
                           occurrence once rather than reusing its first index.
                           The upstream callback has no slot identifier for a
                           custom ML printer that duplicates/reorders identical
                           physical arguments; such printers must not rely on
                           differing per-occurrence expectations. *)
                        val pending = Unsynchronized.ref (args ~~ expecteds);
                        fun expected_of t =
                          let
                            fun take [] = (NONE, [])
                              | take ((arg, expected) :: rest) =
                                  if pointer_eq (arg, t) then (expected, rest)
                                  else let val (result, remaining) = take rest
                                    in (result, (arg, expected) :: remaining) end;
                            val (result, remaining) = take (!pending);
                            val _ = pending := remaining;
                          in result end;
                        fun print_term_raw some_thm raw_vars fxy t =
                          print_term (expected_of t) some_thm
                            (raw_vars, rv_types vars) (rust_syntax fxy) t;
                      in
                        print (print_term_raw some_thm) some_thm (rv_names vars)
                          context (args ~~ take wanted dom)
                      end))
          in
            (case (name, ts) of
              ("String.Code.abort", _) =>
                if is_some (tyco_syntax "String.literal") andalso is_some (const_syntax name)
                then print_registered_syntax ()
                else if length ts < 2 then
                  (* An unapplied abort is a function value. Reuse ordinary
                     eta expansion/capture handling until both protocol
                     arguments (message and delayed fallback) are available. *)
                  print_term expected some_thm vars context
                    (Code_Thingol.saturated_application 2 app)
                else
                  let
                    (* String.literal's executable datatype is an ASCII spine:
                       Literal has seven low-to-high bits and its boxed tail.
                       Decode the actual message value, not its ML source text,
                       so computed messages retain every character. Local names
                       live in this block and are introduced only after the
                       caller's message expression has been printed/evaluated. *)
                    val literal_sym = Constant "String.Literal";
                    val _ =
                      if is_some (const_syntax "String.Literal")
                          orelse is_none (lookup_constant_typeco literal_sym)
                      then error "Rust Code.abort requires the standard String.literal datatype"
                      else ();
                    val bits = map (fn i => "abort_b" ^ string_of_int i) (0 upto 6);
                    val byte = space_implode " | "
                      (map_index (fn (i, bit) =>
                        "((" ^ bit ^ " as u8) << " ^ string_of_int i ^ ")") bits);
                    val tail = if List.last (box_table literal_sym)
                      then "*abort_tail" else "abort_tail";
                    val loop_header = str ("while let " ^ constructor_name literal_sym ^
                      "(" ^ space_implode ", " (bits @ ["abort_tail"]) ^ ") = abort_value");
                    (* A saturated abort diverges at every HOL result type.
                       Retain the result after all supplied arguments, including
                       any consumed function-result arrows. Native operators need
                       that type instead of selecting a trait implementation for !.
                       An enclosing Rust shape takes precedence over the default. *)
                    val result_shape = (case expected of
                      SOME {rust_shape, ...} => rust_shape
                    | NONE => default_rust_shape
                        (mk_fun_ty (drop (length ts) dom, range)));
                    val printed_abort = rust_parens [rust_bare_block [
                      rust_open [str "let mut abort_value = ",
                        print_term NONE some_thm vars rust_delimited (hd ts), str ";"],
                      str "let mut abort_message = std::string::String::new();",
                      rust_block loop_header [
                        str ("abort_message.push(char::from(" ^ byte ^ "));"),
                        str ("abort_value = " ^ tail ^ ";")],
                      str "panic!(\"{}\", abort_message)"
                    ]];
                  in
                    (* Neither the delayed fallback nor later application
                       arguments are evaluated or printed as calls on the
                       diverging result. The identity only carries its type. *)
                    typed_identity vars result_shape printed_abort
                  end
            | ("Product_Type.Pair", [left, right]) =>
                if use_native_tuple then
                  rust_term_parens [left, right]
                    (print_args rust_delimited expected_args [left, right])
                else print_registered_syntax ()
            | ("HOL.If", [cond, then_t, else_t]) =>
                if use_native_if then rust_block_expr context (rust_if
                  (print_term NONE some_thm vars rust_condition cond)
                  (print_term expected some_thm vars rust_tail then_t)
                  (print_term expected some_thm vars rust_tail else_t))
                else print_registered_syntax ()
            | _ => print_registered_syntax ())
          end
      | _ => brackify fxy (print_app_expr some_thm vars app))
    and print_app_with_clone expected is_pseudo_fun (box_prcs, clone_prcs) some_thm vars =
      gen_print_app_rvars expected
      (print_app_expr expected is_pseudo_fun (box_prcs, clone_prcs))
      (fn expected => print_term_expected expected is_pseudo_fun
        (false, box_prcs, clone_prcs)) some_thm vars
    (** Bind a clause pattern, introducing its variables (printed as a pattern). **)
    and print_bind_typed is_pseudo_fun some_thm fxy pat ty vars =
      let val vars' = rv_intro_typed_pat pat ty vars
      in (print_term_pattern NONE is_pseudo_fun some_thm vars' fxy pat, vars') end
    and print_bind_typed_shape is_pseudo_fun some_thm fxy pat ty shape vars =
      let
        val vars' = rv_intro_typed_pat_shape pat ty shape vars;
        val printed_pat =
          (case pat of
            IVar (SOME v) => str (rv_lookup_var vars' v)
          | _ => print_term_pattern (SOME {hol_type = ty, rust_shape = shape})
              is_pseudo_fun some_thm vars' fxy pat);
      in (printed_pat, vars') end
    and pat_contains_boxed_field pat =
      (case Code_Thingol.unfold_const_app pat of
        SOME ({sym, ...}, ts) =>
          if is_constr sym then
            let
              val boxes = box_table sym;
              val boxed_here =
                length boxes = length ts andalso
                  exists (fn (_, need_box) => need_box) (ListPair.zip (ts, boxes));
            in boxed_here orelse exists pat_contains_boxed_field ts end
          else exists pat_contains_boxed_field ts
      | NONE => false)
    (** A Box field only forces staged matching when its source pattern inspects
        the value inside the Box.  Rust can bind a Box field to a temporary in the
        original constructor pattern and move its contents into the source
        variable inside that arm.  Constructor patterns below a Box still need
        stable_match_compile, because stable Rust cannot dereference a Box in a
        pattern. **)
    and pat_requires_nested_box_match pat =
      (case Code_Thingol.unfold_const_app pat of
        SOME ({sym, ...}, ts) =>
          if is_constr sym then
            let
              val boxes0 = box_table sym;
              val boxes =
                if length boxes0 = length ts then boxes0 else map (K false) ts;
              fun field_requires_nested (field_pat, need_box) =
                if need_box
                then
                  (case field_pat of
                    IVar _ => false
                  | _ => true)
                else pat_requires_nested_box_match field_pat;
            in exists field_requires_nested (ListPair.zip (ts, boxes)) end
          else exists pat_requires_nested_box_match ts
      | NONE => false)
    (** Print patterns whose Box fields contain only variables or wildcards.
        A used source variable is represented by a fresh outer field binder and
        an arm-local move, for example `Suc (p0) => { let a = *p0; ... }`.
        Keeping this lowering local to an arm preserves the source tuple match
        and its equation order. **)
    and print_shallow_box_patterns is_pseudo_fun some_thm vars pats =
      let
        fun print_pat need_box pat state =
          if need_box then
            (case pat of
              IVar NONE => ((str "_", []), state)
            | IVar (SOME v) =>
                let
                  val (binder, state') = fresh_box_binder state;
                  val source_name = rv_lookup_var vars v;
                  val bind = rust_open
                    [str "let ", str source_name, str " = *", str binder, str ";"];
                in ((str binder, [bind]), state') end
            | _ => error "Nested constructor pattern reached shallow Box lowering")
          else
            (case constructor_pat pat of
              SOME (sym, _, ts) =>
                  let
                    val boxes = constructor_field_boxes sym ts;
                    val (printed_fields, state') =
                      fold_map (fn (field_pat, field_box) =>
                        print_pat field_box field_pat)
                        (ListPair.zip (ts, boxes)) state;
                    val field_prts = map #1 printed_fields;
                    val lets = maps #2 printed_fields;
                  in ((constructor_pattern sym field_prts, lets), state') end
            | NONE =>
                ((print_term_pattern NONE is_pseudo_fun some_thm vars NOBR pat, []), state));
        val initial_state = (0, snd (rv_names vars));
        val (printed, _) = fold_map (print_pat false) pats initial_state;
      in (map #1 printed, maps #2 printed) end
    (** Print the stable-Rust pattern visible before crossing a Box boundary.
        Constructor patterns below a Box are replaced by a fresh field binder;
        the returned residual pairs carry the explicit dereference scrutinee and
        the source pattern that must be compiled inside the selected arm.  Thus
        all function arguments can stay in one outer tuple match while only the
        part that stable Rust cannot express as a pattern becomes nested. **)
    and print_box_frontier_patterns is_pseudo_fun some_thm vars pats_tys =
      let
        fun print_pat need_box ty pat state =
          if need_box then
            (case pat of
              IVar NONE => ((str "_", [], []), state)
            | IVar (SOME v) =>
                let
                  val (binder, state') = fresh_box_binder state;
                  val source_name = rv_lookup_var vars v;
                  val bind = rust_open
                    [str "let ", str source_name, str " = *", str binder, str ";"];
                in ((str binder, [bind], []), state') end
            | _ =>
                let
                  val (binder, state') = fresh_box_binder state;
                  val scrutinee = Pretty.block [str "*", str binder];
                in ((str binder, [], [((scrutinee, ty), pat)]), state') end)
          else
            (case constructor_pat pat of
              SOME (sym, dom, ts) =>
                  let
                    val boxes = constructor_field_boxes sym ts;
                    val fields = ListPair.zip (ListPair.zip (ts, dom), boxes);
                    val (printed_fields, state') =
                      fold_map (fn ((field_pat, field_ty), field_box) =>
                        print_pat field_box field_ty field_pat) fields state;
                    val field_prts = map #1 printed_fields;
                    val lets = maps #2 printed_fields;
                    val residuals = maps #3 printed_fields;
                  in
                    ((constructor_pattern sym field_prts, lets, residuals), state')
                  end
            | NONE =>
                ((print_term_pattern NONE is_pseudo_fun some_thm vars NOBR pat, [], []), state));
        val initial_state = (0, snd (rv_names vars));
        val (printed, (_, namectxt')) = fold_map (fn (pat, ty) =>
          print_pat false ty pat) pats_tys initial_state;
        (* Residual matches are printed after the surface pattern.  Carry the
           generated surface binders into their name context so an inner field
           cannot reuse (and shadow) a still-live outer name such as p0. *)
        val vars' = ((fst (rv_names vars), namectxt'), rv_types vars);
      in (map #1 printed, maps #2 printed, maps #3 printed, vars') end
    and pat_irrefutable pat =
      (case pat of
        IVar _ => true
      | _ =>
          (case Code_Thingol.unfold_const_app pat of
            SOME ({sym, ...}, ts) =>
              is_single_constr sym andalso List.all pat_irrefutable ts
          | NONE => false))
    and direct_irrefutable_patterns pats =
      List.all pat_irrefutable pats andalso
        not (exists pat_contains_boxed_field pats)
    (* Thingol can lift a one-clause case into a lambda parameter even when the
       source pattern is refutable or traverses boxed datatype fields. Rust
       parameters permit neither. Keep the original variable and case body for
       those abstractions so print_case performs its ordinary failure handling
       and staged Box extraction. Use this same unfolding for immediate-callee
       arity analysis: lifting through a retained case would count binders that
       the actual Rust closure does not accept. *)
    and unfold_rust_pat_abs t =
      let
        fun split (abs as (v, ty) `|=> (body, _)) =
              (case split_distinct_pat_abs abs of
                SOME (bind as (pat, _), rest) =>
                  if direct_irrefutable_patterns [pat]
                  then SOME (bind, rest)
                  else SOME ((IVar v, ty), body)
              | NONE => NONE)
          | split _ = NONE;
        fun collect abs binds =
          (case split abs of
            SOME (bind, body) => collect body (bind :: binds)
          | NONE => (rev binds, abs));
      in collect t [] end
    and print_irrefutable_case_parts expected is_pseudo_fun (need_box, box_prcs, clone_prcs)
        some_thm vars (case_expr as {clauses = [_], ...}) =
          let
            val (binds, body) = Code_Thingol.unfold_let (ICase case_expr);
            fun print_let ((pat, ty), t) vars =
              let
                (* A let-bound tuple or datatype retains the representation of
                   its scrutinee. Its function-valued fields may use dictionary-
                   selected groups rather than the default flattened arrows. *)
                val shape = the_default (default_rust_shape ty)
                  (selected_term_rust_shape vars t);
                val expected = SOME {hol_type = ty, rust_shape = shape};
              in
                vars
                |> print_bind_typed_shape is_pseudo_fun some_thm NOBR pat ty shape
                |>> (fn p => rust_open
                    [str "let ", p, str " = ",
                    print_term_expected expected is_pseudo_fun
                      (false, box_prcs, clone_prcs) some_thm vars rust_delimited t, str ";"])
              end
            val (ps, vars') = fold_map print_let binds vars;
            val bind_pats = map (fst o fst) binds;
          in
            if direct_irrefutable_patterns bind_pats
            then SOME (ps, print_term_expected expected is_pseudo_fun
              (need_box, box_prcs, clone_prcs) some_thm vars' rust_tail body)
            else NONE
          end
      | print_irrefutable_case_parts _ _ _ _ _ _ = NONE
    and stable_match_compile is_pseudo_fun some_thm vars columns rows fallback =
      let
        fun emit_row (_, _, _, lets, body) =
          if null lets then body else rust_bare_block (lets @ [body]);
        fun first_pat (p :: _) = SOME p
          | first_pat [] = NONE;
        fun is_irrefutable_col_pat (IVar _) = true
          | is_irrefutable_col_pat _ = false;
        fun source_var_of_scrutinee row_vars scrutinee =
          let
            val scrutinee_s = Pretty.unformatted_string_of scrutinee;
            val (namemap, _) = rv_names row_vars;
          in
            get_first (fn (v, printed) =>
              if printed = scrutinee_s then SOME v else NONE) (Symtab.dest namemap)
          end;
        fun binding_let row_vars used_vars scrutinee (IVar (SOME v)) =
              if member (op =) used_vars v
              then
                let
                  val lhs = rv_lookup_var row_vars v
                  val scrutinee_s = Pretty.unformatted_string_of scrutinee
                  val rhs =
                    (* An irrefutable variable pattern can introduce an alias of an
                       already-bound owned value. If the source variable is also used
                       later in the selected row, the alias must be initialized from a
                       clone; otherwise the alias binding would move the source before
                       the later use. *)
                    (case source_var_of_scrutinee row_vars scrutinee of
                      SOME src_v =>
                        if lhs <> scrutinee_s
                          andalso src_v <> v
                          andalso member (op =) used_vars src_v
                        then clone scrutinee
                        else scrutinee
                    | NONE => scrutinee);
                in
                  if lhs = Pretty.unformatted_string_of scrutinee
                  then []
                  else [rust_open [str "let ", str lhs, str " = ", rhs, str ";"]]
                end
              else []
          | binding_let _ _ _ _ = [];
        fun row_pats (pats, _, _, _, _) = pats;
        (* Product_Type.Pair is printed with native Rust tuple syntax and therefore
           has no surviving Datatypecons node in the Thingol program.  Treat it as
           a synthetic constructor while compiling stable matches; otherwise a
           boxed pattern below a tuple (for example `(t, (k, v) # xs)`) has no
           constructor column and incorrectly falls through to the non-exhaustive
           fallback. *)
        (* Every row can contribute source binders to a shared constructor arm.
           Nested matches also retain the occupied names of their outer Box
           fields and whole-value aliases, including pending sibling columns. *)
        val namectxt = fold (fn (_, row_vars, _, _, _) =>
            fold (Name.declare o snd) (Symtab.dest (fst (rv_names row_vars))))
          rows (snd (rv_names vars));
        fun compile [] _ rows _ =
              (case rows of [] => fallback | row :: _ => emit_row row)
          | compile columns _ [] _ = fallback
          | compile ((scrutinee, _) :: rest_columns) namectxt rows depth =
              let
                val first_pats = map_filter (first_pat o #1) rows;
                val all_irrefutable =
                  not (null first_pats) andalso List.all is_irrefutable_col_pat first_pats;
                fun drop_irrefutable (pats as p :: ps, row_vars, used_vars, lets, body) =
                      (ps, row_vars, used_vars,
                        lets @ binding_let row_vars used_vars scrutinee p, body)
                  | drop_irrefutable row = row;
              in
                if all_irrefutable then
                  compile rest_columns namectxt (map drop_irrefutable rows) depth
                else
                  let
                    val constructors =
                      rows
                      |> map_filter (fn row =>
                          (case first_pat (row_pats row) of
                            SOME p => Option.map #1 (constructor_pat p)
                          | NONE => NONE))
                      |> distinct (op =);
                    fun exact_rows_for_constructor sym =
                      map_filter (fn (pats as p :: ps, row_vars, used_vars, lets, body) =>
                          (case constructor_pat p of
                            SOME (sym', dom, ts) =>
                              if sym = sym'
                              then SOME (dom, ts, ps, row_vars, used_vars, lets, body)
                              else NONE
                          | NONE => NONE)
                        | _ => NONE) rows;
                    fun irrefutable_binding_used (p, _, used_vars, _, _) =
                      (case p of
                        IVar (SOME v) => member (op =) used_vars v
                      | _ => false);
                    val irrefutable_rows =
                      map_filter (fn (pats as p :: ps, row_vars, used_vars, lets, body) =>
                          if is_irrefutable_col_pat p
                          then SOME (p, row_vars, used_vars, lets, body)
                          else NONE
                        | _ => NONE) rows;
                    val needs_whole_scrutinee =
                      exists irrefutable_binding_used irrefutable_rows;
                    val whole_name =
                      hd (Name.invent namectxt ("whole" ^ Int.toString depth) 1);
                    val arm_namectxt =
                      if needs_whole_scrutinee then Name.declare whole_name namectxt
                      else namectxt;
                    val whole_scrutinee = str whole_name;
                    val irrefutable_scrutinee =
                      if needs_whole_scrutinee then whole_scrutinee else scrutinee;
                    fun print_constructor_arm sym =
                      let
                        val exact_rows = exact_rows_for_constructor sym;
                        val (dom, ts0, _, row_vars0, _, _, _) = hd exact_rows;
                        val wildcard_fields = replicate (length dom) (IVar NONE);
                        (* Pattern-matrix specialization keeps irrefutable rows
                           in every constructor branch, in their original order.
                           Restricting the branch to exact-constructor rows makes
                           later wildcard equations unreachable. *)
                        val spec_rows =
                          map_filter (fn (pats as p :: ps, row_vars, used_vars, lets, body) =>
                              (case constructor_pat p of
                                SOME (sym', _, ts) =>
                                  if sym = sym'
                                  then SOME (ts, ps, row_vars, used_vars, lets, body)
                                  else NONE
                              | NONE =>
                                  if is_irrefutable_col_pat p
                                  then SOME (wildcard_fields, ps, row_vars, used_vars,
                                    lets @ binding_let row_vars used_vars
                                      irrefutable_scrutinee p, body)
                                  else NONE)
                            | _ => NONE) rows;
                        val boxes0 = box_table sym;
                        val boxes =
                          if length boxes0 = length dom then boxes0 else map (K false) dom;
                        val (temp_names, field_namectxt) =
                          Name.invent' ("p" ^ Int.toString depth) (length dom) arm_namectxt;
                        fun field_entries i =
                          map (fn (ts, _, row_vars, used_vars, _, _) =>
                            (nth ts i, row_vars, used_vars)) spec_rows;
                        fun used_name (IVar (SOME v), row_vars, used_vars) =
                              if member (op =) used_vars v
                              then SOME (rv_lookup_var row_vars v)
                              else NONE
                          | used_name _ = NONE;
                        fun bound_name (IVar (SOME v), row_vars, _) =
                              SOME (rv_lookup_var row_vars v)
                          | bound_name _ = NONE;
                        fun direct_field_name used_direct i need_box =
                          let
                            val entries = field_entries i;
                            val used_names = distinct (op =) (map_filter used_name entries);
                            val bound_names = map_filter bound_name entries;
                            val all_vars =
                              List.all (fn (pat, _, _) => is_irrefutable_col_pat pat) entries;
                          in
                            if not all_vars then NONE
                            else
                              (case used_names of
                                [] => SOME "_"
                              | [name] =>
                                  if need_box
                                    orelse member (op =) used_direct name
                                    orelse not (List.all (fn name' => name' = name) bound_names)
                                  then NONE
                                  else SOME name
                              | _ => NONE)
                          end;
                        fun field_decision (i, (ty, need_box, temp)) (decisions, used_direct) =
                          (case direct_field_name used_direct i need_box of
                            SOME name =>
                              ((name, NONE) :: decisions,
                                if name = "_" then used_direct else name :: used_direct)
                          | NONE =>
                              let
                                val scrutinee =
                                  if need_box
                                  then Pretty.block [str "*", str temp]
                                  else str temp;
                              in
                                ((temp, SOME (scrutinee, ty)) :: decisions, used_direct)
                              end);
                        val (field_decisions, _) =
                          fold field_decision
                            (map_index (fn (i, (ty, (need_box, temp))) =>
                              (i, (ty, need_box, temp)))
                              (ListPair.zip (dom, ListPair.zip (boxes, temp_names))))
                            ([], []);
                        val field_decisions = rev field_decisions;
                        val field_names = map #1 field_decisions;
                        val field_columns = map_filter #2 field_decisions;
                        fun kept_field_pats ts =
                          map_filter (fn (pat, (_, col)) =>
                            (case col of SOME _ => SOME pat | NONE => NONE))
                            (ListPair.zip (ts, field_decisions));
                        val specialized_rows =
                          map (fn (ts, ps, row_vars, used_vars, lets, body) =>
                            (kept_field_pats ts @ ps, row_vars, used_vars, lets, body)) spec_rows;
                        val arm_body =
                          compile (field_columns @ rest_columns)
                            field_namectxt specialized_rows (depth + 1);
                      in
                        rust_arm (constructor_pattern sym (map str field_names)) arm_body
                      end;
                    val default_rows =
                      map_filter (fn (pats as p :: ps, row_vars, used_vars, lets, body) =>
                          if is_irrefutable_col_pat p
                          then SOME (ps, row_vars, used_vars,
                            lets @ binding_let row_vars used_vars
                              irrefutable_scrutinee p, body)
                          else NONE
                        | _ => NONE) rows;
                    val default_arm =
                      if null default_rows then []
                      else
                        [rust_arm (str "_")
                          (compile rest_columns arm_namectxt default_rows (depth + 1))];
                    val fallback_arm =
                      if null default_rows
                      then [rust_arm (str "_") fallback]
                      else default_arm;
                  in
                    if null constructors then fallback
                    else
                      let
                        val match_expr =
                          rust_match scrutinee
                            (map print_constructor_arm constructors @ fallback_arm);
                      in
                        if needs_whole_scrutinee
                        then rust_bare_block
                          [rust_open [str "let ", whole_scrutinee, str " = ",
                            clone scrutinee, str ";"], match_expr]
                        else match_expr
                      end
                  end
              end;
      in
        compile columns namectxt rows 0
      end
    (** Print a case expression.  A single irrefutable clause is emitted as a
        direct binding block; the remaining cases use match-based lowering. **)
    (* Thingol removes undefined branches. An empty case is a single diverging
       expression, which also coerces to a polymorphic result or a boxed field. *)
    and print_case _ _ _ _ _ _ { clauses = [], ... } =
          str "panic!(\"empty case\")"
      | print_case expected is_pseudo_fun (need_box, box_prcs, clone_prcs) some_thm vars context (icase as { term = t, typ = _, clauses = clauses, ... }) =
          (* A recursive constructor field boxes the result of the whole case,
             including ordinary and staged matches. Keep the irrefutable binding
             body unboxed here as well, so this outer field wrapper is applied
             exactly once for every nonempty case-lowering path. *)
          let
            (* Pattern variables inherit the representation of the value being
               matched, including function groups nested below tuple/datatype
               parameters. Reconstructing them from the erased HOL type loses
               that information before the branch invokes a bound callback. *)
            val scrutinee_shape = the_default (default_rust_shape (#typ icase))
              (selected_term_rust_shape vars t);
            fun print_scrutinee () =
              print_term_expected
                (SOME {hol_type = #typ icase, rust_shape = scrutinee_shape})
                is_pseudo_fun (false, box_prcs, clone_prcs) some_thm vars rust_condition t;
            (* Branches construct the case result in the enclosing expected
               representation. Dropping it here makes newly constructed tuple
               fields fall back to flat functions, even inside an adapter whose
               result already requires the dictionary-selected unary shape. *)
            val printed_case =
          (case print_irrefutable_case_parts expected is_pseudo_fun
              (false, box_prcs, clone_prcs) some_thm vars icase of
            SOME (ps, body) => rust_bare_block (ps @ [body])
          | NONE => let
            val has_boxed_patterns = exists (pat_contains_boxed_field o fst) clauses;
            val requires_nested_box_match =
              exists (pat_requires_nested_box_match o fst) clauses;
            fun print_stable_match () =
              let
                val ty = #typ icase;
                val prepared = prepare_match_rows
                  (fn (pat, _) => rv_intro_typed_pat_shape pat ty scrutinee_shape)
                  clauses vars;
                fun row ((pat, body), vars') =
                  let
                    val used_vars = build (add_distinct_varnames body);
                  in
                    ([pat], vars', used_vars, [],
                      print_term_expected expected is_pseudo_fun
                        (false, box_prcs, clone_prcs) some_thm vars' rust_tail body)
                  end;
                val scrutinee = print_scrutinee ();
              in
                stable_match_compile is_pseudo_fun some_thm vars
                  [(scrutinee, ty)] (map row prepared)
                  (str "panic!(\"non-exhaustive match\")")
              end;
            fun print_select (pat, body) =
              let
                val used_vars = build (add_distinct_varnames body);
                val pat' = wildcard_unused_pattern used_vars pat;
                val vars' = rv_intro_typed_pat_shape pat (#typ icase) scrutinee_shape vars;
                val (p, lets) =
                  if pat_contains_boxed_field pat' then
                    (case print_shallow_box_patterns
                        is_pseudo_fun some_thm vars' [pat'] of
                      ([p], lets) => (p, lets)
                    | _ => error "Expected one shallow case pattern")
                  else
                    (print_term_pattern
                      (SOME {hol_type = #typ icase, rust_shape = scrutinee_shape})
                      is_pseudo_fun some_thm vars' NOBR pat', []);
                val printed_body =
                  print_term_expected expected is_pseudo_fun
                        (false, box_prcs, clone_prcs) some_thm vars' rust_tail body;
                val arm_body =
                  if null lets then printed_body
                  else rust_bare_block (lets @ [printed_body]);
              in
                rust_arm p arm_body
              end;
          in
            (* HOL functions may be partial (e.g. `nth [] n` has no equation), so
               the clauses need not cover every constructor; Rust requires total
               matches. Add a catch-all that panics on the undefined inputs. On a
               match that is already exhaustive this arm is unreachable — a warning
               (suppressed), not an error. *)
            if has_boxed_patterns andalso requires_nested_box_match
            then print_stable_match ()
            else
              rust_match
                (print_scrutinee ())
                (map print_select clauses
                  @ [rust_arm (str "_") (str "panic!(\"non-exhaustive match\")")])
          end)
          in if need_box then box_prcs printed_case
            else rust_block_expr context printed_case end
    (** Rebuild an existing algebraic value at a different function grouping.
        Helpers are local to this conversion and memoized by source/target shape.
        Register before descending so recursive containers generate recursive
        Rust helpers, not infinite printer expansion. Unchanged fields move
        directly; callback adapters preserve their HOL argument/result types.
        Opaque code_printing containers cannot be inspected structurally. **)
    and print_container_adapter source target is_pseudo_fun some_thm vars term =
      let
        val helpers = Unsynchronized.ref [];
        val definitions = Unsynchronized.ref [];
        val helper_names = Unsynchronized.ref (snd (rv_names vars));
        fun same_pair ((a, b), (c, d)) =
          equal_rust_shapes (a, c) andalso equal_rust_shapes (b, d);
        val depth_memo = Unsynchronized.ref [];
        fun shape_depth shape =
          (case AList.lookup pointer_eq (!depth_memo) shape of
            SOME depth => depth
          | NONE =>
              let
                val children = (case shape of
                  Rust_Var _ => []
                | Rust_Tyco (_, args) => args
                | Rust_Fn (args, result) => result :: args);
                val depth = 1 + fold (Integer.max o shape_depth) children 0;
                val _ = depth_memo := (shape, depth) :: !depth_memo;
              in depth end);
        fun shape_vars shape = itype_variables (shape_type shape);
        fun convert active from into value =
          if equal_rust_shapes (from, into) then value
          else
            let
              val key = (from, into);
              val name =
                (case AList.lookup same_pair (!helpers) key of
                  SOME name => name
                | NONE =>
                    let
                      (* An expanding non-regular recursion needs a polymorphic
                         map scheme. Reject it explicitly instead of recursively
                         specializing an unbounded family of helper types. *)
                      val _ = (case from of
                        Rust_Tyco (tyco, _) =>
                          if exists (fn (ancestor, depth) =>
                              ancestor = tyco andalso shape_depth from > depth) active then
                            error ("Rust container conversion: expanding recursive type " ^ tyco)
                          else ()
                      | _ => ());
                      val (name, names') = Name.variant "rust_convert" (!helper_names);
                      val _ = helper_names := names';
                      val _ = helpers := (key, name) :: !helpers;
                      val params = distinct (op =) (shape_vars from @ shape_vars into);
                      val generics = if null params then str ""
                        else enum "," "<" ">" (map (fn v =>
                          print_type_param_bound (v, [])) params);
                      val body = convert_body active from into;
                      val definition = rust_block
                        (rust_open [str ("fn " ^ name), generics,
                          str "(value: ", print_rust_shape from, str ") -> ",
                          print_rust_shape into]) [body];
                      val _ = definitions := definition :: !definitions;
                    in name end);
            in rust_open [str name, rust_parens [value]] end
        and convert_body active (from as Rust_Tyco (tyco, src))
            (into as Rust_Tyco (tyco', dst)) =
          if tyco <> tyco' orelse length src <> length dst then
            error "Rust container conversion changed the HOL type"
          else if tyco = "Product_Type.prod" andalso use_native_tuple then
            let
              val names = map_index (fn (i, _) => str ("field" ^ Int.toString i)) src;
              val fields = map2 (fn (a, b) => fn v => convert active a b v)
                (src ~~ dst) names;
            in rust_bare_block
              [rust_open [str "let ", rust_parens names, str " = value;"],
               rust_parens fields] end
          else
            (case (tyco_syntax tyco, lookup_datatype tyco) of
              (NONE, SOME (vs, constructors)) =>
                let
                  fun field_shapes args = map
                    (substitute_rust_shape (vs ~~ args) o default_rust_shape);
                  fun arm ((co, _), fields) =
                    let
                      val sym = Constant co;
                      val names = map_index (fn (i, _) => str ("field" ^ Int.toString i)) fields;
                      val boxes = constructor_field_boxes sym fields;
                      val source_fields = field_shapes src fields;
                      val target_fields = field_shapes dst fields;
                      val converted = map2 (fn ((a, b), boxed) => fn value =>
                        let
                          val raw = if boxed then rust_open [str "(*", value, str ")"] else value;
                          val result = convert ((tyco, shape_depth from) :: active) a b raw;
                        in if boxed then box_new result else result end)
                        ((source_fields ~~ target_fields) ~~ boxes) names;
                    in rust_arm (constructor_pattern sym names)
                      (constructor_pattern sym converted) end;
                in rust_match (str "value") (map arm constructors) end
            | _ => error ("Rust container conversion requires algebraic constructors: " ^ tyco))
          | convert_body active (from as Rust_Fn _) (into as Rust_Fn _) =
              let
                fun flatten (Rust_Fn (args, result)) =
                      let val (tail, last) = flatten result in (args @ tail, last) end
                  | flatten shape = ([], shape);
                val (source_args, source_result) = flatten from;
                val (target_args, target_result) = flatten into;
                val names = map_index (fn (i, _) => "arg" ^ Int.toString i) target_args;
                val converted = map2 (fn (a, b) => fn name =>
                    convert active b a (clone (str name)))
                  (source_args ~~ target_args) names;
                fun invoke (Rust_Fn (args, result)) value values =
                      let val (front, rest) = chop (length args) values
                      in invoke result
                        (rust_open [str "(*", value, str ")", rust_parens front]) rest end
                  | invoke _ value [] = value
                  | invoke _ _ _ = error "Rust callback conversion arity mismatch";
                val result = convert active source_result target_result
                  (invoke from (str "value") converted);
                fun closure (shape as Rust_Fn (args, ret)) names captured =
                      let
                        val (front, rest) = chop (length args) names;
                        val body = closure ret rest (captured @ front);
                        val captures = map (fn name =>
                          str ("let " ^ name ^ " = " ^ name ^ ".clone();"))
                          ("value" :: captured);
                        val lambda = rust_open
                          [str "::std::rc::Rc::new(move |",
                           enum "," "" "" (map2 (fn name => fn shape =>
                             rust_open [str (name ^ ": "), print_rust_shape shape]) front args),
                           str "| -> ", print_rust_shape ret, str " ",
                           rust_bare_block [body], str ") as ", print_rust_shape shape];
                      in rust_bare_block (captures @ [lambda]) end
                  | closure _ [] _ = result
                  | closure _ _ _ = error "Rust callback conversion result mismatch";
              in closure into names [] end
          | convert_body _ _ _ = error "Rust container conversion has incompatible shapes";
        val input = print_term_raw
          (SOME {hol_type = shape_type source, rust_shape = source})
          is_pseudo_fun (false, box_new, clone) some_thm vars rust_delimited term;
        val result = convert [] source target input;
      in rust_bare_block (rev (!definitions) @ [result]) end
    (** Adapt the backend's default flat function value to a contextual parameter
        grouping.  One invocation builds the outer group and an ordinary flat
        lambda for all remaining arguments.  That inner lambda is printed with
        the target result shape, so print_term_expected recursively inserts the
        next adapter when the target contains further groups.  Reusing the normal
        lambda printer at every level preserves its capture cloning, return-type
        annotation and Rc unsizing rules. **)
    and print_function_adapter (target_shape as Rust_Fn (outer_shapes, inner_shape))
        is_pseudo_fun some_thm vars t =
      let
        val target_ty = shape_type target_shape;
        val (inst_args, inst_ret) = fun_typs target_ty;
        val outer_arity = length outer_shapes;
        val names =
          Name.invent (rv_names vars |> snd) "boundary_arg" (length inst_args)
          |> map SOME;
        val args = map IVar names;
        val (outer_names, inner_names) = chop outer_arity names;
        val (outer_tys, inner_tys) = chop outer_arity inst_args;
        val full_app = Library.foldl (op `$) (t, args);
        val inner_ty = shape_type inner_shape;
        val inner_lambda =
          (ListPair.zip (inner_names, inner_tys)) `|==> (full_app, inst_ret);
        val outer_lambda =
          (ListPair.zip (outer_names, outer_tys)) `|==> (inner_lambda, inner_ty);
        val inner_expected =
          SOME {hol_type = inner_ty, rust_shape = inner_shape};
        (* A syntactic abstraction can choose its parameter representation at
           creation. Print its own binders using the contextual shapes instead
           of passing a differently shaped tuple through an eta wrapper into a
           separately printed flat callback. Existing function values still need
           the ordinary wrapper to preserve their established representation. *)
        fun has_outer_binders 0 _ = true
          | has_outer_binders n (_ `|=> (body, _)) =
              has_outer_binders (n - 1) body
          | has_outer_binders _ _ = false;
        val adapted_lambda =
          if has_outer_binders outer_arity t then t else outer_lambda;
        val closure =
          print_lambda_gen_limit_expected inner_expected (SOME outer_shapes)
            false (SOME outer_arity)
            is_pseudo_fun some_thm vars adapted_lambda;
      in
        rust_open [str "((", closure, str ") as ",
          print_rust_shape target_shape, str ")"]
      end
      | print_function_adapter _ _ _ _ _ =
          error "Rust function adapter requires a function target shape"
    (** Print a `move` closure with explicit capture-by-clone.
        For each outer variable v that occurs free in the body 
        we emit `let v_cap = v.clone();` before the closure
        and rewrite the in-body occurrences to v_cap.
        Closure parameter names (collected via add_varnames on each bind
        pattern) are excluded from the capture set. **)
    and print_lambda_parts_gen eta_tail is_pseudo_fun some_thm vars t =
      print_lambda_parts_limit NONE NONE eta_tail NONE
        is_pseudo_fun some_thm vars t
    and print_lambda_parts_limit body_expected bind_shapes eta_tail bind_limit
        is_pseudo_fun some_thm vars t =
      let
        val (binds0, body0) =
          (case bind_limit of
            NONE => unfold_rust_pat_abs t
          | SOME limit =>
              let
                fun take_abs 0 body = ([], body)
                  | take_abs n ((v, ty) `|=> (body, _)) =
                      take_abs (n - 1) body
                      |>> (fn binds => (IVar v, ty) :: binds)
                  | take_abs _ body = ([], body);
                val limited as (binds, _) = take_abs limit t;
              in
                if length binds = limit then limited
                else unfold_rust_pat_abs t
              end);
        fun apply_eta_args body [] = body
          | apply_eta_args (ICase {term, typ, clauses, ...}) args =
              (* When the hidden tail of a function value is produced through a
                 case/if expression, distribute the eta arguments into each
                 branch.  The control-flow expression then returns the final
                 result type directly; its branches do not need to agree on a
                 concrete anonymous closure type before coercion to
                 `Rc<dyn Fn(..)>`. *)
              ICase {
                term = term,
                typ = typ,
                clauses = map (fn (pat, body) => (pat, apply_eta_args body args)) clauses,
                primitive = IVar NONE
              }
          | apply_eta_args body args = Library.foldl (op `$) (body, args)
        val (binds, t') =
          if not eta_tail then (binds0, body0)
          else (case term_type vars t of
            SOME ty =>
              let
                val (arg_tys, _) = fun_typs ty
                val missing_tys = drop (length binds0) arg_tys
              in
                if null missing_tys then (binds0, body0)
                else
                  let
                    (* Eta arguments are Thingol variables before Rust renaming.
                       Reserve explicit pattern binders and the free source names
                       so introduction cannot overwrite an existing variable key. *)
                    val eta_namectxt = snd (rv_names vars)
                      |> fold Name.declare (Symtab.keys (fst (rv_names vars)))
                      |> fold (fn term => fold Name.declare (rev (add_distinct_varnames term [])))
                        (body0 :: map fst binds0)
                    val names =
                      Name.invent eta_namectxt "eta_arg" (length missing_tys)
                    val eta_terms = map (IVar o SOME) names
                    (* Function values are erased to one uncurried `Rc<dyn Fn(..)>`
                       whose parameter list is derived from the full HOL function
                       type.  A lambda may expose only the first binder
                       syntactically and return the rest through control flow, e.g.
                       `%x. if c then (%y. ...) else (%y. ...)`.  Add the missing
                       type-level binders to this Rust closure and apply the
                       original body to them, so the closure arity matches the
                       already-printed `Fn(A, B) -> C` trait object type. *)
                    val eta_binds = ListPair.zip (eta_terms, missing_tys)
                    val body = apply_eta_args body0 eta_terms
                  in (binds0 @ eta_binds, body) end
              end
          | NONE => (binds0, body0));
        val (outer_namemap, outer_namectxt) = rv_names vars;
        val pat_vars = fold (add_distinct_varnames o fst) binds [];
        val body_free = add_distinct_varnames t' [];
        val captured_vars =
          filter (fn v =>
            Symtab.defined outer_namemap v
            andalso not (member (op =) pat_vars v)) body_free;
        val (cap_names, outer_namectxt') =
          fold_map Name.variant (map (fn v => v ^ "_cap") captured_vars) outer_namectxt;
        val outer_namemap' =
          fold2 (curry Symtab.update) captured_vars cap_names outer_namemap;
        val cap_tys =
          fold (fn v =>
            case Symtab.lookup (rv_types vars) v of
              SOME info => Symtab.update (v, info)
            | NONE => I) captured_vars (rv_types vars);
        val vars_capped = ((outer_namemap', outer_namectxt'), cap_tys);
        val effective_bind_shapes =
          (case bind_shapes of
            SOME shapes =>
              if length shapes = length binds
              then shapes else map (default_rust_shape o snd) binds
          | NONE => map (default_rust_shape o snd) binds);
        val (ps, vars') =
          fold_map (fn ((pat, ty), shape) =>
            print_bind_typed_shape is_pseudo_fun some_thm BR pat ty shape)
            (ListPair.zip (binds, effective_bind_shapes)) vars_capped;
        (* A representation adapter may change not only how adjacent arrows are
           grouped, but also the representation of a function-valued parameter.
           Print those boundary binders from their target Rust shapes so a wrapper
           over `A = X => Y` accepts the recursively unary instance type selected
           by A's dictionary, rather than reintroducing the flat itype spelling. *)
        val typs =
          map print_rust_shape effective_bind_shapes;
        val params =
          commas_append
            (map (fn (p1, p2) => Pretty.block [p1, str ": ", p2])
              (ListPair.zip (ps, typs)))
        (* A complete ordinary closure has the return annotation below. Carry
           that same representation into its body even when no outer adapter
           supplied an expectation. Immediate-callee closures keep inference. *)
        val effective_body_expected =
          (case body_expected of
            SOME _ => body_expected
          | NONE => if eta_tail then
              Option.map (fn ty =>
                let val result = #2 (fun_typs ty)
                in {hol_type = result, rust_shape = default_rust_shape result} end)
                (term_type vars t)
            else NONE);
        val closure_body =
          print_term_expected effective_body_expected is_pseudo_fun (false, box_new, clone)
            some_thm vars' rust_tail t'
        (* A complete HOL function value is immediately erased to a
           `Rc<dyn Fn(..) -> T>` trait object.  State the same `T` on the Rust
           closure itself: a partial source match may lower to a body containing
           only `panic!`, whose inferred Output would otherwise remain the never
           type `!` and fail the trait-object coercion.  Immediate-callee closures
           (`eta_tail = false`) deliberately keep inference local to their call. *)
        val closure_return_type =
          if not eta_tail then NONE
          else
            Option.map (fn ty => print_typ NOBR (#2 (fun_typs ty)))
              (term_type vars t)
        (* Wrap in Rc::new so the closure value has the cloneable trait-object
           type Rc<dyn Fn(..)>. The unsizing coercion Rc<{anon}> -> Rc<dyn Fn>
           happens at the enclosing coercion site (function return, constructor
           argument, typed let); the return annotation above fixes only the
           closure's Output and does not replace that enclosing coercion. *)
        val closure_pretty = rust_closure params closure_return_type closure_body
      in
        (
          map2
            (fn v => fn vcap =>
              str ("let " ^ vcap ^ " = " ^ (rv_lookup_var vars v) ^ ".clone();"))
            captured_vars cap_names,
          closure_pretty
        )
      end
    and print_lambda_gen eta_tail is_pseudo_fun some_thm vars t =
      print_lambda_gen_limit eta_tail NONE is_pseudo_fun some_thm vars t
    and print_lambda_gen_limit eta_tail bind_limit is_pseudo_fun some_thm vars t =
      print_lambda_gen_limit_expected NONE NONE eta_tail bind_limit
        is_pseudo_fun some_thm vars t
    and print_lambda_gen_limit_expected body_expected bind_shapes eta_tail bind_limit
        is_pseudo_fun some_thm vars t =
      let
        val (cap_lets, closure_pretty) =
          print_lambda_parts_limit body_expected bind_shapes eta_tail bind_limit
            is_pseudo_fun some_thm vars t
        val closure_expr =
          if null cap_lets
          then closure_pretty
          else rust_bare_block (cap_lets @ [closure_pretty])
        (* A HOL abstraction emitted as a function VALUE uses the erased
           `Rc<dyn Fn(..)>` representation, including inside a tuple or one branch
           of a conditional.  Those expression positions do not always provide an
           enclosing expected type: without an explicit unsizing coercion Rust
           fixes `Rc::new(move |..| ..)` to `Rc<{anonymous closure}>`, so another
           branch containing an existing `Rc<dyn Fn(..)>` cannot unify with it.
           Cast the completed capture block to the abstraction's full HOL function
           type, keeping all branches on the same trait-object representation.

           An abstraction emitted as the IMMEDIATE callee of an application uses
           `eta_tail = false`: only its syntactic binders belong to that call, and
           the application printer supplies any remaining arguments separately.
           It must therefore retain the concrete closure type here rather than be
           coerced to the full type-level arrow chain. *)
        val coerced_closure =
          if not eta_tail then closure_expr
          else
            (case term_type vars t of
              SOME ty => rust_open
                [str "((", closure_expr, str ") as ", print_typ NOBR ty, str ")"]
            | NONE => closure_expr)
      in
        coerced_closure
      end
    and print_lambda_parts is_pseudo_fun some_thm vars t =
      print_lambda_parts_gen true is_pseudo_fun some_thm vars t
    and print_lambda is_pseudo_fun some_thm vars t =
      print_lambda_gen true is_pseudo_fun some_thm vars t;
    (** Print a Rust enum declaration with #[derive(Clone)].
        Each constructor becomes an enum variant. **)
    fun print_datatype_decl definer (tyco, (vs, cos)) =
      let
        (* Phantom params of this datatype get a PhantomData<Ti> marker field in
           EVERY variant so the generic is used (Rust E0392). The table keeps this
           in lockstep with the markers emitted at construction/pattern sites. *)
        val phantoms = phantom_table (Type_Constructor tyco)
        val phantom_fields =
          map (fn v => str ("PhantomData<" ^ to_upper v ^ ">")) phantoms
        fun print_co ((co, _), []) =
              if null phantoms then str (deresolve_const co)
              else Pretty.block [
                str (deresolve_const co),
                str " ",
                rust_parens phantom_fields
              ]
          | print_co ((co, _), tys) =
            let
              (* Per-field Box<> from the precomputed table (one bool per field of
                 this constructor); falls back to no boxing on a length mismatch. *)
              val boxes = box_table (Constant co)
              val boxes' = if length boxes = length tys then boxes else map (K false) tys
              fun print_field (ty, needbox) =
                (if needbox then box else I) (print_typ (INFX (2, X)) ty)
              val data_fields = map print_field (ListPair.zip (tys, boxes'))
            in
              Pretty.block [
                str (deresolve_const co),
                str " ",
                rust_parens (data_fields @ phantom_fields)
              ]
            end;
      in
        Pretty.chunks [
          str "#[derive(Clone)]",
          rust_block
            (Pretty.block [
              str definer,
              Pretty.brk 1,
              print_tyco_expr (Type_Constructor tyco, map ITyVar vs)])
            (comma_lines (map print_co cos))
        ]
      end;
    (** Print a function definition.
        Emits an fn signature with generics, trait bounds, and either a direct
        body/binding, single-arm match, or multi-arm match body.
        impl_method: when SOME method_name, the function is emitted as a trait
        method inside an `impl` block (no `pub`, no generics, no where-clause —
        those live on the impl header) named method_name; when NONE it is a
        normal top-level `pub fn`. **)
    fun print_def is_pseudo_fun definer impl_method
          (Function (const, (vs_ty as (vs, ty), eqs))) =
          let
            val is_impl = is_some impl_method
            (* A class result retains the arrows written outside Self, even
               after a function instance replaces Self by its own arrows.
               Instantiate that declaration as a shape before printing the
               impl result. The same expectation reaches constructor bodies,
               so a result-only constructor such as None gets matching type
               arguments below enclosing containers. *)
            val method_result_expected =
              if not is_impl then NONE
              else
                (case inst_method_info (Constant const) of
                  SOME (_, cp) =>
                    (case classparam_decl cp of
                      SOME (_, self_var, mty) =>
                        (case match_class_self self_var mty ty of
                          SOME self_ty =>
                            let
                              val arity = arrow_arity mty;
                              val result_ty = drop_fun_type arity ty;
                              val shape = instantiate_rust_shape
                                [(self_var, default_rust_shape self_ty)]
                                (drop_fun_type arity mty) result_ty;
                            in
                              SOME {hol_type = result_ty, rust_shape = shape}
                            end
                        | NONE => NONE)
                    | NONE => NONE)
                | NONE => NONE);
            fun to_tuple l prt = if (length l >= 2) then Pretty.block ([str "(", prt, str ")"]) else prt;
            (** Compute generic parameters <A, B> and where-clause trait bounds
                from the type variables and sort constraints. **)
            fun print_generics_and_traits vs ty =
              let
                val generic_params = map to_upper (itype_variables ty)
                fun print_traits vs generic_params = 
                  let
                    val vl = map to_upper (map fst vs)
                    val other_traits =
                      map_filter
                      (fn s =>
                        if List.exists (fn s' => (s' = s)) vl
                        then NONE
                        else SOME (str (s^" : Clone + 'static")))
                      generic_params
                  in
                     map print_type_param_bound vs @ other_traits
                  end
              in
                pair
                (if List.null generic_params
                then []
                else [Pretty.brk 1, enum "," "<" ">" (map str generic_params)])
                (if List.null generic_params
                then []
                else print_traits vs generic_params)
              end;
            (* impl methods carry no generics/where-clause of their own; the bounds
               live on the surrounding impl header (printed by the Inst stmt). *)
            val compound_bounds =
              if is_impl then [] else map print_compound_bound (function_predicates (Constant const));
            val (generics, trait_bounds) =
              if is_impl then ([], [])
              else apsnd (fn bounds => bounds @ compound_bounds) (print_generics_and_traits vs ty);
            (** Prepare one equation for standalone printing. The input is a
                Thingol equation; the result contains its patterns, body, theorem
                metadata and a typed Rust variable context shared by arm/direct
                body printers. **)
            fun prepare_eqn ((ts, t), (some_thm, _)) =
              let
                val param_tys = take (length ts)
                  (extract_typ (fn _ => fn raw_ty => raw_ty) ty);
                val vars =
                  (reserved, Symtab.empty)
                  |> rv_intro_base_names_for (is_none o const_syntax)
                      deresolve (t :: ts)
                  |> rv_intro_typed_pats (ListPair.zip (ts, param_tys));
              in (ts, t, some_thm, vars) end;
            (** Print one function equation as a Rust match arm. The input carries
                Thingol patterns/body and optional theorem metadata; the result is
                the complete `pattern => body` arm. **)
            fun print_eqn result_expected eq =
              let
                val (ts, t, some_thm, vars) = prepare_eqn eq;
                val used_vars = build (add_distinct_varnames t)
                val ts' = map (wildcard_unused_pattern used_vars) ts
                val print_pattern_term = (print_term_pattern NONE is_pseudo_fun some_thm vars NOBR)
                val print_expr_term = (print_term_expected result_expected is_pseudo_fun
                      (false, box_new, clone) some_thm vars rust_tail)
                val (printed_patterns, lets) =
                  if exists pat_contains_boxed_field ts' then
                    print_shallow_box_patterns is_pseudo_fun some_thm vars ts'
                  else (map print_pattern_term ts', []);
                val printed_body = print_expr_term t;
                val arm_body =
                  if null lets then printed_body
                  else rust_bare_block (lets @ [printed_body]);
              in rust_arm
                (to_tuple ts' (Pretty.block (commas_append printed_patterns)))
                arm_body
              end;
            fun print_eqn_body result_expected eq =
              let
                val (_, t, some_thm, vars) = prepare_eqn eq;
              in
                (case t of
                  _ `|=> _ =>
                    let
                      fun contextual () = [print_term_expected result_expected is_pseudo_fun
                        (false, box_new, clone) some_thm vars rust_tail t];
                    in
                      (case (result_expected, term_type vars t) of
                        (SOME {rust_shape, ...}, SOME ty) =>
                          if equal_rust_shapes (rust_shape, default_rust_shape ty) then
                            let val (captures, closure) =
                              print_lambda_parts is_pseudo_fun some_thm vars t
                            in captures @ [closure] end
                          else contextual ()
                      | _ => contextual ())
                    end
                | ICase case_expr =>
                    let
                      fun default () = [print_term_expected result_expected is_pseudo_fun
                        (false, box_new, clone) some_thm vars rust_tail t];
                      fun print_case_body () =
                        (case print_irrefutable_case_parts result_expected is_pseudo_fun
                            (false, box_new, clone) some_thm vars case_expr of
                          SOME (ps, body) => ps @ [body]
                        | NONE => default ())
                    in
                      (case Code_Thingol.unfold_const_app (#primitive case_expr) of
                        SOME ({sym = Constant const, ...}, _) =>
                          if is_none (const_syntax const) then print_case_body () else default ()
                      | _ => print_case_body ())
                    end
                | _ => [print_term_expected result_expected is_pseudo_fun
                    (false, box_new, clone) some_thm vars rust_tail t])
              end;
            (** Print the function signature and body:
                generates dummy parameter names, type annotations, return type,
                and dispatches to direct expr / single match / multi match body. **)
            fun print_eqns prolog (vs_ty as (vs, ty)) is_pseudo eqs =
              let
                val vars0 = reserved
                  |> intro_base_names_for (is_none o const_syntax)
                      deresolve (map (snd o fst) eqs)
                fun eq_patterns_for_param_names ((ts, t), _) =
                  let val used_vars = build (add_distinct_varnames t)
                  in map (wildcard_unused_pattern used_vars) ts end
                val dummy_param_names =
                  (aux_params vars0 o map eq_patterns_for_param_names) eqs;
                val dummy_parms = map str dummy_param_names;
                (* Stable matching lowers one source pattern tuple into nested
                   Rust matches.  Reserve the signature parameter names in every
                   row context before introducing constructor-field binders;
                   otherwise a field such as `x1` may shadow the still-pending
                   parameter `x1`, and the next nested match observes the field's
                   type instead of the original argument's datatype. *)
                val vars0_with_params = intro_vars dummy_param_names vars0;
                val vars = (vars0_with_params, Symtab.empty);
                val typs = extract_typ print_typ ty
                val param_typs = List.take (typs, (List.length dummy_parms))
                val raw_ret_ty =
                  drop_fun_type (List.length dummy_parms) ty;
                val ret_shape =
                  (case method_result_expected of
                    SOME {rust_shape, ...} => rust_shape
                  | NONE =>
                      (case function_result_rust_shape [] (Constant const) of
                        SOME shape =>
                          if equal_shape_types (shape_type shape, raw_ret_ty)
                          then shape else default_rust_shape raw_ret_ty
                      | NONE => default_rust_shape raw_ret_ty));
                (* A function body's stable source shape is part of its Rust item
                   boundary.  Printing that shape on the signature lets a
                   dictionary-selected value remain nested even when it is wrapped
                   in a result constructor such as `Set`; ordinary definitions
                   still obtain exactly the default flat shape.  Call sites query
                   the same function_result_rust_shape helper, so the choice is not
                   local to this declaration. *)
                val ret_typ = print_rust_shape ret_shape
                (* Every body path returns the representation printed on this
                   signature, including fallback layouts chosen for cases or
                   equations with different source shapes. *)
                val result_expected = SOME {hol_type = raw_ret_ty, rust_shape = ret_shape}
                val dummy_parms_with_typs = ListPair.zip (dummy_parms, param_typs)
                  |> map (fn (prt1, prt2) => Pretty.block ([prt1, str ": ", prt2]))
                fun eq_requires_nested_box_match ((ts, _), _) =
                  exists pat_requires_nested_box_match ts;
                fun print_stable_eqns eqs =
                  let
                    val raw_typs = extract_typ (fn _ => fn ty => ty) ty;
                    val param_raw_typs = List.take (raw_typs, List.length dummy_parms);
                    val columns = ListPair.zip (dummy_parms, param_raw_typs);
                    val prepared = prepare_match_rows
                      (fn ((ts, t), _) =>
                        rv_intro_base_names_for (is_none o const_syntax)
                          deresolve (t :: ts)
                        #> rv_intro_typed_pats
                          (ListPair.zip (ts, take (length ts) raw_typs)))
                      eqs (vars0_with_params, Symtab.empty);
                    fun row (((ts, t), (some_thm, _)), vars) =
                      let
                        val used_vars = build (add_distinct_varnames t);
                      in
                        (ts, vars, used_vars, [],
                          print_term_expected result_expected is_pseudo_fun
                            (false, box_new, clone) some_thm vars rust_tail t)
                      end;
                  in
                    stable_match_compile is_pseudo_fun NONE vars
                      columns (map row prepared)
                      (str "panic!(\"non-exhaustive match\")")
                  end;
                (** Keep the complete source parameter tuple in the outer Rust
                    match and defer only constructor patterns below Box fields.
                    Rows with the same Box frontier share one outer arm and become
                    arms of its residual match.  A later disjoint frontier remains
                    an outer arm; an unused catch-all becomes the residual default.
                    More involved overlaps retain the established general matcher. **)
                fun print_box_frontier_eqns eqs =
                  let
                    val raw_typs = extract_typ (fn _ => fn ty => ty) ty;
                    (* The outer match consumes the complete parameter tuple,
                       so its patterns may reuse signature names. Rows that later
                       share a Box frontier still need distinct source bindings. *)
                    val prepared = prepare_match_rows
                      (fn ((ts, t), _) =>
                        rv_intro_base_names_for (is_none o const_syntax)
                          deresolve (t :: ts)
                        #> rv_intro_typed_pats
                          (ListPair.zip (ts, take (length ts) raw_typs)))
                      eqs (vars0, Symtab.empty);
                    fun row_info (((ts, t), (some_thm, _)), row_vars) =
                      let
                        val param_tys = take (length ts) raw_typs;
                        val used_vars = build (add_distinct_varnames t);
                        val ts' = map (wildcard_unused_pattern used_vars) ts;
                        val (surface_pats, lets, residuals, row_vars') =
                          print_box_frontier_patterns is_pseudo_fun some_thm row_vars
                            (ListPair.zip (ts', param_tys));
                      in
                        (ts', surface_pats, lets, residuals, row_vars', used_vars,
                          print_term_expected result_expected is_pseudo_fun
                            (false, box_new, clone) some_thm row_vars rust_tail t)
                      end;
                    val infos = map row_info prepared;
                    val indexed_infos = map_index I infos;
                    fun same_frontier_pat need_box pat1 pat2 =
                      if need_box then true
                      else
                        (case (pat1, pat2) of
                          (IVar _, IVar _) => true
                        | _ =>
                            (case (constructor_pat pat1, constructor_pat pat2) of
                              (SOME (sym1, _, ts1), SOME (sym2, _, ts2)) =>
                                if sym1 <> sym2 orelse length ts1 <> length ts2 then false
                                else
                                  let val boxes = constructor_field_boxes sym1 ts1
                                  in ListPair.allEq
                                    (fn ((p1, p2), boxed) =>
                                      same_frontier_pat boxed p1 p2)
                                    (ListPair.zip (ts1, ts2), boxes)
                                  end
                            | _ => false));
                    fun disjoint_frontier_pat need_box pat1 pat2 =
                      if need_box then false
                      else
                        (case (constructor_pat pat1, constructor_pat pat2) of
                          (SOME (sym1, _, ts1), SOME (sym2, _, ts2)) =>
                            if sym1 <> sym2 then true
                            else
                              let val boxes = constructor_field_boxes sym1 ts1
                              in exists
                                (fn ((p1, p2), boxed) =>
                                  disjoint_frontier_pat boxed p1 p2)
                                (ListPair.zip (ListPair.zip (ts1, ts2), boxes))
                              end
                        | _ => false);
                    fun pats_of (ts, _, _, _, _, _, _) = ts;
                    fun residuals_of (_, _, _, residuals, _, _, _) = residuals;
                    fun same_frontier info1 info2 =
                      ListPair.allEq (fn (pat1, pat2) =>
                        same_frontier_pat false pat1 pat2)
                        (pats_of info1, pats_of info2);
                    fun disjoint_frontier info1 info2 =
                      exists (fn (pat1, pat2) =>
                        disjoint_frontier_pat false pat1 pat2)
                        (ListPair.zip (pats_of info1, pats_of info2));
                    fun is_unused_wildcard (IVar NONE) = true
                      | is_unused_wildcard _ = false;
                    fun is_unused_catch_all (ts, _, _, _, _, _, _) =
                      List.all is_unused_wildcard ts;
                    fun is_representative (i, info) =
                      not (exists (fn (j, earlier) =>
                        j < i andalso same_frontier earlier info) indexed_infos);
                    val representatives = filter is_representative indexed_infos;
                    fun used_only_in_residuals
                        (_, _, _, residuals, _, used_vars, _) =
                      let
                        val residual_vars =
                          fold (add_distinct_varnames o #2) residuals [];
                      in List.all (fn v => member (op =) residual_vars v) used_vars end;
                    fun residual_rows (rep_i, rep_info) =
                      let
                        val rep_residuals = residuals_of rep_info;
                        val residual_count = length rep_residuals;
                        fun row_for is_rep
                            (info as (_, _, lets, residuals, row_vars, used_vars, body)) =
                          if length residuals = residual_count
                              andalso (is_rep orelse used_only_in_residuals info)
                          then
                            SOME
                              (if null residuals
                               then (replicate residual_count (IVar NONE),
                                 row_vars, used_vars, lets, body)
                               else (map #2 residuals, row_vars, used_vars, lets, body))
                          else NONE;
                        fun scan [] rows = SOME (rev rows)
                          | scan ((i, info) :: rest) rows =
                              if i < rep_i then scan rest rows
                              else if same_frontier rep_info info then
                                (case row_for (i = rep_i) info of
                                  NONE => NONE
                                | SOME row =>
                                    if null (residuals_of info)
                                    then SOME (rev (row :: rows))
                                    else scan rest (row :: rows))
                              else if disjoint_frontier rep_info info then
                                scan rest rows
                              else if is_unused_catch_all info then
                                let
                                  val (_, _, _, _, row_vars, used_vars, body) = info;
                                  val row = (replicate residual_count (IVar NONE),
                                    row_vars, used_vars, [], body);
                                in SOME (rev (row :: rows)) end
                              else NONE;
                      in scan indexed_infos [] end;
                    fun representative_supported indexed =
                      null (residuals_of (#2 indexed))
                        orelse is_some (residual_rows indexed);
                    val supported = List.all representative_supported representatives;
                    val has_residual = exists (not o null o residuals_of) infos;
                    val non_exhaustive = str "panic!(\"non-exhaustive match\")";
                    val frontier_scrutinee =
                      to_tuple dummy_parms ((Pretty.block o commas) dummy_parms);
                    fun emit_body lets body =
                      if null lets then body else rust_bare_block (lets @ [body]);
                    fun print_arm (indexed as (i,
                        info as (_, surface_pats, lets, residuals, row_vars, _, body))) =
                      let
                        val outer_pat =
                          to_tuple surface_pats
                            (Pretty.block (commas_append surface_pats));
                        val arm_body =
                          if null residuals then emit_body lets body
                          else
                            let
                              val residual_columns = map #1 residuals;
                              val rows = the (residual_rows indexed);
                            in
                              stable_match_compile is_pseudo_fun NONE row_vars
                                residual_columns rows non_exhaustive
                            end;
                      in rust_arm outer_pat arm_body end;
                  in
                    if supported andalso has_residual
                    then SOME (rust_match frontier_scrutinee
                      (map print_arm representatives
                        @ [rust_arm (str "_") non_exhaustive]))
                    else NONE
                  end;
                val sig_head =
                  Pretty.block [
                    prolog,
                    Pretty.brk_indent 1 2,
                    enum "," "(" ")" dummy_parms_with_typs,
                    str " -> ",
                    ret_typ
                  ]
                val scrutinee = to_tuple dummy_parms ((Pretty.block o commas) dummy_parms)
                fun print_irrefutable_eqn (eq as ((ts, t), _)) =
                  let
                    val (_, _, some_thm, vars) = prepare_eqn eq;
                    val used_vars = build (add_distinct_varnames t);
                    val ts' = map (wildcard_unused_pattern used_vars) ts;
                    (* Consume all signature arguments before any source pattern
                       binder enters scope. A sequence of lets could shadow a later
                       parameter with an earlier constructor field of the same name. *)
                    val bindings =
                      if forall (fn IVar _ => true | _ => false) ts' then []
                      else
                        let
                          val pats = map
                            (print_term_pattern NONE is_pseudo_fun some_thm vars NOBR) ts';
                        in [rust_open [str "let ",
                          to_tuple pats (Pretty.block (commas_append pats)),
                          str " = ", scrutinee, str ";"]] end;
                  in Pretty.chunks (bindings @ print_eqn_body result_expected eq) end;
                val body =
                  (case eqs
                    of [eq as ((ts, _), _)] =>
                        if direct_irrefutable_patterns ts
                        then print_irrefutable_eqn eq
                        else if eq_requires_nested_box_match eq
                        then
                          (case print_box_frontier_eqns [eq] of
                            SOME body => body
                          | NONE => print_stable_eqns [eq])
                        else rust_match scrutinee
                          [print_eqn result_expected eq,
                           rust_arm (str "_") (str "panic!(\"non-exhaustive match\")")]
                     | _ =>
                        (* catch-all: HOL functions may be partial, but Rust matches
                           must be total (e.g. `nth [] n` has no clause). *)
                        if exists eq_requires_nested_box_match eqs
                        then
                          (case print_box_frontier_eqns eqs of
                            SOME body => body
                          | NONE => print_stable_eqns eqs)
                        else
                          rust_match scrutinee
                            (map (print_eqn result_expected) eqs
                              @ [rust_arm (str "_") (str "panic!(\"non-exhaustive match\")")]))
              in
                mark_compound_bounds compound_bounds (rust_fn sig_head trait_bounds [body])
              end;
            val prolog =
              case impl_method
               of NONE =>
                    Pretty.block ([str ("pub "^definer), Pretty.brk 1,
                      (str o deresolve_const) const] @ generics)
                | SOME method_name => Pretty.block [str definer, Pretty.brk 1, str method_name]
          in print_eqns prolog vs_ty (is_pseudo_fun (Constant const)) eqs end;
    (** Render one reconstructed `impl Trait for Type { .. }` block.
        Factored out of the Inst printer so InstGroup can emit several impls in a
        single statement slot (see the InstGroup datatype comment). **)
    fun print_inst_impl ((class, tyco), (vs, methods)) =
          let
            (** "impl<A : Clone + Bound, ..> Class for Tyco<A, ..>" header. **)
            val header = Pretty.block [
              str "impl",
              if null vs then str "" else Pretty.brk 1,
              print_impl_generics vs,
              Pretty.brk_indent 1 2,
              str (class_name class),
              str " for",
              Pretty.brk_indent 1 2,
              print_tyco_expr (Type_Constructor tyco, map (ITyVar o fst) vs)
            ]
            (* Instance signatures replace the class variable by this impl's
               concrete Self type. Keep repeated declaration arguments shared;
               a fresh memo for each substitution fixes both the variable and
               its replacement without mixing different method queries. *)
            fun subst_self_type self_var self_ty root =
              let
                val memo = Unsynchronized.ref Symtab.empty;
                fun substitute (ITyVar v) =
                      if v = self_var then self_ty else ITyVar v
                  | substitute (ty as (tyco `%% tys)) =
                      (case AList.lookup pointer_eq
                          (the_default [] (Symtab.lookup (!memo) tyco)) ty of
                        SOME result => result
                      | NONE =>
                          let
                            val result = tyco `%% map substitute tys;
                            val _ = memo :=
                              Symtab.map_default (tyco, []) (cons (ty, result)) (!memo);
                          in result end);
              in substitute root end;
            fun method_type classparam =
              (case lookup_class_methods class of
                SOME (self_var, cps) =>
                  Option.map (fn mty =>
                    let
                      val self_ty = tyco `%% map (ITyVar o fst) vs;
                    in (subst_self_type self_var self_ty mty, arrow_arity mty) end)
                    (AList.lookup (op =) cps classparam)
              | NONE => NONE);
            (** Fetch and eta-normalize the implementing constant's equations
                from the (untouched) program, so its body can be inlined as the
                trait method.
                The trait declares this method from the class parameter type, with
                the class variable substituted by the instance Self type.  That
                distinction matters for instances at HOL `fun`: a class value
                method such as `unit_pt :: 'a` returns `Self`, and if `Self` is a
                function value it must print as one Rust return type
                `Rc<dyn Fn(..)>`, not as extra method parameters.  Eta-expansion is
                therefore bounded by the class parameter's declared arity, while
                the instantiated class-parameter type supplies the Rust signature. **)
            fun normalize_method_eq mty target ((ts, t), some_thm) =
              let
                val delta = target - length ts;
              in
                if delta > 0 then
                  let
                    val names = Name.make_context (fold add_distinct_varnames (t :: ts) []);
                    val newvars = map (IVar o SOME) (Name.invent names "eta_arg" delta);
                  in
                    ((ts @ newvars,
                      fold (fn v => fn body => body `$ v) newvars t), some_thm)
                  end
                else if delta < 0 then
                  let
                    val extra = ~delta;
                    val (method_ts, value_ts) = chop target ts;
                    val (arg_tys, ret_ty) = fun_typs mty;
                    val value_tys = take extra (drop target arg_tys);
                    fun varname (IVar v) = SOME v
                      | varname _ = NONE;
                    val value_vars = map_filter varname value_ts;
                    (* Pointwise equations for a function-type instance expose
                       the function domain as trailing LHS variables, although
                       the class method returns that entire function as Self.
                       Fold those variables back into a lambda so only the class
                       parameter's own arguments remain Rust method parameters.
                       A non-variable trailing pattern would require a match
                       inside the returned closure. *)
                  in
                    if length value_vars = extra
                    then ((method_ts,
                      (ListPair.zip (value_vars, value_tys)) `|==> (t, ret_ty)),
                      some_thm)
                    else error "Cannot normalize a Rust instance equation with a trailing pattern"
                  end
                else ((ts, t), some_thm)
              end;
            (* Different methods of one instance may use alpha-equivalent
               typeschemes with different variable names. In particular, a
               method without code equations can name the constructor arguments
               in the reverse order to executable methods. The impl header
               fixes one naming, so all typed payloads in an inlined method
               must follow the substitution used for its signature, including
               dictionary variables and lambda/case annotations.

               Memoize physical term, compound-type and plain-dictionary
               identities. Case continuations and repeated product parameters
               can share subgraphs in each of these payloads. All caches belong
               to this renaming, so different method substitutions cannot reuse
               one another's results. Instance/type names only select buckets;
               distinct payloads in one bucket must still be mapped separately. *)
            fun align_method_eqs source_ty target_ty eqs =
              let
                val renaming = add_default_shape_subst source_ty target_ty []
                  |> map_filter (fn (v, Rust_Var w) =>
                       if v = w then NONE else SOME (v, w)
                     | _ => NONE);
                fun rename v = the_default v (AList.lookup (op =) renaming v);
                val type_memo = Unsynchronized.ref Symtab.empty;
                fun typ (ITyVar v) = ITyVar (rename v)
                  | typ (ty as (c `%% tys)) =
                      (case AList.lookup pointer_eq
                          (the_default [] (Symtab.lookup (!type_memo) c)) ty of
                        SOME result => result
                      | NONE =>
                          let
                            val result = c `%% map typ tys;
                            (* Keep child entries added to this constructor bucket. *)
                            val _ = type_memo :=
                              Symtab.map_default (c, []) (cons (ty, result)) (!type_memo);
                          in result end);
                val dict_memo = Unsynchronized.ref Code_Symbol.Table.empty;
                fun dict (Dict (rels, plain)) = Dict (rels, plain_dict plain)
                and plain_dict (plain as Dict_Const (inst, dss)) =
                      let val key = Code_Symbol.Class_Instance inst in
                        (case AList.lookup pointer_eq
                            (the_default [] (Code_Symbol.Table.lookup (!dict_memo) key)) plain of
                          SOME result => result
                        | NONE =>
                            let
                              val result = Dict_Const (inst,
                                map (fn (ty, ds) => (typ ty, map dict ds)) dss);
                              (* Children may populate the same instance bucket. *)
                              val _ = dict_memo := Code_Symbol.Table.map_default
                                (key, []) (cons (plain, result)) (!dict_memo);
                            in result end)
                      end
                  | plain_dict (Dict_Var {var, index, length, class, unique}) =
                      Dict_Var {var = rename var, index = index, length = length,
                        class = class, unique = unique};
                fun const {sym, typargs, dicts, dom, range, annotation} =
                  {sym = sym, typargs = map typ typargs, dicts = map (map dict) dicts,
                    dom = map typ dom, range = typ range,
                    annotation = Option.map typ annotation};
                val memo = Unsynchronized.ref [];
                fun term t =
                  (case AList.lookup pointer_eq (!memo) t of
                    SOME result => result
                  | NONE =>
                      let
                        val result =
                          (case t of
                            IConst c => IConst (const c)
                          | IVar _ => t
                          | a `$ b => term a `$ term b
                          | (v, ty) `|=> (body, rty) =>
                              (v, typ ty) `|=> (term body, typ rty)
                          | ICase {term = scrutinee, typ = ty, clauses, primitive} =>
                              ICase {term = term scrutinee, typ = typ ty,
                                clauses = map (apply2 term) clauses,
                                primitive = term primitive});
                        val _ = memo := (t, result) :: !memo;
                      in result end);
              in
                if null renaming then eqs
                else map (apfst (fn (ts, body) => (map term ts, term body))) eqs
              end;
            fun method_function classparam const_sym =
              case (lookup_constant_fun const_sym, method_type classparam)
               of (SOME (((_, source_ty), raw_eqs), _), SOME (mty, target)) =>
                    let
                      val eqs = filter (snd o snd) raw_eqs
                        |> align_method_eqs source_ty mty
                    in SOME ((vs, mty), map (normalize_method_eq mty target) eqs) end
                | (SOME ((tysm as (_, mty), raw_eqs), _), NONE) =>
                    let
                      val eqs = filter (snd o snd) raw_eqs
                      val target = arrow_arity mty
                    in SOME (tysm, map (normalize_method_eq mty target) eqs) end
                | (NONE, SOME (mty, target)) =>
                    (case const_sym of
                      Constant c =>
                        if is_some (const_syntax c) then
                          let
                            (* Reuse the registered native expression as the
                               method body. Its projection was removed by target
                               preparation, not because the method is unreachable;
                               emitting a panic stub would silently lose behavior. *)
                            val names = Name.invent Name.context "native_arg" target;
                            val args = map (IVar o SOME) names;
                            val dom = take target (fst (fun_typs mty));
                            val result = drop_fun_type target mty;
                            val native = IConst {sym = const_sym,
                              typargs = map (ITyVar o fst) vs, dicts = [],
                              dom = dom, range = result, annotation = NONE};
                            val body = Library.foldl (op `$) (native, args);
                          in SOME ((vs, mty), [((args, body), (NONE, true))]) end
                        else NONE
                    | _ => NONE)
                | _ => NONE
            fun print_method (classparam, method_sym) =
              let
                val const_s = (fn Constant s => s | sym => deresolve sym) method_sym
                (* A method name inside `impl Trait for T { fn .. }` must be the
                   bare trait-method name, never crate-qualified. *)
                val method_name = deresolve_base (Constant classparam)
              in
                case method_function classparam method_sym
                 of SOME fb =>
                      print_def (K false) "fn" (SOME method_name) (Function (const_s, fb))
                  | NONE => str ("/* unresolved instance method "^method_name^" */")
              end
            (** Fill in the class methods this instance does not code-generate as a
                `Fun`. Two cases:
                * the method is realised by a nullary data constructor (e.g.
                  `0::int`): emit `fn m(..) -> Self { Tyco::Variant }`, taking the
                  constructor from `constr_method_of`;
                * otherwise Isabelle simply did not emit it (only methods reachable
                  from the export root are generated, e.g. word uses only a subset
                  of semiring_bit_operations). Rust still requires every trait
                  method, so emit `fn m(..) -> Self { panic!(..) }`; being
                  unreachable, the panic is dead.
                The signature is taken from the class's classparam type with the
                class type variable mapped to Self. **)
            (* An instance method whose implementing constant carries NO code
               equation (e.g. topology's non-executable `open` for the product
               space: `open_prod` has eqs=[]) cannot be printed as a `fn` body --
               print_eqns -> Code_Printer.aux_params does `hd []` and raises Empty.
               Treat it exactly like a method Isabelle never emitted: drop it from
               the real methods so the stub path below fills it with a panic stub
               of the right signature. *)
            fun method_has_body (classparam, method_sym) =
              (case method_function classparam method_sym of SOME (_, eqs) => not (null eqs) | NONE => false)
            val real_methods = filter method_has_body methods
            val provided_cps = map fst real_methods
            val stub_methods =
              (case lookup_class_methods class of
                  NONE => []
                | SOME (cls_v, all_cps) =>
                    map_filter (fn (cp, mty) =>
                      if member (op =) provided_cps cp then NONE
                      else
                        let
                          val nm = deresolve_base (Constant cp)
                          val tail =
                            (case constr_method_of cp tyco of
                                SOME csym =>
                                  [str (" { " ^ tyco_name_str tyco
                                        ^ "::" ^ deresolve_base csym ^ " }")]
                              | NONE =>
                                  [str (" { panic!(\"unimplemented instance method: "
                                        ^ nm ^ "\") }")])
                        in SOME (print_method_sig nm mty cls_v tail) end)
                      all_cps)
          in
            let
              val bounds = map print_compound_bound (instance_predicates class tyco vs);
              val body = map print_method real_methods @ stub_methods;
            in mark_compound_bounds bounds (rust_fn header bounds body) end
          end;
    (** Top-level statement dispatcher: routes each stmt variant to its printer.
        Exc -> exception stub, Val -> single binding, Funs -> function group,
        Datas -> enum declarations, Class -> trait declaration, Inst -> impl block. **)
    (*fun print_stmt: Code_Namespace.export -> stmt -> Pretty.T list * Pretty.T*)
     fun print_stmt export (With_Inst (binding, inst)) =
          pair [] (Pretty.chunks2 [snd (print_stmt export binding), snd (print_stmt export inst)])
     | print_stmt _ (Exc (const, ((vs, ty), n))) =
          let
            val typs = extract_typ print_typ ty
            val param_typs = take n typs
            val ret_typs = drop n typs
            val ret_typ = (case ret_typs
              of [] => str "!"
              | [t] => t
              | ts =>
                  let
                    val ret = List.last ts
                    val params = List.take (ts, ((List.length ts) - 1))
                  in rc_dyn_fn params ret end)
            val params =
              map_index (fn (i, ty) =>
                Pretty.block [str ("x" ^ Int.toString i ^ ": "), ty]) param_typs
            (* Exception functions use the same explicit type arguments as
               ordinary functions. The sort-bearing variable list may have a
               different order from the type traversal used by call sites, so
               derive the declaration order from the complete signature too.
               Keep the original variable/sort pairs for the where-clause. *)
            val generic_vars = itype_variables ty
            val generics =
              if null generic_vars then str ""
              else enum "," "<" ">" (map (str o to_upper) generic_vars)
            val trait_bounds =
              if List.null vs then [] else map print_type_param_bound vs
            val sig_head =
              Pretty.block [
                str "pub fn ",
                str (deresolve_const const),
                generics,
                enum "," "(" ")" params,
                str " -> ",
                ret_typ
              ]
          in pair []
            (rust_fn sig_head trait_bounds
              [Pretty.block [str "panic!(", str (print_rust_string const), str ")"]])
          end
      | print_stmt _ (Val binding) =
          pair [] (print_def (K false) "fn" NONE binding)
      | print_stmt _ (Funs ((_, binding) :: exports_bindings, pseudo_funs)) =
          let
            val bindings = binding :: map snd exports_bindings;
            val group_syms = map (fn Function (name, _) => Constant name) bindings;
            (* A constructor's returned function field already delays evaluation
               through the ordinary Rc closure representation. A recursive call
               below that lambda therefore does not make the nullary factory
               eager. Retain the rejection when any group reference is evaluated
               while constructing the value, including an immediately applied
               lambda or a callback passed to an arbitrary consumer.

               Only returned constructors (also below returned case branches)
               establish this boundary. A constructor passed to a function may
               have its fields forced immediately, so its lambdas remain part of
               the eager scan. A case selecting a stored closure preserves
               this field-result context in its branches, but not its scrutinee.
               Three physical-node caches distinguish returned values, stored
               field results and consumed expressions without expanding shared
               case continuations. *)
            fun has_eager_group_reference term =
              let
                val returned_seen = Unsynchronized.ref [];
                val field_seen = Unsynchronized.ref [];
                val consumed_seen = Unsynchronized.ref [];
                fun visit returned field_result t =
                  let
                    val seen = if field_result then field_seen
                      else if returned then returned_seen else consumed_seen;
                  in
                    if member pointer_eq (!seen) t then false
                    else
                      let
                        val _ = seen := t :: !seen;
                        fun ordinary () =
                          (case t of
                            IConst {sym, ...} => member (op =) group_syms sym
                          | IVar _ => false
                          | left `$ right =>
                              visit false false left orelse visit false false right
                          | _ `|=> (body, _) =>
                              not field_result andalso visit false false body
                          | ICase {term, clauses, ...} =>
                              visit false false term orelse exists (fn (pat, body) =>
                                visit false false pat orelse
                                visit returned field_result body) clauses);
                      in
                        if returned then
                          (case Code_Thingol.unfold_const_app t of
                            SOME ({sym, dom, ...}, fields) =>
                              if is_constr sym andalso length fields = length dom
                              then exists (visit true true) fields
                              else ordinary ()
                          | NONE => ordinary ())
                        else ordinary ()
                      end
                  end;
              in visit true false term end;
            fun unsafe_value (Function (name, (_, eqs))) =
              member (op =) pseudo_funs (Constant name) andalso
                exists (fn ((_, body), _) => has_eager_group_reference body) eqs;
            val unsafe = filter unsafe_value bindings;
            val _ =
              if null unsafe then ()
              else error ("Rust target does not support self-referential nullary values: " ^
                String.concatWith ", " (map (fn Function (name, _) =>
                  deresolve (Constant name)) unsafe));
            (* Guarded values use the same zero-argument function calls as
               nonrecursive constants, including their ordinary type arguments. *)
            val print_def' = (fn definer => print_def (K false) definer NONE);
            val head = "fn";
            val (ps, p) = split_last
              (print_def' head binding :: map (print_def' head o snd) exports_bindings);
          in pair [] (Pretty.chunks2 (ps @ [p]))
          end
     | print_stmt _ (Datas [(tyco, (vs, []))]) =
          (* A datatype with no code-generated constructors (an abstract type such
             as Word_Lib's `'a signed`). It has no runtime representation here and
             is only ever used as a phantom/length marker inside other phantom
             types, yet it still needs to be a nominal type so it can carry impls
             (e.g. `impl Len0 for Signed<A>`). Emit a unit/phantom struct: a
             `type _ = EMPTY__` alias would be an undefined-type parse error, and a
             plain generic struct would trip E0392 on the unused params. *)
          let
            (* Top-level generated functions are public so definitions can call
               across Rust modules. Keep every generated nominal type equally
               visible: otherwise a public function or datatype can expose a
               private dependency and rustc reports `private_interfaces`. *)
            val head = "pub struct";
            val ty_p = print_tyco_expr (Type_Constructor tyco, map ITyVar vs);
            val phantom_fields = map (fn v => str ("PhantomData<" ^ to_upper v ^ ">")) vs;
            val decl =
              Pretty.chunks [
                str "#[derive(Clone)]",
                if null vs
                then concat [str head, ty_p, str ";"]
                else Pretty.block [str head, Pretty.brk 1, ty_p,
                       str "(", enum "," "" "" phantom_fields, str ");"]
              ]
          in pair [] decl end
     | print_stmt _ (Datas (datas)) =
          let
            (* As above, generated datatypes form part of the crate-wide public
               code-generation interface even when Isabelle does not list the
               datatype itself as an export root. *)
            val head = "pub enum";
            val decl_ps = map (print_datatype_decl head) datas;
            val (ps, p) = split_last decl_ps;
          in pair [] (Pretty.chunks (ps @| p))
          end
     | print_stmt _ (Class (class, (v, (classrels, classparams)))) =
          let
            fun print_super_traits classrels =
              if (List.length classrels) = 0 then str ""
              else enum " +" " : " ""  (map (fn s => print_dicttyp (s, ITyVar "_")) (map snd classrels))
            fun print_trait_method (class, ty) =
              print_trait_typ class ty v
            val trait_decl_p =
              rust_block
                (Pretty.block [
                  str "pub trait ",
                  print_dicttyp (class, ITyVar v),
                  print_super_traits classrels])
                (map print_trait_method classparams)
            (** A class with no parameters is an empty marker trait (only a bundle
                of superclasses). Isabelle knows which types inhabit it but emits
                no instance methods, so the per-type `impl` is never reconstructed
                and `T: Marker` bounds go unsatisfied (E0277; some nightly rustc
                even ICEs on the unsatisfied supertrait of another impl). Emit one
                blanket impl `impl<T: supers> Marker for T {}` instead: it holds
                for exactly the types meeting the superclass bounds, and cannot
                clash with any explicit impl (empty traits are never reconstructed
                as one). **)
            val blanket_impl_p =
              if null classparams
              then SOME (Pretty.block [
                     str "impl<T",
                     print_super_traits classrels,
                     str "> ",
                     str (class_name class),
                     str " for T {}"])
              else NONE
            val body_p =
              case blanket_impl_p
                of SOME bi => Pretty.chunks2 [trait_decl_p, bi]
                 | NONE => trait_decl_p
          in pair [] body_p
          end
     | print_stmt _ (Inst inst) = pair [] (print_inst_impl inst)
       (* Emit every bundled closure impl into this single statement slot
          (see the InstGroup datatype comment for why they are bundled). *)
     | print_stmt _ (InstGroup insts) =
          pair [] (Pretty.chunks2 (map print_inst_impl insts));
  in print_stmt end;

(** print module **)

(** Print a Rust module: prepend `use` statements to the body.
    `includes` are external crates, imported with a glob (`use num_bigint::*;`).
    `crate_uses` are explicit crate-internal item paths, emitted only when the
    short imported name is unambiguous inside this module. Other cross-module
    references remain fully `crate::`-qualified at their use sites. **)
fun print_rust_module _ _ crate_uses includes body =
  let
    (* Import the BigInt support crates (num_bigint / num_traits::sign) only for
       files that actually use BigInt, so the `use ...::*;` globs stay out of
       files that map integers nowhere. The optional BigInt setup theories and
       numeral literals both surface the substring "BigInt", so a per-file body
       scan covers every use site. *)
    val bigint_includes = ["num_bigint", "num_traits::sign"]
    val uses_bigint =
      List.exists (fn p => String.isSubstring "BigInt" (Pretty.string_of p)) body
    val includes' =
      if uses_bigint then includes
      else filter_out (member (op =) bigint_includes) includes
    (* num_traits::sign is needed only for the `Signed::abs` method (BigInt
       div/mod). Import the trait ANONYMOUSLY (`as _`) rather than glob-importing
       it: a generated phantom-type marker `struct Signed<..>` (signed words) would
       otherwise shadow `num_traits::sign::Signed` and hide `.abs()` (E0599). *)
    val includes_p = Pretty.chunks (map (fn i =>
        if i = "num_traits::sign"
        then str "use num_traits::sign::Signed as _;"
        else str ("use "^i^"::*;")) includes')
    val crate_uses_p = Pretty.chunks (map (fn p => str ("use "^p^";")) crate_uses)
    (* Import std::marker::PhantomData only for files that actually emit a phantom
       marker, so the short `PhantomData` form stays valid without polluting other
       files. Detection is per-file: it also covers construction/pattern sites in
       a module other than the datatype's declaring module. *)
    val uses_phantom =
      List.exists (fn p => String.isSubstring "PhantomData" (Pretty.string_of p)) body
    (* Import Rc only for files that materialise a function value or type as
       Rc<dyn Fn(..)> (HOL function types -> cloneable trait objects). Both the
       type `Rc<` and the constructor `Rc::new` surface the substring, covering
       declaration and value sites. *)
    val uses_rc =
      List.exists (fn p =>
        let val s = Pretty.string_of p
        in String.isSubstring "Rc<" s orelse String.isSubstring "Rc::" s end) body
    val headers =
      (if List.null includes' then [] else [includes_p])
      @ (if List.null crate_uses then [] else [crate_uses_p])
      @ (if uses_phantom then [str "use std::marker::PhantomData;"] else [])
      @ (if uses_rc then [str "use std::rc::Rc;"] else [])
  in
    Pretty.chunks2 (headers @ body)
  end

(** Literal syntax definitions for Rust target (strings, numerals, lists, cons). **)
val literals_rust = let
  fun int_to_bytes k =
    let
      fun aux 0 acc = if acc = [] then [0] else acc
        | aux n acc = aux (n div 256) (n mod 256 :: acc)
    in
      aux k []
    end
  fun numeral_rust k =
    if k < 0 then
      "-" ^ numeral_rust (~k)
    else 
      let
        val bytes = int_to_bytes k
        val byte_str = String.concatWith ", " (List.map Int.toString bytes)
      in
        (* A generated HOL datatype may itself be named Sign or BigInt.
           Runtime numeral construction must not resolve through a user module's
           local type namespace or its glob imports. *)
        "num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[" ^ byte_str ^ "])"
      end
in Literals {
  literal_string = print_rust_string,
  literal_numeral = numeral_rust,
  literal_list = enum ";" "[" "]",
  infix_cons = (6, "::")
} end;

(** namify **)

(** Name variant generators: enforce Rust naming conventions.
    Functions get snake_case, types and constructors get UpperCamelCase. **)
fun variant_snake_case s ctxt =
    ctxt |> Name.variant (to_snake_case s)

fun variant_upper_camel_case s ctxt =
    ctxt |> Name.variant (to_upper_camel_case s)

(** Transform Code_Thingol program into Rust-specific stmt IR.
    Handles naming conventions (snake_case for fns, CamelCase for types),
    converts Thingol statements to the local binding/stmt datatypes,
    and builds the hierarchical module structure via Code_Namespace. **)
fun rust_program_of_program ctxt module_name reserved identifiers
    (inst_method_syms, inst_table) operational_function_vs
    closure_inst_data orphan_closure_hosts exports program =
  let
    (* An explicitly named Rust export is packaged as one crate module and all
       generated references are crate-qualified.  Give every reachable Thingol
       statement an explicit identifier so Code_Namespace places the generated
       program in that requested module instead of rebuilding the Isabelle theory
       hierarchy.  An empty module_name must retain the incoming identifiers:
       Code_Namespace uses them to derive the conventional theory/code_identifier
       modules, whereas installing an explicit empty prefix would erase them.
       Existing target base names are preserved in the named-module case; only
       their module prefix is normalised. *)
    fun force_identifier sym identifiers =
      let
        val base = (case Code_Symbol.lookup identifiers sym of
            SOME (_, base) => base
          | NONE => Code_Symbol.default_base sym)
        val value = SOME (Long_Name.explode module_name, base)
        val entry = (case sym of
            Constant name => Constant (name, value)
          | Type_Constructor name => Type_Constructor (name, value)
          | Type_Class name => Type_Class (name, value)
          | Class_Relation name => Class_Relation (name, value)
          | Class_Instance name => Class_Instance (name, value)
          | Module name => Module (name, value))
      in Code_Symbol.set_data entry identifiers end;
    val identifiers =
      if module_name = "" then identifiers
      else Code_Symbol.Graph.fold (fn (sym, _) => force_identifier sym) program identifiers;
    (** A constant that implements a polymorphic instance method: its body is
        inlined into the generated impl block (see the Inst printer), so it must
        not be emitted as a standalone top-level function. **)
    fun is_inst_method sym = member (op =) inst_method_syms sym;
    (** If sym is the chosen representative of an instance, the Inst stmt to emit
        in its place (carrying every method of that instance). **)
    fun repr_inst sym = AList.lookup (op =) inst_table sym;
    (** An external Rust type has no datatype statement, and an abstract code
        type has only one declaration slot with no constructor slots to spare.
        Their missing superclass implementations are therefore attached to
        exactly one reconstructed instance representative.
        Replacing that representative's single Inst with one InstGroup preserves
        Code_Namespace's one-output-slot-per-input invariant while keeping every
        impl in the module that already owns the type's explicit impl. **)
    fun emit_inst export sym data =
      (case AList.lookup (op =) orphan_closure_hosts sym of
          NONE => SOME (export, Inst data)
        | SOME closure_insts => SOME (export, InstGroup (data :: closure_insts)));
    (* Closure impls already assigned to an explicit instance must not also be
       emitted beside the datatype declaration. Both sites share these exact
       class/type keys, so moving a host cannot duplicate or discard an impl. *)
    val hosted_closure_keys = maps (map fst o snd) orphan_closure_hosts;
    fun namify_const variant base (nsp_const, nsp_type) =
      let
        val (base', nsp_const') = variant base nsp_const
      in (base', (nsp_const', nsp_type)) end;
    fun namify_type variant base (nsp_const, nsp_type) =
      let
        val (base', nsp_type') = variant base nsp_type
      in (base', (nsp_const, nsp_type')) end;
    (* Rust generic parameters share the namespace of nominal types and traits.
       The printers use uppercase Thingol variable names, so reserve those names
       before allocating any nominal name. This keeps declarations, recursive
       references, imported names and trait bounds on the same deresolver entry;
       renaming only a datatype header would leave its uses shadowed. Read only
       declaration types, not equation bodies or their potentially shared DAGs.
       Reconstructed impls also bind type variables, and marker-class blanket
       impls introduce their own fixed T parameter. *)
    fun reserve_type_vars vs =
      fold (Name.declare o String.map Char.toUpper) vs;
    fun reserve_stmt_type_vars (_, (stmt, _)) =
      (case stmt of
        Code_Thingol.Fun (((vs, ty), _), _) =>
          reserve_type_vars (map fst vs @ itype_variables ty)
      | Code_Thingol.Datatype (vs, _) => reserve_type_vars vs
      | Code_Thingol.Class (v, (_, params)) =>
          reserve_type_vars (v :: maps (itype_variables o snd) params)
          #> (if null params then Name.declare "T" else I)
      | Code_Thingol.Classinst {vs, ...} => reserve_type_vars (map fst vs)
      | _ => I);
    (* Runtime type names and prelude traits occupy the same Rust namespace as
       generated datatypes/classes. Reserve the names emitted by closures,
       phantom fields, Clone/Sized bounds and the optional BigInt mappings before
       allocating source items. Declaration and reference names then follow the
       existing deresolver, while runtime imports and registered syntax retain
       their intended identities. Constructors have their own enum namespace. *)
    val reserved_types =
      reserved
      |> fold Name.declare ["Rc", "PhantomData", "Clone", "Sized", "Fn", "BigInt"]
      |> Code_Symbol.Graph.fold reserve_stmt_type_vars program
      |> fold (fn (_, (_, (vs, _))) => reserve_type_vars (map fst vs)) inst_table
      |> fold (fn (_, _, vs) => reserve_type_vars (map fst vs)) closure_inst_data;
    (** Assign Rust naming conventions per statement kind. **)
    fun namify_stmt (Code_Thingol.Fun _) = namify_const variant_snake_case
      | namify_stmt (Code_Thingol.Datatype _) = namify_type variant_upper_camel_case
      | namify_stmt (Code_Thingol.Datatypecons _) = namify_const variant_upper_camel_case
      | namify_stmt (Code_Thingol.Class _) = namify_type variant_upper_camel_case
      | namify_stmt (Code_Thingol.Classrel _) = namify_const variant_upper_camel_case
      | namify_stmt (Code_Thingol.Classparam _) = namify_const variant_snake_case
      | namify_stmt (Code_Thingol.Classinst _) = namify_const variant_upper_camel_case;
    (* Nullary eager values must be classified before printing. Match clauses
       can share continuation subgraphs even without the primitive application,
       so membership must visit each physical node once rather than collect an
       occurrence-expanded list. Keep the same term projection as
       Code_Thingol.add_constsyms: scrutinees, patterns and bodies participate;
       the alternative primitive representation does not. The local seen set
       is fresh for each value and each symbol being queried. *)
    fun has_value_reference sym term =
      let
        val seen = Unsynchronized.ref [];
        fun visit t =
          if member pointer_eq (!seen) t then false
          else
            let
              val _ = seen := t :: !seen;
            in
              (case t of
                IConst {sym = referenced, ...} => sym = referenced
              | IVar _ => false
              | left `$ right => visit left orelse visit right
              | _ `|=> (body, _) => visit body
              | ICase {term, clauses, ...} =>
                  visit term orelse exists (fn (pat, body) =>
                    visit pat orelse visit body) clauses)
            end;
      in visit term end;
    (** Convert a Thingol Fun statement into a Function binding.
        Also detects eta-expanded constants and self-referential values. **)
    fun binding_of_stmt (sym as Constant const, (export, Code_Thingol.Fun (((vs, ty), raw_eqs), _))) =
          let
            (* Executable class bounds can only refine existing type variables.
               Most large generated functions (notably the sBPF decoder and
               interpreter) are monomorphic, so avoid traversing their often huge
               equation bodies when there is no variable to refine. *)
            val vs' = if null vs then vs else operational_function_vs sym vs;
            val tysm' = (vs', ty);
            val eqs = filter (snd o snd) raw_eqs;
            val (eqs', some_sym) = if null (filter_out (null o snd) vs) then case eqs
               of [(([], t), some_thm)] => if (not o null o fst o Code_Thingol.unfold_fun) ty
                  then ([(([IVar (SOME "x")], t `$ IVar (SOME "x")), some_thm)], NONE)
                  else (eqs, SOME (sym, has_value_reference sym t))
                | _ => (eqs, NONE)
              else (eqs, NONE)
          in ((export, Function (const, (tysm', eqs'))), some_sym) end
      | binding_of_stmt (sym, _) =
          error ("Binding block containing illegal statement: " ^
            Code_Symbol.quote ctxt sym)
    (** For a group of statements, emit one Inst (impl block) for each instance
        whose representative constant appears in the group. **)
    fun emit_insts stmts =
      map_filter (fn (sym, (export, _)) =>
        Option.map (emit_inst export sym) (repr_inst sym)) stmts;
    (** Drop case combinators and instance-method functions (the latter are
        inlined into their impl block by the Inst printer). **)
    fun keep_normal stmts =
      filter_out (fn (sym, (_, stmt')) =>
        Code_Thingol.is_case stmt' orelse is_inst_method sym) stmts;
    (** Convert a single Fun into a stmt: Exc (no equations), Val, or Funs. **)
    fun modify_fun (sym, (export, stmt)) =
      let
        val ((export', binding), some_value_sym) = binding_of_stmt (sym, (export, stmt));
        val stmt = case binding
         of Function (const, ((vs, ty), [])) =>
              Exc (const, ((vs, ty),
                (length o filter_out (null o snd)) vs + (length o fst o Code_Thingol.unfold_fun) ty))
          | _ => case some_value_sym
             of NONE => Funs ([(export', binding)], [])
              | SOME (sym, true) => Funs ([(export, binding)], [sym])
              | SOME (_, false) => Val binding
      in SOME (export, stmt) end;
    (** Convert a group of mutually recursive functions into a single Funs stmt.
        Only Fun members become bindings; any non-Fun that ended up in a Fun-led
        SCC is skipped rather than aborting the whole serialization with an error. **)
    fun modify_funs stmts =
      let
        val funs = filter (fn (_, (_, Code_Thingol.Fun _)) => true | _ => false) stmts
      in
        if null funs then []
        else single (SOME
          (Code_Namespace.Opaque, Funs (map_split binding_of_stmt funs |> (apsnd o map_filter o Option.map) fst)))
      end;
    (** Collect Datatype statements into a single Datas stmt (multi-constructor enum). **)
    fun modify_datatypes stmts =
      let
        val datas = map_filter
          (fn (Type_Constructor tyco, (export, Code_Thingol.Datatype stmt)) => SOME (export, (tyco, stmt)) | _ => NONE) stmts
        (* Emit this group's missing superclass-closure impls right beside its
           datatypes.  A datatype is declared in exactly one group, so this needs
           no cross-group de-duplication; closure_inst_data is already distinct.
           External types and abstract types without constructor slots have
           their closure impls attached to an explicit instance by emit_inst above;
           omit those already hosted entries here. Other closures are bundled
           into ONE InstGroup statement rather than one Inst each:
           Code_Namespace.hierarchical_program forbids modify_stmts from returning
           more entries than it received, and a small datatype group (e.g.
           single-constructor `RBT.rbt` needing two closures) has fewer input syms
           than it would produce as separate impls.  Bundling caps the group's
           output at two statements (Datas + InstGroup). *)
        val closure_insts =
          maps (fn (_, (tyco, _)) =>
            map_filter (fn (cls, t, vs) =>
              if t = tyco andalso not (member (op =) hosted_closure_keys (cls, t))
              then SOME ((cls, t), (vs, [])) else NONE)
              closure_inst_data)
            datas
        val closure_stmts =
          if null closure_insts then []
          else [SOME (Code_Namespace.join_exports (map fst datas), InstGroup closure_insts)]
      in
        if null datas then [] (*for abstract types wrt. code_reflect*)
        else (datas
          |> split_list
          |> apfst Code_Namespace.join_exports
          |> apsnd Datas
          |> SOME
          |> single) @ closure_stmts
      end;
    (** Collect the Class node of a class SCC into a single Class stmt (trait).
        The Code_Thingol.Class node already carries the superclass relations and
        the class parameters, so the separate Classrel/Classparam members of the
        SCC are redundant and dropped. A group that happens to carry no Class node
        (its trait is emitted from the Class node living in another SCC) yields
        nothing, rather than crashing the_single on an empty list. **)
    fun modify_class stmts =
      (case map_filter
              (fn (Type_Class class, (export, Code_Thingol.Class stmt)) => SOME (export, (class, stmt))
                | _ => NONE)
              stmts of
        [] => []
      | (class_stmt :: _) => [SOME (apsnd Class class_stmt)]);
    (** Dispatch statement groups by kind to the appropriate modify_* handler.
        Filters out case combinators from function stmts. **)
    fun combine_stmts bindings instances =
      (case (bindings, instances) of
        ([SOME (export, binding)], SOME (_, inst) :: rest) =>
          SOME (export, With_Inst (binding, inst)) :: rest
      | _ => instances @ bindings);
    fun modify_stmts ([stmt as (sym, (export, stmt' as Code_Thingol.Fun _))]) =
          if Code_Thingol.is_case stmt' then []
          else combine_stmts (if is_inst_method sym then [] else [modify_fun stmt])
            (emit_insts [stmt])
      | modify_stmts (stmts as ((_, (_, Code_Thingol.Fun _)) :: _)) =
          let val normal = keep_normal stmts
          in combine_stmts (modify_funs normal) (emit_insts stmts) end
      | modify_stmts ((stmts as (_, (_, Code_Thingol.Datatypecons _)) :: _)) =
          modify_datatypes stmts
      | modify_stmts ((stmts as (_, (_, Code_Thingol.Datatype _)) :: _)) =
          modify_datatypes stmts
      | modify_stmts ((stmts as (_, (_, Code_Thingol.Class _)) :: _)) =
          modify_class stmts
      | modify_stmts ((stmts as (_, (_, Code_Thingol.Classrel _)) :: _)) =
          modify_class stmts
      | modify_stmts ((stmts as (_, (_, Code_Thingol.Classparam _)) :: _)) =
          modify_class stmts
      | modify_stmts (stmts as ((_, (_, Code_Thingol.Classinst _)) :: _)) =
          (* A dictionary node may lead a recursive group containing executable
             methods: equality on a datatype nested through list depends on its
             own equality dictionary. The dictionary descriptor has no separate
             Rust body, but its Fun siblings still need the same reconstruction
             and ordinary-function emission as a Fun-led group. *)
          let val normal = keep_normal stmts
          in combine_stmts (modify_funs normal) (emit_insts stmts) end
      | modify_stmts stmts = error ("Illegal mutual dependencies: " ^
          (Library.commas o map (Code_Symbol.quote ctxt o fst)) stmts);
  in
    (reserved_types, Code_Namespace.hierarchical_program ctxt {
      module_name = module_name, reserved = reserved, identifiers = identifiers,
      empty_nsp = (reserved, reserved_types), namify_module = pair, namify_stmt = namify_stmt,
      (* Rust modules may reference each other freely (cross-module refs are
         emitted as fully-qualified `crate::Mod::name` paths), so mutually
         recursive modules are legal -- unlike OCaml. Allowing cycles is required
         once numeric types are code_printing-mapped (e.g. nat/int -> BigInt):
         the reconstructed `impl Zero/One for int` instances land in the Arith
         module while their trait/superclass relations live elsewhere, which the
         acyclic check would otherwise reject (zero_neq_one < one cycle). *)
      cyclic_modules = true, class_transitive = false,
      class_relation_public = true, empty_data = (),
      memorize_data = K I, modify_stmts = modify_stmts } exports program)
  end;

(** Top-level serializer: orchestrates the full translation pipeline.
    1. Builds the hierarchical Rust program IR from Thingol
    2. Constructs global lookup functions (recursive types, constructors, classes)
    3. Computes module-level import dependencies
    4. Prints each statement via print_rust_stmt
    5. Assembles Cargo.toml, main.rs, and per-module .rs files **)
fun serialize_rust rust_module rust_version rust_edition rust_dependencies rust_lints rust_includes
    print_rust_module print_rust_stmt rust_extension ctxt
    { module_name, reserved_syms, identifiers, includes,
      class_syntax, tyco_syntax, const_syntax } program exports =
  let
    val reserved_syms = fold (insert (op =) o fst) includes reserved_syms
    val stmt_list = (Code_Symbol.Graph.dest program)
    val sym_dpdnc_list = map (fn ((sym, _), children) => (sym, children)) stmt_list


    val rust_module = if rust_module = "" then "\"isabelle_exported\"" else rust_module;
    val rust_version = if rust_version = "" then "\"0.1.0\"" else rust_version;
    val rust_edition = if rust_edition = "" then "\"2024\"" else rust_edition;
    val rust_dependencies_override = rust_dependencies;
    val rust_lints = if rust_lints = "" then "unused = \"allow\"\nnonstandard_style = \"allow\"\nunreachable_patterns = \"allow\"" else rust_lints;

    val rust_includes = "num_bigint" :: "num_traits::sign" :: rust_includes

    (** Return the declared methods of a class, or [] when the class node is not
        present in the generated program. The result preserves declaration order. **)
    fun class_classparams cls =
      (case Code_Symbol.Graph.get_node program (Type_Class cls) of
        Code_Thingol.Class (_, (_, cps)) => cps
      | _ => [])
      handle Code_Symbol.Graph.UNDEF _ => [];
    (** Collect classes declared in the program. When include_projected is true,
        class-parameter projection nodes also contribute their owner class; the
        result is duplicate-free and follows statement traversal order. **)
    fun program_classes include_projected =
      distinct (op =) (map_filter (fn ((sym, stmt), _) =>
        (case (sym, stmt) of
          (Type_Class cls, Code_Thingol.Class _) => SOME cls
        | (Constant _, Code_Thingol.Classparam cls) =>
            if include_projected then SOME cls else NONE
        | _ => NONE)) stmt_list);
    (* Instance identity comes from Isabelle's registration or the surviving
       dictionary statement, never from a constant's spelling. Ordinary source
       functions may legally use the same namespace and suffix as a generated
       instance projection. The class parameter is part of this identity too. *)
    fun reconstructed_instance candidate_classes const =
      let
        val thy = Proof_Context.theory_of ctxt;
        val registered =
          (case Axclass.inst_of_param thy const of
            SOME (cp, carrier) =>
              Option.map (fn cls => (cls, carrier, cp)) (Axclass.class_of_param thy cp)
          | NONE =>
              get_first (fn ((_, stmt), _) =>
                (case stmt of
                  Code_Thingol.Classinst {class, tyco, inst_params, ...} =>
                    get_first (fn ((cp, ({sym, ...}, _)), _) =>
                      if sym = Constant const then SOME (class, tyco, cp) else NONE)
                      inst_params
                | _ => NONE)) stmt_list);
      in
        (case registered of
          SOME (cls, carrier, cp) =>
            if member (op =) candidate_classes cls
            then SOME (cls, carrier, cp) else NONE
        | NONE => NONE)
      end;

    (* Registered projections also occur as ordinary, specialized functions.
       A dictionary node is what makes a trait implementation necessary. *)
    fun needs_instance tyco cls =
      Code_Symbol.Graph.defined program (Class_Instance (tyco, cls));

    (* The live equation payload is shared by instance reconstruction and the
       call analysis. Neither inactive equations nor removed syntax can add
       requirements to the generated Rust. *)
    fun fold_active_terms f raw_eqs =
      fold (fn ((ts, body), (_, active)) =>
        if active then fold f ts #> f body else I) raw_eqs;
    fun function_eqs sym =
      (case Code_Symbol.Graph.get_node program sym of
        Code_Thingol.Fun ((_, raw_eqs), _) => raw_eqs
      | _ => [])
      handle Code_Symbol.Graph.UNDEF _ => [];
    fun add_term_dicts term bounds =
      fold_distinct_iterm_constants
        (fn {dicts, ...} => add_distinct_dict_vars dicts) term bounds;
    fun merge_named_bounds bounds vs =
      fold (fn (v, class) =>
        map (fn (v', sort) =>
          if v = v' then (v', insert (op =) class sort) else (v', sort)))
        bounds vs;
    (* Reconstruct type-class instances from the specialized projection functions
        Isabelle supplies alongside their dictionary dependency metadata. *)
    val projected_inst_methods =
      let
        fun projected_classparams cls =
          map_filter (fn ((sym, stmt), _) =>
            (case (sym, stmt) of
              (Constant cp, Code_Thingol.Classparam cls') =>
                if cls = cls' then SOME cp else NONE
            | _ => NONE)) stmt_list;
        (* A method's sort context need not mention its instantiated class.
           Consult every reachable class against the registered instance. *)
        val all_classes = program_classes true;
        (* Executable code equations can require dictionaries that do not occur
           in the logical class method's type.  Function strict order is the
           canonical example: the instance signature says `B: Order`, while its
           executable inequality test calls HOL.equal and carries a Thingol
           `Dict_Var` for `B: Equal`.  Rust type-checks every emitted method body,
           so retain those operational dictionaries in the reconstructed impl
           header instead of relying only on the method typescheme's sorts. *)
        fun add_method_body_bounds sym vs =
          if null vs then vs
          else merge_named_bounds (fold_active_terms add_term_dicts (function_eqs sym) []) vs;
      in
        map_filter (fn ((sym, stmt), _) =>
          case (sym, stmt) of
            (Constant const, Code_Thingol.Fun (((vs, ty), _), _)) =>
              let
                val candidate_classes = all_classes
              in
                if null candidate_classes then NONE
                else
                  let
                    val hit = reconstructed_instance candidate_classes const
                  in
                    case hit of
                      NONE => NONE
                    | SOME (cls, tyc, cp) =>
                        let
                          val cps = map fst (class_classparams cls) @ projected_classparams cls;
                          val vs' = add_method_body_bounds sym vs;
                        in
                          if needs_instance tyc cls andalso member (op =) cps cp
                          then SOME ((cls, tyc), (cls, tyc, vs', cp, sym))
                          else NONE
                        end
                  end
              end
          | _ => NONE)
          stmt_list
      end;

    (** Canonical key for a type constructor at the Rust level. A code_printing-
        mapped type (e.g. nat/int -> BigInt) collapses onto its target name, so
        two HOL types sharing one Rust type get the same key. Rust rejects two
        `impl Trait for BigInt`, so this drives deduplication of reconstructed
        instances; an UNmapped type keys on its own (distinct) name. **)
    fun canon_tyco t =
      (case tyco_syntax t of
          SOME (n, pr) =>
            (("\^E" ^ Pretty.unformatted_string_of
                (pr (fn _ => fn _ => Pretty.str "_") NOBR (replicate n (ITyVar "_"))))
              handle Subscript =>
                error ("DEBUG canon_tyco Subscript: tyco=" ^ t ^ " n=" ^ string_of_int n))
        | NONE => t);
    (* Target adaptation removes native method Fun nodes, but dictionary
       metadata still identifies the class parameter and implementing constant.
       Restore every such registered method through the ordinary instance path.
       Receiver aliases are checked from their complete generated implementations
       later; neither source type names nor a class whitelist establish safety. *)
    val mapped_primitive_methods =
      maps (fn ((_, stmt), _) =>
        case stmt of
          Code_Thingol.Classinst {class, tyco, vs, inst_params, ...} =>
            if is_some (tyco_syntax tyco)
            then map_filter
              (fn ((cp, ({sym = method_sym as Constant c, ...}, _)), (_, active)) =>
                    if active andalso is_some (const_syntax c)
                        andalso not (Code_Symbol.Graph.defined program method_sym)
                    then SOME ((class, tyco), (class, tyco, vs, cp, method_sym))
                    else NONE
                | _ => NONE) inst_params
            else []
        | _ => []) stmt_list;
    val inst_methods = projected_inst_methods @ mapped_primitive_methods;

    (** Return direct or transitive superclasses from the program class graph.
        Missing class nodes contribute no edges; the closure contains each class
        once and excludes the starting class unless reached through a cycle. **)
    fun direct_superclasses cls =
      (case Code_Symbol.Graph.get_node program (Type_Class cls) of
        Code_Thingol.Class (_, (classrels, _)) => map snd classrels
      | _ => [])
      handle Code_Symbol.Graph.UNDEF _ => [];
    fun superclass_closure cls =
      let
        fun collect seen [] = seen
          | collect seen (c :: cs) =
              if member (op =) seen c
              then collect seen cs
              else collect (c :: seen) (direct_superclasses c @ cs)
      in collect [] (direct_superclasses cls) end;
    (** One impl per instance, keyed by a representative method constant; the
        Inst payload carries (class, tyco), the instance vs, and every method. **)
    fun merge_vs inherited vs =
      if length vs <> length inherited then vs
      else map2 (fn (v, sort) => fn (_, inherited_sort) =>
        (v, union (op =) inherited_sort sort)) vs inherited;
    val inst_table_all =
      map (fn instance_key =>
        let
          val members = filter (fn (key, _) => key = instance_key) inst_methods
          val (_, (cls, tyc, vs0, _, method_repr)) = hd members
          (* A mapped method has no Fun slot. Its existing dictionary node is
             the output host, so no extra namespace statement is introduced. *)
          val repr_sym =
            if Code_Symbol.Graph.defined program method_repr then method_repr
            else Class_Instance (tyc, cls)
          (* Different methods of one class instance may use different
             operational dictionaries.  They share the same type-constructor
             parameters, so union their sorts positionally into one impl header. *)
          val vs = fold merge_vs
            (map (fn (_, (_, _, member_vs, _, _)) => member_vs) (tl members)) vs0
          val methods = map (fn (_, (_, _, _, cp, msym)) => (cp, msym)) members
        in (repr_sym, ((cls, tyc), (vs, methods))) end)
        (distinct (op =) (map fst inst_methods));
    (* Group instances sharing a target receiver so Rust gets one impl slot.
       This is only provisional: print_stmt validates the complete implementations
       in one fully qualified Rust naming context before emitting that slot.
       Equal target type text alone never establishes compatible operations. *)
    val inst_table_base =
      let
        fun key (_, ((cls, tyc), _)) = (cls, canon_tyco tyc)
        val keys = distinct (op =) (map key inst_table_all)
      in
        map (fn k =>
          let
            val members = filter (fn e => key e = k) inst_table_all
            val (repr_sym, ((cls, tyc), (vs0, _))) = hd members
            val vs = fold merge_vs
              (map (fn (_, (_, (member_vs, _))) => member_vs) (tl members)) vs0
            val methods =
              distinct (fn ((cp1, _), (cp2, _)) => cp1 = cp2)
                (maps (fn (_, (_, (_, ms))) => ms) members)
          in (repr_sym, ((cls, tyc), (vs, methods))) end)
          keys
      end;

    (* A specialized projection has its own executable requirements. A trait
       impl also requires the union of its other methods' and supertraits'
       bounds. When that union is stronger, preserve the specialized function
       so a direct call does not acquire another method's type constraints. *)
    val projected_vs = Code_Symbol.Table.make
      (map (fn (_, (_, _, vs, _, sym)) => (sym, vs)) projected_inst_methods);
    val polymorphic_functions =
      map_filter (fn ((sym, stmt), _) =>
        (case stmt of
          Code_Thingol.Fun (((vs, _), eqs), _) =>
            if null vs orelse Code_Thingol.is_case stmt then NONE
            else
              let
                val calls = fold_active_terms
                  (fold_distinct_iterm_constants
                    (fn {sym, typargs, ...} =>
                      if null typargs then I else cons (sym, typargs))) eqs [];
                val seed = the_default vs (Code_Symbol.Table.lookup projected_vs sym);
              in SOME (sym, (vs, seed, calls)) end
        | _ => NONE)) stmt_list;

    val declared_function_sorts = Code_Symbol.Table.make
      (map (fn (sym, (vs, _, _)) => (sym, vs)) polymorphic_functions);
    fun implied_classes sort = sort @ maps superclass_closure sort;
    fun executable_sorts sym vs =
      if Code_Symbol.Table.defined projected_vs sym then vs
      else
        (* Thingol has already propagated the logical dictionary obligations.
           Only extra Rust requirements need to be re-instantiated at calls. *)
        (case Code_Symbol.Table.lookup declared_function_sorts sym of
          SOME declared => map2 (fn (_, sort) => apsnd
            (filter_out (member (op =) (implied_classes sort)))) declared vs
        | NONE => vs);
    fun instance_key cls tyco = (cls, canon_tyco tyco);
    fun instance_bounds table predicates =
      map (fn (repr, ((cls, tyco), (vs, _))) =>
        (instance_key cls tyco, (repr, (vs,
          the_default [] (AList.lookup (op =) predicates (instance_key cls tyco)))))) table;
    fun substitute_type subst root =
      let
        val memo = Unsynchronized.ref Symtab.empty;
        fun substitute (ITyVar v) = the_default (ITyVar v) (AList.lookup (op =) subst v)
          | substitute (ty as (tyco `%% tys)) =
              (case AList.lookup pointer_eq (the_default [] (Symtab.lookup (!memo) tyco)) ty of
                SOME value => value
              | NONE =>
                  let
                    val value = tyco `%% map substitute tys;
                    val _ = memo := Symtab.map_default (tyco, []) (cons (ty, value)) (!memo);
                  in value end);
      in substitute root end;
    fun rename_predicates from into =
      if length from = length into
      then map (apfst (substitute_type (map fst from ~~ map (ITyVar o fst) into)))
      else K [];

    (* A recursive call can refine a type argument by wrapping it in new
       constructors. Only finite substitutions are allowed to circulate a
       residual compound obligation in an SCC; ordinary sort propagation
       always reduces through known instances to a finite set of variables. *)
    val components = Lazy.lazy (fn () => Code_Symbol.Graph.strong_conn program
      |> map_index (fn (i, syms) => map (fn sym => (sym, i)) syms)
      |> flat |> Code_Symbol.Table.make);
    fun in_same_component left right =
      let
        val index = Lazy.force components;
      in
        (case (Code_Symbol.Table.lookup index left, Code_Symbol.Table.lookup index right) of
          (SOME a, SOME b) => a = b | _ => false)
      end;
    fun add_residual ty cls =
      if null (itype_variables ty) then I else apsnd (insert (op =) (ty, cls));
    fun carry_predicates caller callee subst =
      fold (fn (ty, cls) =>
        let
          val instantiated = substitute_type subst ty;
          fun grows v =
            (case AList.lookup (op =) subst v of
              SOME (actual as (_ `%% _)) => not (null (itype_variables actual))
            | _ => false);
          val _ = if exists grows (itype_variables ty) andalso in_same_component caller callee
            then error ("Rust target cannot infer a finite compound trait bound for recursive call " ^
              Code_Symbol.quote ctxt callee)
            else ();
        in add_residual instantiated cls end);

    (* Resolve a compound requirement against the emitted impl header, recursing
       into its strictly smaller type arguments. Keep the original Rust
       predicate when an external or unreachable instance has no emitted impl. *)
    fun add_type_bound caller instances seen cls (ITyVar v) = apfst (insert (op =) (v, cls))
      | add_type_bound caller instances seen cls (ty as (tyco `%% tys)) = fn bounds =>
          let
            val key = (cls, tyco);
            val previous = the_default [] (AList.lookup (op =) (!seen) key);
          in
            if member pointer_eq previous ty then bounds
            else
              let
                val _ = seen := AList.update (op =) (key, ty :: previous) (!seen);
                val add =
                  (case AList.lookup (op =) instances (instance_key cls tyco) of
                    SOME (repr, requirements) => add_requirements caller instances seen repr requirements tys
                  | NONE =>
                      if null (class_classparams cls) andalso is_none (class_syntax cls)
                      then fold (fn super =>
                        add_type_bound caller instances seen super ty) (direct_superclasses cls)
                      else add_residual ty cls);
              in add bounds end
          end
    and add_requirements caller instances seen callee (vs, predicates) tys =
      if length vs = length tys
      then fold (fn ((_, sort), ty) =>
        fold (fn cls => add_type_bound caller instances seen cls ty) sort) (vs ~~ tys)
        #> carry_predicates caller callee (map fst vs ~~ tys) predicates
      else I;

    (* Solve ordinary function and impl requirements together. Variable sorts
       range over a finite set; residual predicates circulate through recursive
       components only by renaming or by getting instantiated to closed types. *)
    fun close_bounds functions table predicates =
      let
        val instances = instance_bounds table predicates;
        fun propagate caller seen (callee, tys) =
          (case Code_Symbol.Table.lookup functions callee of
            SOME (vs, residuals) =>
              add_requirements caller instances seen callee (executable_sorts callee vs, residuals) tys
          | NONE => I);
        val functions' = fold (fn (sym, (_, _, calls)) =>
          let
            val seen = Unsynchronized.ref [];
            val (bounds, residuals) = fold (propagate sym seen) calls ([], []);
          in Code_Symbol.Table.map_entry sym (fn (vs, old) =>
            (merge_named_bounds bounds vs, fold (insert (op =)) residuals old)) end)
          polymorphic_functions functions;
        val (table', predicates') = split_list (map (fn (repr, ((cls, tyco), (vs, methods))) =>
          let
            val supers = map_filter (fn super =>
              Option.map snd (AList.lookup (op =) instances (instance_key super tyco)))
              (superclass_closure cls);
            val requirements = supers @ map_filter (Code_Symbol.Table.lookup functions' o snd) methods;
            val vs' = fold (merge_vs o fst) requirements vs;
            val key = instance_key cls tyco;
            val old = the_default [] (AList.lookup (op =) predicates key);
            val retained = fold (fn (source, ps) =>
              fold (insert (op =)) (rename_predicates source vs ps)) requirements old;
          in ((repr, ((cls, tyco), (vs', methods))), (key, retained)) end) table);
      in
        if Code_Symbol.Table.dest functions' = Code_Symbol.Table.dest functions andalso
            table' = table andalso predicates' = predicates
        then (functions', table', predicates')
        else close_bounds functions' table' predicates'
      end;
    val (function_bounds, inst_table, impl_predicates) = close_bounds
      (Code_Symbol.Table.make (map (apsnd (fn (_, seed, _) => (seed, []))) polymorphic_functions))
      inst_table_base [];
    fun operational_function_vs sym vs =
      the_default vs (Option.map fst (Code_Symbol.Table.lookup function_bounds sym));
    fun function_predicates sym =
      the_default [] (Option.map snd (Code_Symbol.Table.lookup function_bounds sym));
    val final_instance_bounds = instance_bounds inst_table impl_predicates;
    fun instance_predicates cls tyco vs =
      (case AList.lookup (op =) final_instance_bounds (instance_key cls tyco) of
        SOME (_, (shared, predicates)) => rename_predicates shared vs predicates
      | NONE => []);
    fun needs_specialized_function cls tyco sym =
      (case (Code_Symbol.Table.lookup function_bounds sym,
          AList.lookup (op =) final_instance_bounds (instance_key cls tyco)) of
        (SOME (own, own_predicates), SOME (_, (shared, shared_predicates))) =>
          length own = length shared andalso
            (exists (fn ((_, own_sort), (_, shared_sort)) =>
              let val implied = own_sort @ maps superclass_closure own_sort;
              in exists (not o member (op =) implied) shared_sort end) (own ~~ shared)
            orelse exists (not o member (op =) own_predicates)
              (rename_predicates shared own shared_predicates))
      | _ => false);

    val inst_method_lookup =
      maps (fn (_, ((cls, tyco), (_, methods))) =>
        map_filter (fn (cp, sym) =>
          if needs_specialized_function cls tyco sym then NONE
          else SOME (sym, (tyco, cp))) methods) inst_table_all;
    val inst_method_syms = map fst inst_method_lookup;
    val inst_method_index = Code_Symbol.Table.make inst_method_lookup;
    fun inst_method_info sym = Code_Symbol.Table.lookup inst_method_index sym;

    (** Constructor-backed instance methods. A class method whose `int`-style
        instance is realised by a `code_datatype` constructor — e.g. `0::int`,
        declared `code_datatype "0::int" Pos Neg` in HOL/Int.thy — reaches the
        backend as a NULLARY `Datatypecons` named like an instance method
        (`<class>_<tyco>_inst.<method>_<tyco>`, e.g. `Int.zero_int_inst.zero_int`),
        NOT as a `Fun`. So `inst_methods` (which scans only `Fun` nodes) misses it
        and no `impl Zero for Int` is reconstructed, even though `Int::zero()` is
        dispatched polymorphically (`of_bool::<Int>`). Detect those constructors so
        the instance impl is emitted with the constructor itself as the method body
        (`fn zero() -> Self { Int::ZeroInta }`) instead of a `panic!` stub.

        These are kept SEPARATE from `inst_method_lookup` on purpose: the symbol is
        a constructor, so its value/pattern sites must keep printing as
        `Int::ZeroInta` (handled by the `is_constr` branch of `print_app_expr`),
        never as a `Tyco::zero()` call. **)
    val constr_inst_data =
      let
        val all_classes = program_classes false;
        (* A constructor is nullary iff its parent datatype lists it with no
           field types — only such constructors realise a value-typed class
           method like `zero :: 'a`. *)
        fun is_nullary_constr parent const =
          (case Code_Symbol.Graph.get_node program (Type_Constructor parent) of
              Code_Thingol.Datatype (_, cos) =>
                (case AList.lookup (op =) (map (fn ((co, _), tys) => (co, tys)) cos) const of
                    SOME tys => null tys
                  | NONE => false)
            | _ => false)
          handle Code_Symbol.Graph.UNDEF _ => false;
      in
        map_filter (fn ((sym, stmt), _) =>
          case (sym, stmt) of
            (Constant const, Code_Thingol.Datatypecons parent) =>
              if not (is_nullary_constr parent const) then NONE
              else
                let
                  val hit = reconstructed_instance all_classes const
                in
                  case hit of
                    NONE => NONE
                  | SOME (cls, carrier, cp) =>
                      if carrier = parent andalso
                          member (op =) (map fst (class_classparams cls)) cp andalso
                          (needs_instance carrier cls orelse
                            exists (fn (_, ((child, tyco), _)) =>
                              canon_tyco carrier = canon_tyco tyco andalso
                              member (op =) (superclass_closure child) cls) inst_table)
                      then SOME (cls, parent, cp, sym) else NONE
                end
          | _ => NONE)
          stmt_list
      end;
    (** Map (classparam, tyco) -> the constructor that realises that method, so the
        Inst printer fills the method body with the constructor instead of a stub. **)
    val constr_method_lookup =
      map (fn (_, tyc, cp, sym) => ((cp, tyc), sym)) constr_inst_data;
    fun constr_method_of cp tyc = AList.lookup (op =) constr_method_lookup (cp, tyc);
    (** The (class, tyco) pairs realised by a constructor — emitted as instance
        impls (so the impl exists even when no superclass closure pulls it in) and
        treated as "provided" by the closure pass to avoid a duplicate stub. **)
    val constr_inst_ct = distinct (op =) (map (fn (cls, t, _, _) => (cls, t)) constr_inst_data);

    (** Superclass-closure completion. A reconstructed `impl C for T` obliges T to
        implement every superclass of C too (the trait hierarchy declares those as
        supertrait bounds). Isabelle only code-generates the instances reachable
        from the export root, so some superclass instances are absent — e.g.
        `impl Zero for Int` is missing because Int's zero is the constructor
        `Int::ZeroInta`, so no `zero` method is generated, yet `SemiringBits` &c.
        transitively require `Int: Zero`. Empty marker superclasses are already
        covered by the blanket impl emitted with each trait; the NON-EMPTY ones
        need a stub `impl S for T { fn m(..) { panic!() } }` (the method is
        unreachable, so the panic is dead). Compute those missing (class, tyco)
        pairs here and emit them next to T's datatype declaration. **)
    val closure_inst_data =
      let
        fun class_nonempty c =
          not (null (class_classparams c));
        val reconstructed_ct = distinct (op =) (map (fn (_, ((c, t), _)) => (c, t)) inst_table)
        (* A (class, Rust-type) is already provided either by a reconstructed Fun
           instance or by a constructor-backed one; the closure pass must not also
           stub it. Compared on canon_tyco so a mapped type (int/nat -> BigInt) is
           recognised as provided regardless of which HOL type reconstructed it. *)
        val provided_canon =
          distinct (op =)
            (map (fn (c, t) => (c, canon_tyco t)) (reconstructed_ct @ constr_inst_ct))
        fun datatype_vs t =
          (case Code_Symbol.Graph.get_node program (Type_Constructor t) of
              Code_Thingol.Datatype (vns, _) => map (fn v => (v, [])) vns
            | _ => [])
          handle Code_Symbol.Graph.UNDEF _ => [];
        (* A legality-only superclass impl must be available to every explicit
           descendant that requires it.  Taking an arbitrary instance of the
           same type imports unrelated sibling bounds, e.g. FullExhaustive into
           the Typerep impl needed by TermOf.

           Intersect the per-parameter guarantees of just those descendants,
           expanding superclass implications before intersecting.  Their bounds
           already include executable superclass requirements from inst_table;
           those common requirements must survive.  Each synthetic ancestor has
           at least the same inducing descendants, so this also respects chains
           of missing superclasses.  Reachable methods remain explicit impls and
           never pass through this legality-only calculation. *)
        fun implied_sort sort =
          distinct (op =) (maps (fn c => c :: superclass_closure c) sort);
        fun common_vs inherited vs =
          map2 (fn (v, sort) => fn (_, inherited_sort) =>
            (v, filter (member (op =) (implied_sort inherited_sort)) sort))
            vs inherited;
        fun minimal_sort sort =
          filter_out (fn c => exists (fn other =>
            member (op =) (superclass_closure other) c) sort) sort;
        fun vs_of_pair s t =
          (case map_filter (fn (_, ((c, tyco), (vs, _))) =>
              if canon_tyco tyco = canon_tyco t
                  andalso member (op =) (superclass_closure c) s
              then SOME vs else NONE) inst_table of
            [] => datatype_vs t
          | vs :: vss =>
              map (apsnd minimal_sort)
                (fold common_vs vss (map (apsnd implied_sort) vs)));
        val missing =
          maps (fn (c, t) =>
             map_filter (fn s =>
               if class_nonempty s andalso not (member (op =) provided_canon (s, canon_tyco t))
               then SOME (s, t) else NONE)
               (superclass_closure c))
             reconstructed_ct
        (* Constructor-backed instances are emitted here too (with the constructor
           filled in as the method body by the Inst printer), so the impl is
           present even when no superclass closure references it. Drop any that a
           Fun instance already reconstructs — that impl's stub pass fills the
           constructor body, and emitting it again would be a duplicate impl. *)
        val all_pairs0 =
          missing
          @ filter_out (fn (c, t) => member (op =) (map (fn (c', t') => (c', canon_tyco t')) reconstructed_ct) (c, canon_tyco t))
              constr_inst_ct
        (* Collapse pairs onto one impl per (class, Rust-type): two HOL types
           mapping to the same Rust type (int & nat -> BigInt) must not both emit a
           superclass stub `impl S for BigInt`. *)
        val all_pairs =
          let val ks = distinct (op =) (map (fn (s, t) => (s, canon_tyco t)) all_pairs0)
          in map (fn k => the (find_first (fn (s, t) => (s, canon_tyco t) = k) all_pairs0)) ks end
      in map (fn (s, t) => (s, t, vs_of_pair s t)) all_pairs end;

    (** Missing superclass implementations cannot consume a new output slot for
        an external mapped type (no Datas statement) or an abstract code type
        (one Datatype slot, no constructor slots). Choose one reconstructed
        instance of the same canonical Rust type as the unique output host. The
        host's Inst statement is later widened to an InstGroup containing both the
        executable impl and these legality-only superclass impls.  Grouping by the
        representative symbol prevents duplicate Rust impls when several missing
        superclasses belong to the same Rust type. **)
    val orphan_closure_hosts =
      let
        fun has_abstract_decl t =
          (case Code_Symbol.Graph.get_node program (Type_Constructor t) of
            Code_Thingol.Datatype (_, []) => true
          | _ => false)
          handle Code_Symbol.Graph.UNDEF _ => false;
        val orphan_insts =
          map (fn (cls, t, vs) => ((cls, t), (vs, [])))
            (filter (fn (_, t, _) =>
              is_some (tyco_syntax t) orelse has_abstract_decl t) closure_inst_data);
        val host_syms =
          distinct (op =) (map_filter (fn ((_, t), _) =>
            Option.map (fn (host_sym, _) => host_sym)
              (find_first (fn (_, ((_, host_t), _)) => canon_tyco host_t = canon_tyco t)
                inst_table)) orphan_insts);
        fun hosted_by host_sym =
          let
            val (_, ((_, host_t), _)) =
              the (find_first (fn (sym, _) => sym = host_sym) inst_table);
          in
            filter (fn ((_, t), _) => canon_tyco t = canon_tyco host_t) orphan_insts
          end;
      in map (fn host_sym => (host_sym, hosted_by host_sym)) host_syms end;

    (* build program *)
    val (reserved_types, { deresolver, hierarchical_program = rust_program }) =
      rust_program_of_program ctxt module_name (Name.make_context reserved_syms)
        identifiers (inst_method_syms, inst_table) operational_function_vs
        closure_inst_data orphan_closure_hosts exports program;


    (** Global lookup functions: query the program graph for type/class info. **)
    (** Look up a symbol's statement in the program graph, returning NoStmt on missing. 
    program: Code_Symbol.Graph of (key: Code_Symbol.T, ord: Code_Thingol.stmt) **)
    fun get_node program sym =         
      (Code_Symbol.Graph.get_node program sym) 
      handle (Code_Symbol.Graph.UNDEF x) => Code_Thingol.NoStmt

    (** Type-dependency and boxing queries use only the distinct names in a
        field type. Preserve their first-occurrence order without expanding
        shared type arguments before deduplication. Constructor names select
        physical-identity buckets; different applications in one bucket still
        contribute their complete children, including type-variable names. **)
    fun type_names ty =
      let
        val seen_types = Unsynchronized.ref Symtab.empty;
        val seen_names = Unsynchronized.ref Symtab.empty;
        fun add name names =
          if Symtab.defined (!seen_names) name then names
          else (seen_names := Symtab.update (name, ()) (!seen_names); name :: names);
        fun collect (ITyVar v) names = add v names
          | collect (ty as (tyco `%% tys)) names =
              let val nodes = the_default [] (Symtab.lookup (!seen_types) tyco) in
                if member pointer_eq nodes ty then names
                else
                  (seen_types := Symtab.update (tyco, ty :: nodes) (!seen_types);
                   fold collect tys (add tyco names))
              end;
      in rev (collect ty []) end;

    fun lookup_dependent_types_h program sym dpdncs =
      let 
        fun dest_types (Code_Thingol.Datatype (_(*vns*), cos)) = 
          cos  
          |> map (fn ((_, _), ityps) => ityps)
          |> List.concat
          |> map type_names
          |> List.concat
          |> distinct (op =)
          | dest_types _ = [] (*raise Fail ("dest_types: "^ print_debug_info_thingol_stmt x)*)
        val drct_dpdncs = dest_types (get_node program sym)
        val snd_dpdncs = drct_dpdncs@dpdncs 
          |> map (fn t => (Type_Constructor t)) 
          |> map (get_node program)
          |> map dest_types
          |> List.concat
          |> (fn l => l@drct_dpdncs@dpdncs)
          |> distinct (op =)
      in
        if (List.length dpdncs) = (List.length (snd_dpdncs))
        then dpdncs
        else lookup_dependent_types_h program sym snd_dpdncs
      end;
    fun lookup_dependent_types program sym = lookup_dependent_types_h program sym [];
    (** Whether type aty can transitively reach datatype co: either co is mentioned
        syntactically (incl. inside a type argument) or it lies in the recursive
        datatype-definition closure of some type aty mentions. Boxing on this
        predicate is conservative -- over-boxing only adds an indirection, whereas
        under-boxing yields an infinite-size Rust type (E0072). **)
    fun type_reaches co aty =
      let
        val hs = distinct (op =) (type_names aty)
        val reach = hs @ maps (lookup_dependent_types program o Type_Constructor) hs
      in member (op =) reach co end;
    (** Which fields of a data constructor need Box<>, decided on the
        constructor's POLYMORPHIC definition (looked up via the parent datatype),
        NOT any instantiated call-site domain: a generic field such as List's
        `Cons` head is a bare type variable and must never be boxed. The same
        per-field bool list drives both the enum declaration (type-level Box<...>)
        and term lowering (Box::new on construction; a field temporary plus
        explicit dereference on destruction), keeping the two consistent.
        Precomputed into box_table so the printer never reruns the type_reaches
        fixpoint. **)
    fun box_list_of_constr sym =
      (case get_node program sym of
        Code_Thingol.Datatypecons parent =>
          (case get_node program (Type_Constructor parent) of
            Code_Thingol.Datatype (_, cos) =>
              (case AList.lookup (op =) (map (fn ((co, _), tys) => (co, tys)) cos)
                     (case sym of Constant c => c | _ => "") of
                SOME poly_tys => map (type_reaches parent) poly_tys
              | NONE => [])
          | _ => [])
      | _ => []);
    val box_table =
      let
        val tab = fold (fn ((sym, stmt), _) =>
          (case (sym, stmt) of
            (Constant _, Code_Thingol.Datatypecons _) =>
              Code_Symbol.Table.update (sym, box_list_of_constr sym)
          | _ => I)) stmt_list Code_Symbol.Table.empty
      in fn sym => the_default [] (Code_Symbol.Table.lookup tab sym) end;
    (** Rust datatype parameters need a nonrecursive field witness. Merely
        occurring in T<A>, or in another member of a mutually recursive group,
        does not establish a use of A. Compute the least fixed point of witnessed
        parameters: a datatype application propagates only arguments whose
        corresponding declaration parameters already have a witness. This also
        handles recursion nested in containers and parameter permutations.

        Types without a generated datatype declaration (native tuples, functions,
        and other code_printing types) retain their ordinary argument uses.
        Unwitnessed parameters get the existing PhantomData representation.
        The single table is shared by declarations, constructions and patterns;
        declaration order keeps marker positions identical at all three sites. **)
    val phantom_table =
      let
        val datatypes = map_filter (fn ((sym, stmt), _) =>
          (case (sym, stmt) of
            (Type_Constructor tyco, Code_Thingol.Datatype data) => SOME (tyco, data)
          | _ => NONE)) stmt_list;
        val declarations = Symtab.make datatypes;
        (* A witness query follows only the parameter slots selected by this
           fixed-point approximation. Its physical-type and variable sets are
           fresh for every query: a later iteration may enable previously
           unwitnessed slots of the same shared type object. Keep the existing
           all-arguments fallback for native or arity-mismatched constructors. *)
        fun used_vars witnessed ty =
          let
            val seen_types = Unsynchronized.ref Symtab.empty;
            val seen_vars = Unsynchronized.ref Symtab.empty;
            fun collect (ITyVar v) vars =
                  if Symtab.defined (!seen_vars) v then vars
                  else (seen_vars := Symtab.update (v, ()) (!seen_vars); v :: vars)
              | collect (ty as (tyco `%% tys)) vars =
                  let val nodes = the_default [] (Symtab.lookup (!seen_types) tyco) in
                    if member pointer_eq nodes ty then vars
                    else
                      (seen_types := Symtab.update (tyco, ty :: nodes) (!seen_types);
                       (case Symtab.lookup declarations tyco of
                         SOME (vs, _) =>
                           if length vs = length tys then
                             fold (fn (v, ty) =>
                               if member (op =)
                                   (the_default [] (Symtab.lookup witnessed tyco)) v
                               then collect ty else I) (vs ~~ tys) vars
                           else fold collect tys vars
                       | NONE => fold collect tys vars))
                  end;
          in rev (collect ty []) end;
        fun close witnessed =
          let
            val next = Symtab.make (map (fn (tyco, (vs, cos)) =>
              let
                val used = maps (fn (_, tys) => maps (used_vars witnessed) tys) cos;
              in (tyco, filter (member (op =) used) vs) end) datatypes);
          in
            if Symtab.dest next = Symtab.dest witnessed then next else close next
          end;
        val witnessed = close (Symtab.make (map (fn (tyco, _) => (tyco, [])) datatypes));
        val tab = fold (fn (tyco, (vs, _)) =>
          Code_Symbol.Table.update (Type_Constructor tyco,
            filter_out (member (op =) (the_default [] (Symtab.lookup witnessed tyco))) vs))
          datatypes Code_Symbol.Table.empty;
      in fn sym => the_default [] (Code_Symbol.Table.lookup tab sym) end;
    (** Look up whether a constant is a data constructor; returns SOME parent_tyco or NONE. **)
    fun lookup_constant_typeco_gen program sym =
      let
        val stmt = get_node program sym
      in
        (case stmt
        of Code_Thingol.Datatypecons c => SOME c
          | _ => NONE)
      end handle Code_Symbol.Graph.UNDEF _ => NONE;
    val lookup_constant_typeco = lookup_constant_typeco_gen program;
    (** Polymorphic constructor fields together with their result datatype
        parameters.  The term-level IConst contains only instantiated dom/range;
        retaining this declaration template lets the printer propagate a caller's
        expected higher-order shape through native tuple and datatype syntax. **)
    fun lookup_constructor_fields sym =
      (case lookup_constant_typeco sym of
        SOME parent =>
          (case get_node program (Type_Constructor parent) of
            Code_Thingol.Datatype (vs, cos) =>
              Option.map (fn fields => (parent, vs, fields))
                (AList.lookup (op =)
                  (map (fn ((co, _), fields) => (Constant co, fields)) cos) sym)
          | _ => NONE)
      | NONE => NONE);
    fun lookup_datatype tyco =
      (case get_node program (Type_Constructor tyco) of
        Code_Thingol.Datatype data => SOME data
      | _ => NONE);
    fun is_single_constr sym =
      ((case lookup_constant_typeco sym of
        SOME parent =>
          (case get_node program (Type_Constructor parent) of
            Code_Thingol.Datatype (_, cos) => length cos = 1
          | _ => false)
      | NONE => false)
      handle Code_Symbol.Graph.UNDEF _ => false);
    (** Look up whether a constant is a function; returns SOME function signiture or NONE. **)    
    fun lookup_constant_fun_gen program sym = 
      let
        val stmt = get_node program sym
      in
        (case stmt 
        of Code_Thingol.Fun f => SOME f
          | _ => NONE)
      end; 
    val lookup_constant_fun = lookup_constant_fun_gen program;
    (* Target adaptation can remove a mapped constant's Fun/Datatypecons node.
       Recover constructor declarations from the code datatype metadata, and
       other already-unoverloaded constants from the declaration type checked by
       Code.check_decl_ty. Do not request executable certificates: a native
       mapping can intentionally remove constructors used by those unused code
       equations. Keep this metadata separate from executable equations and
       cache it per symbol. The typ conversion preserves shared compound nodes. *)
    val constant_decl_cache = Unsynchronized.ref Code_Symbol.Table.empty;
    fun code_decl_type c =
      let
        val thy = Proof_Context.theory_of ctxt;
        val raw_ty = Sign.the_const_type thy c;
        (* Inspect only the arrow spine here: Code's convenience constructor
           lookup first strips sorts over the entire (possibly shared) type. *)
        val ty =
          (case body_type raw_ty of
            Type (tyco, _) =>
              let
                val ((vs, constructors), _) = Code.get_type thy tyco;
              in (case AList.lookup (op =) constructors c of
                SOME (_, fields) => fields ---> Type (tyco, map TFree vs)
              | NONE => raw_ty) end
          | _ => raw_ty);
        val memo = Unsynchronized.ref Symtab.empty;
        (* Declaration variables are local substitution keys, distinct from
           instantiated Thingol variables. Preserve both the HOL variable kind
           and (for schematic variables) its index without flattening identities. *)
        fun convert (TFree (v, _)) = ITyVar ("syntax_free_" ^ v)
          | convert (TVar ((v, i), _)) =
              ITyVar ("syntax_var_" ^ string_of_int (size v) ^ "_" ^ v ^
                "_" ^ string_of_int i)
          | convert (ty as Type (tyco, args)) =
              (case AList.lookup pointer_eq
                  (the_default [] (Symtab.lookup (!memo) tyco)) ty of
                SOME result => result
              | NONE =>
                  let
                    val result = tyco `%% map convert args;
                    val _ = memo := Symtab.map_default (tyco, [])
                      (cons (ty, result)) (!memo);
                  in result end);
      in convert ty end;
    fun lookup_constant_decl sym =
      (case Code_Symbol.Table.lookup (!constant_decl_cache) sym of
        SOME result => result
      | NONE =>
          let
            val result =
              (case lookup_constant_fun sym of
                SOME (((_, ty), _), _) => SOME ty
              | NONE => (case sym of
                  Constant c => if is_some (const_syntax c)
                    then SOME (code_decl_type c) else NONE
                | _ => NONE));
            val _ = constant_decl_cache :=
              Code_Symbol.Table.update (sym, result) (!constant_decl_cache);
          in result end);
    (** Look up which class a class parameter (method) belongs to.
        Returns NONE for symbols that are not class parameters. **)
    fun lookup_method_class_gen program sym =
      (case get_node program sym
        of Code_Thingol.Classparam c => SOME c
         | _ => NONE)
    val lookup_method_class = lookup_method_class_gen program
    (** A class's own type variable and its full classparam list
        [(classparam_const, method_itype), ..]. NONE for non-class symbols.
        Lets the Inst printer complete an instance impl with stub bodies for
        methods that the instance does not code-generate (e.g. word's unused
        mask/set_bit/.. in semiring_bit_operations), which Rust would otherwise
        reject as an incomplete impl (E0046). **)
    fun lookup_class_methods_gen program class =
      (case get_node program (Type_Class class)
        of Code_Thingol.Class (v, (_, cps)) => SOME (v, cps)
         | _ => NONE)
    val lookup_class_methods = lookup_class_methods_gen program
      
    (** Compute module-level import dependencies.
        Module and item paths must come from the namespace deresolver so
        code_identifier remappings such as Nat/Power -> Arith are respected. **)
    val generated_top_modules =
      Code_Namespace.print_hierarchical {
        print_module = fn _ => fn base => fn _ => fn _ => base,
        print_stmt = fn _ => fn _ => "",
        lift_markup = K I } rust_program
      |> filter (fn s => s <> "")
      |> distinct (op =)
    val raw_modules = generated_top_modules

    fun fields s = String.fields (fn c => c = #".") s
    fun module_of_qualified_name s =
      (case List.rev (fields s) of
        _ :: rev_module => String.concatWith "." (List.rev rev_module)
      | [] => "")
    fun crate_path qual = "crate::" ^ String.concatWith "::" (fields qual)
    val generated_modules =
      fold (fn ((sym, _), _) => fn modules =>
        (case try (deresolver []) sym of
          SOME qual =>
            let val module = module_of_qualified_name qual
            in if module = "" then modules else insert (op =) module modules end
        | NONE => modules)) stmt_list []
    fun is_generated_module module =
      List.exists (fn module' => module' = module) generated_modules

    val module_local_bases =
      fold (fn ((sym, _), _) =>
        (case try (deresolver []) sym of
          SOME qual =>
            let
              val module = module_of_qualified_name qual
              val base = after_last_dot qual
            in
              if is_generated_module module
              then AList.map_default (op =) (module, []) (insert (op =) base)
              else I
            end
        | NONE => I)) stmt_list []

    fun import_syms_for_dep sym =
      (case inst_method_info sym of
        (* A call dispatched as `Tyco::method()` through a reconstructed instance
           needs the TRAIT in scope (Rust resolves the inherent/trait method only
           if the trait is imported), plus the receiver type. The dependency is
           recorded on the instance-method constant (which is itself suppressed),
           so neither would be imported by the constant alone. *)
        SOME (tyco, cp) =>
          (case lookup_method_class (Constant cp) of SOME c => [Type_Class c] | NONE => [])
          @ [Type_Constructor tyco]
      | NONE =>
          (case get_node program sym of
            Code_Thingol.Datatypecons parent => [Type_Constructor parent]
          | Code_Thingol.Classparam class => [Type_Class class]
          | _ => [sym]))

    fun emitted_import_symbol sym =
      (case (sym, get_node program sym) of
        (Constant const, stmt as Code_Thingol.Fun _) =>
          is_none (const_syntax const) andalso
          not (Code_Thingol.is_case stmt) andalso
          not (member (op =) inst_method_syms sym)
      | (Type_Constructor tyco, Code_Thingol.Datatype _) => is_none (tyco_syntax tyco)
      | (Type_Class class, Code_Thingol.Class _) => is_none (class_syntax class)
      | _ => false)

    fun import_candidate source_module sym =
      (* Guard on emitted_import_symbol FIRST: a code_printing-mapped symbol (e.g.
         Type_Constructor nat/int -> BigInt) has no program node, so calling
         deresolver on it would raise "Unknown statement name". *)
      if not (emitted_import_symbol sym) then NONE
      else
        let
          val qual = deresolver [] sym
          val segs = fields qual
        in
          (case segs of
            [_] => NONE
          | _ =>
              let
                val dep_module = module_of_qualified_name qual
                val base = after_last_dot qual
              in
                if dep_module <> source_module andalso is_generated_module dep_module
                then SOME (sym, qual, base, crate_path qual)
                else NONE
              end)
        end

    fun same_candidate ((_, qual1, _, _), (_, qual2, _, _)) = qual1 = qual2

    val module_import_candidates =
      let
        fun add_candidate module cand =
          AList.map_default (op =) (module, []) (insert same_candidate cand)
        fun add_sym_import source_module dep imports =
          (case import_candidate source_module dep of
            SOME cand => add_candidate source_module cand imports
          | NONE => imports)
        fun add_imports_for_sym (sym, children) imports =
          (case try (deresolver []) sym of
            SOME qual =>
              let
                val source_module = module_of_qualified_name qual
                val deps = maps import_syms_for_dep children
              in
                if is_generated_module source_module
                then fold (add_sym_import source_module) deps imports
                else imports
              end
          | NONE => imports)
      in
        fold add_imports_for_sym sym_dpdnc_list []
      end

    fun candidate_sym (sym, _, _, _) = sym
    val candidate_symbols = map (apsnd (map candidate_sym)) module_import_candidates
    fun candidate_crate_path (_, _, _, path) = path
    fun path_base path = List.last (String.tokens (fn c => c = #":") path)
    fun add_path path = Symtab.map_default (path_base path, []) (insert (op =) path)

    fun child_names "" = I
      | child_names name =
          let val parent = Long_Name.qualifier name in
            Symtab.map_default (parent, []) (insert (op =) (Long_Name.base_name name))
            #> child_names parent
          end
    val module_children = fold child_names generated_modules Symtab.empty
    fun occupied module base =
      member (op =) (these (AList.lookup (op =) module_local_bases module)) base orelse
      member (op =) (these (Symtab.lookup module_children module)) base

    (** Map a Code_Namespace resolved name to a Rust path. The deresolver returns
        a dot-separated name relative to the current module. Local names stay
        bare. Cross-module names use an imported short name only when that base
        name is unique in this module; otherwise they stay fully crate-qualified. **)
    fun modify_deresolver candidates resolve local_deresolver sym =
      (case fields (local_deresolver sym) of
        [base] => base
      | _ =>
          let val path = crate_path (deresolver [] sym) in
            if member (op =) candidates sym then resolve path else path
          end)

    (** Print a single statement within its module context. **)
    fun print_stmt prefix_fragments (sym, (export, stmt)) resolve =
      let
        val current_module = String.concatWith "." prefix_fragments
        val candidates = these (AList.lookup (op =) candidate_symbols current_module);
        fun is_constr_safe sym =
          (Code_Thingol.is_constr program sym
            handle Code_Symbol.Graph.UNDEF _ => false)
        (* Statement diagnostics are observational: a formatter or output-channel
           failure must not prevent serialization or replace its original exception.
           Build the bounded statement text once and reuse it in the crash report.
           Exn.result deliberately propagates interrupts, including cancellation. *)
        fun diagnostic_text make =
          (case Exn.result make () of
            Exn.Res text => text
          | Exn.Exn e => "<Thingol diagnostic unavailable: " ^ General.exnName e ^ ">");
        val sym_text = Lazy.lazy (fn () =>
          diagnostic_text (fn () => Code_Debug_Info.print_debug_info_sym sym));
        val stmt_text = Lazy.lazy (fn () =>
          diagnostic_text (fn () => Code_Debug_Info.print_debug_info_thingol_stmt (get_node program sym)));
        val _ = if getenv "AFP_RUST_QUIET" = "1" then Exn.Res ()
          else Exn.result (fn () => tracing ("[Thingol] " ^ Lazy.force sym_text ^ ": " ^ Lazy.force stmt_text)) ()
        (* A native type mapping can erase the distinction between two HOL
           instance carriers. Emitting just the first implementation would then
           silently redirect both dictionaries to one operation. Compare complete
           rendered impls, including signatures, bounds and every method, before
           allowing a shared slot. Fully qualified references give both candidates
           the same binding context even when their original modules differ.
           Exact agreement is deliberately conservative: algebraic equivalence
           or arbitrary custom syntax is not inferred from carrier names. *)
        fun validate_instance_aliases ((class, tyco), _) =
          let
            val candidates = filter (fn (_, ((other_class, other_tyco), _)) =>
              other_class = class andalso canon_tyco other_tyco = canon_tyco tyco)
              inst_table_all;
          in
            if length candidates < 2 then ()
            else
              let
                val canonical_print = print_rust_stmt
                  class_syntax tyco_syntax const_syntax (make_vars reserved_syms)
                  is_constr_safe (crate_path o deresolver [])
                  box_table phantom_table
                  lookup_constant_typeco lookup_constructor_fields lookup_datatype
                  is_single_constr lookup_constant_fun lookup_constant_decl lookup_method_class
                  inst_method_info lookup_class_methods constr_method_of
                  function_predicates instance_predicates;
                fun rendered (_, inst) =
                  Pretty.unformatted_string_of (#2 (Thread_Data.setmp runtime_names NONE
                    (canonical_print export) (Inst inst)));
                val bodies = map rendered candidates;
              in
                if forall (fn body => body = hd bodies) (tl bodies) then ()
                else error ("Rust target cannot merge distinct instances of class " ^
                  quote class ^ " for source types " ^
                  commas_quote (map (fn (_, ((_, t), _)) => t) candidates) ^
                  " into one Rust receiver: their generated implementations differ. " ^
                  "Use distinct target types (for numeric types, Rust_Source_BigInt_Setup).")
              end
          end;
        fun validate stmt =
          (case stmt of
            Inst inst => validate_instance_aliases inst
          | InstGroup insts => List.app validate_instance_aliases insts
          | With_Inst (_, inst) => validate inst
          | _ => ());
        val _ = validate stmt;
        val r = Exn.result (fn () =>
          (print_rust_stmt
            class_syntax tyco_syntax const_syntax (make_vars reserved_syms)
            is_constr_safe (modify_deresolver candidates resolve (deresolver prefix_fragments))
            box_table phantom_table
            lookup_constant_typeco lookup_constructor_fields lookup_datatype is_single_constr lookup_constant_fun
            lookup_constant_decl
            lookup_method_class inst_method_info lookup_class_methods constr_method_of
            function_predicates instance_predicates)
            export stmt
          |> apfst (K NONE)) ()
        val _ = Exn.result (fn () =>
          (case r of
            Exn.Exn e => warning ("RUST-STMT-CRASH at sym: " ^ Lazy.force sym_text
              ^ "\n  exn: " ^ General.exnMessage e
              ^ "\n  stmt: " ^ Lazy.force stmt_text)
          | _ => ())) ()
      in
        Exn.release r
      end;

    (** Print a module from statement bodies, resolve imports and wrap nested
        modules. Rust has no separate signature/declaration stream, so the first
        component of each statement result is deliberately ignored. **)
    fun print_module prefix_fragments base _ xs =
      let
        val current_module = String.concatWith "." prefix_fragments
        val candidates = these (AList.lookup (op =) module_import_candidates current_module)
        val paths = Unsynchronized.ref
          (fold (add_path o candidate_crate_path) candidates Symtab.empty)
        val needs_reprint = Unsynchronized.ref false
        fun safe path =
          let val base = path_base path in
            not (Name.is_declared reserved_types base orelse occupied current_module base) andalso
            Symtab.lookup (!paths) base = SOME [path]
          end
        fun resolve path = if safe path then path_base path else path
        (* Discover only adapted paths actually requested by syntax printers.
           Ordinary imports are already known. A newly discovered collision
           invalidates earlier short names only in this module. *)
        fun runtime path =
          let
            val base = path_base path
            val seen = these (Symtab.lookup (!paths) base)
          in
            if member (op =) seen path then ()
            else (if null seen then () else needs_reprint := true;
              paths := add_path path (!paths));
            resolve path
          end
        fun render () = map (fn print => snd (print resolve)) xs
        val first = Thread_Data.setmp runtime_names (SOME runtime) render ()
        val body = if !needs_reprint
          then Thread_Data.setmp runtime_names (SOME resolve) render () else first
        val crate_uses = Symtab.dest (!paths) |> maps snd
          |> filter (fn path => path <> heap_box andalso safe path) |> sort_strings
        val module_body = print_rust_module base [] crate_uses rust_includes body
        val rendered =
          if length prefix_fragments = 1 then module_body
          else rust_block (str ("pub mod " ^ base)) [module_body]
      in fn _ => (SOME [str base], rendered) end;

    (** Assemble final output: Cargo.toml + lib.rs + per-module .rs files.
        Unused modules get empty placeholder files to pass compilation. **)
    val ps = Code_Namespace.print_hierarchical {
        print_module = print_module, print_stmt = print_stmt,
        lift_markup = K I } rust_program |> map (fn print => print I);
    val modules = map fst ps
      |> map (fn (SOME [x]) => (Pretty.string_of x))
    val include_modules = map fst includes
    val all_modules = distinct (op =) (include_modules @ modules)
    val unused_modules = subtract (op =) modules raw_modules
    val include_srcs = map (fn (name, body) =>
      (["src", name ^ rust_extension],
        Pretty.chunks [str "// @isabelle2rust:raw_code_module", body])) includes
    val generated_srcs = ListPair.zip
      (map (fn x => ["src", x^rust_extension]) modules,
      map (rust_layout o snd) ps)
    val empty_mods = map (fn x => (pair
        (["src", x^rust_extension])
        (str "/*Empty module, added to pass compilition*/")))
      unused_modules
    fun rendered_sources_contain needle =
      exists (String.isSubstring needle o Pretty.string_of o snd)
        (include_srcs @ generated_srcs)
    val default_rust_dependencies =
      (if rendered_sources_contain "num_bigint" then
        "num-bigint = \"0.4.6\"\nnum-traits = \"0.2.19\""
      else if rendered_sources_contain "num_traits" then
        "num-traits = \"0.2.19\""
      else "") ^
      (if rendered_sources_contain "dashu_int" then
        "\ndashu-int = { version = \"=0.6.2\", default-features = false, features = [\"std\"] }"
      else "")
    val rust_dependencies =
      if rust_dependencies_override = "" then default_rust_dependencies
      else rust_dependencies_override
    val toml = pair
      (["Cargo.toml"])
      (Pretty.chunks2 ([
          Pretty.chunks ([str "[package]",
                str ("name = "^rust_module),
                str ("version = "^rust_version),
                str ("edition = "^rust_edition)]),
          Pretty.chunks ([str "[dependencies]", str rust_dependencies]),
          Pretty.chunks ([str "[lints.rust]", str rust_lints])
      ]))
	    val lib = pair
	      (["src", "lib.rs"])
	      (Pretty.chunks([
	        str (fold (fn s => (fn acc => ("pub mod "^s^";\n")^acc)) all_modules "" )
	      ]))
  in
    (Code_Target.Hierarchy (toml :: lib :: include_srcs @ generated_srcs @ empty_mods),
    try (deresolver []))
  end;

(** Wrapper: parse Isar arguments and invoke serialize_rust with defaults. **)
val serializer_rust : Code_Target.serializer =
  Code_Target.parse_args (Scan.succeed ()) #> K (serialize_rust "" "" "" "" "" [] print_rust_module print_rust_stmt ".rs");


(** Isar setup **)

(** Custom type syntax for "fun" type constructor:
    renders as "Rc<dyn Fn(A, B) -> C>" in Rust. **)
fun fn_trait_impl_syntax print_typ _ [ty1, ty2] =
  let
    val ts = extract_typ print_typ ("fun"`%%[ty1, ty2])
    val ret = List.last ts
    val params = List.take (ts, ((List.length ts) - 1))
  in
    rc_dyn_fn params ret
  end;

(** Register Rust as a code generation target in Isabelle.
    Sets up the serializer, Cargo-based checking, literal syntax, fun type
    printing, and reserved words. **)
val _ = Theory.setup
  (Code_Target.add_language
    (target, {serializer = serializer_rust, literals = literals_rust,
      (* `export_code ... checking Rust` exports the generated hierarchy as a
         complete Cargo crate directly into Isabelle's temporary check directory
         (Cargo.toml plus src/*.rs).  The check command therefore only has to
         run Cargo in that directory.  Select the stable toolchain explicitly
         and remove RUSTC_BOOTSTRAP so this check cannot accept unstable
         language features.  Large HOL stress exports routinely contain unused
         support items, so warnings remain suppressed. *)
      check = {env_var = "ISABELLE_CARGO",
        make_destination = I,
        make_command = fn _ =>
          "env -u RUSTC_BOOTSTRAP RUSTFLAGS=\"-Awarnings\" \"$ISABELLE_CARGO\" +1.94.0 build"},
      evaluation_args = []})
  #> Code_Target.set_printings (Type_Constructor ("fun",
    [(target, SOME (2, fn_trait_impl_syntax))]))
  (* Name allocation is shared by items, binders and their references. Reserve
     the strict Rust 2018/2024 keywords here as well, even for older editions,
     so HOL identifiers never become invalid declarations or call sites. *)
  #> fold (Code_Target.add_reserved target) [
    "async", "await", "dyn", "gen",
    "Self", "abstract", "alignof", "and", "any", "as", "assert", "become", 
    "begin", "box", "break","case", "chan", "class", "const", "constraint", 
    "continue", "crate", "default", "defer", "do", "done", "downto", 
    "else", "end", "enum", "exception", "extern", "extern crate", "external", 
    "fallthrough", "false", "final", "fn", "for", "fun", "func", "function", "functor", 
    "go", "goto", "if", "if let", "impl", "import", "in", "include", "inherit", 
    "initializer", "interface", "lazy", "let", "loop", "macro", "map", "match", "method", 
    "mod", "module", "move", "mut", "mutable", "new", "object", "of", "offsetof", "open", 
    "or", "override", "package", "priv", "private", "proc", "pub", "pure", "range", 
    "rec", "ref", "return", "select", "self", "sig", "sizeof", "static", "struct", 
    "super", "switch", "then", "to", "trait", "true", "try", "type", "typeof", "unsafe",
    "unsized", "use", "val", "var", "virtual", "when", "where", "while", "with", "yield"]
  #> fold (Code_Target.add_reserved target) ["failwith", "Z"]);

end; (*struct*)

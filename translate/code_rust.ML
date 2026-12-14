(*  Title:      translate/code_rust.ML
    Isabelle2Rust, Stage 1.  Signatures only.  See rule.md and spec.md.

    CODE_RUST is the existing public contract.  The remaining signatures
    describe private implementation boundaries.  No language is installed
    by loading this file.  In the implementation expose Code_Rust : CODE_RUST.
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


(** Target syntax.  Independent of the source language and of Pretty. **)

signature RUST_IR =
sig
  type ident = string
  datatype root = Relative | Crate | Absolute
  type path = root * ident list
  datatype spelling = Exact | Importable | Qualified | Prelude_Box
  type reference = {canonical: path, spelling: spelling}

  datatype side = Left | Right | Neither
  datatype position = Tail | Delimited | Condition | Callee
    | Operand of (int * side) option

  (* Only for registered syntax. Slots contain already translated children.
     The path parameter changes from reference to path during resolution. *)
  datatype ('p, 'a) fragment =
      Token of string
    | Ref of 'p
    | Slot of position * 'a
    | Break of int
    | Hardline
    | Group of int * ('p, 'a) fragment list

  datatype 'p ty =
      TyVar of ident
    | SelfTy
    | Infer
    | Never
    | Named of 'p * 'p ty list
    | TupleTy of 'p ty list
    | RcFn of 'p ty list * 'p ty
    | MappedTy of ('p, 'p ty) fragment

  datatype 'p bound = TraitBound of 'p | Static
  type 'p generic = ident * 'p bound list
  type 'p predicate = 'p ty * 'p bound list
  type 'p prototype =
    {name: ident, generics: 'p generic list, params: (ident * 'p ty) list,
     result: 'p ty, predicates: 'p predicate list}

  datatype 'p pat =
      Wild
    | Bind of ident
    | BoolPat of bool
    | TuplePat of 'p pat list
    | VariantPat of 'p * ident * 'p pat list
    | PhantomPat
    | MappedPat of ('p, 'p pat) fragment

  (* Split at each Rust call boundary. A Method carries its complete receiver.
     A closure is an Rc::new(move |...| ...). Its captures are outer Let nodes. *)
  datatype 'p expr =
      Var of ident
    | Literal of string
    | Tuple of 'p expr list
    | Variant of 'p * 'p ty list * ident * 'p expr list
    | Phantom of 'p ty option
    | BoxNew of 'p * 'p expr
    | Clone of 'p expr
    | Deref of 'p expr
    | Call of 'p * 'p ty list * 'p expr list
    | Method of 'p ty * 'p option * ident * 'p expr list
    | Invoke of 'p expr * 'p expr list
    | Closure of ('p pat * 'p ty) list * 'p ty option * 'p expr
    | Cast of 'p expr * 'p ty
    | If of 'p expr * 'p expr * 'p expr
    | Match of 'p expr * ('p pat * 'p expr) list
    | Block of 'p local_stmt list * 'p expr
    | Panic of string * 'p expr list
    | MappedExpr of ('p, 'p expr) fragment
    (* The following two forms also occur in the literal decoder. *)
    | DotCall of 'p expr * ident * 'p expr list
    | Binary of string * int * side * 'p expr * 'p expr
  and 'p local_stmt =
      Let of {mutable: bool, pat: 'p pat, value: 'p expr}
    | LocalFn of 'p definition
    | Eval of 'p expr
    | Assign of ident * 'p expr
    | WhileLet of 'p pat * 'p expr * 'p local_stmt list
  and 'p definition = Definition of
    {header: 'p prototype, body: 'p expr, compound_marker: bool}

  datatype import = Use of path | Glob of path | Anonymous of path
  datatype 'p item =
      Function of 'p definition
    | Enum of ident * ident list * (ident * 'p ty list) list
    | Struct of ident * ident list * 'p ty list
    | Trait of ident * 'p list * 'p prototype list
    | Impl of {generics: 'p generic list, trait: 'p, receiver: 'p ty,
        predicates: 'p predicate list, methods: 'p definition list,
        compound_marker: bool}
    | Submodule of 'p rust_module
  and 'p rust_module = Module of
    {name: ident, imports: import list, items: 'p item list}

  type manifest = {name: string, version: string, edition: string,
    dependencies: string list, lints: string list}
  datatype file = Cargo of manifest | Lib of ident list
    | Source of path rust_module | RawModule of string | EmptyModule
  type crate = (string list * file) list
end;


(** Thingol queries, global facts and lexical environments. **)

signature RUST_CONTEXT =
sig
  type sym = Code_Symbol.T
  type typ = Code_Thingol.itype
  type term = Code_Thingol.iterm
  type config =
    {module_name: string, reserved_syms: string list,
     identifiers: Code_Printer.identifiers, includes: (string * Pretty.T) list,
     class_syntax: string -> string option,
     tyco_syntax: string -> Code_Printer.tyco_syntax option,
     const_syntax: string -> Code_Printer.const_syntax option}

  datatype shape = V of string | App of string * shape list | Fn of shape list * shape
  type expected = {hol_type: typ, shape: shape}
  type bounds = {vars: (string * string list) list, residual: (typ * string) list}
  type equation = {pats: term list, rhs: term, theorem: thm option}
  type binding = {sym: sym, scheme: Code_Thingol.typscheme, eqs: equation list,
    arity: int, result: shape, bounds: bounds}
  type constructor = {sym: sym, parent: string, params: string list,
    fields: typ list, boxed: bool list, phantoms: string list}
  type class_decl = {name: string, self: string, supers: string list,
    methods: (string * typ) list}
  datatype implementation =
      Equations of binding | Native of Code_Thingol.const
    | Constructor of sym | Missing
  type method = {param: string, method_type: typ, arity: int, source: implementation}
  type instance = {class: string, tyco: string, bounds: bounds, methods: method list}
  datatype declaration =
      Fun of binding
    | ExceptionFn of sym * Code_Thingol.typscheme * int
    | Data of string * string list * constructor list
    | Class of class_decl
    | Instances of instance list
  type group = {host: sym, export: Code_Namespace.export, declarations: declaration list}

  datatype head = Ordinary of sym | Construct of constructor
    | Dispatch of {receiver: shape, class: string option, param: string}
    | PairSyntax | IfSyntax | AbortSyntax | Registered of string
  type call = {head: head, saturation: int, first: int, groups: int list,
    args: expected option list, result: shape, generics: shape option list}

  type context
  type scope
  val collect: Proof.context -> config -> Code_Thingol.program -> sym list -> context
  val namespaces: context -> (group, unit) Code_Namespace.hierarchical_program
  val deresolve: context -> string list -> sym -> string
  val config_of: context -> config
  val constructor_of: context -> sym -> constructor option
  val datatype_of: context -> string -> (string list * constructor list) option
  val binding_of: context -> sym -> binding option
  val class_of: context -> string -> class_decl option
  val alias_candidates: context -> instance -> instance list
  val native_tuple: context -> bool
  val candidates: context -> string list -> sym list
  val occupied: context -> string list -> string -> bool

  val erase: shape -> typ
  val default_shape: typ -> shape
  val instantiate: (string * shape) list -> typ -> typ -> shape
  val dictionary_shape: Code_Thingol.dict -> shape option
  val initial_scope: context -> string list -> term list -> scope
  val names_of: scope -> Code_Printer.var_ctxt
  val with_names: Code_Printer.var_ctxt -> scope -> scope
  val lookup: scope -> string -> string * expected
  val bind: string * string * expected -> scope -> scope
  val fresh: string -> scope -> string * scope
  val bind_pattern: context -> term * expected -> scope -> scope
  val selected: context -> scope -> term -> expected option
  val plan_call: context -> scope -> expected option ->
    Code_Thingol.const * term list -> call
end;


(** Target construction, including namespace and adaptation finalization. **)

signature RUST_LOWER =
sig
  structure C: RUST_CONTEXT
  structure R: RUST_IR

  type env = {ctxt: C.context, prefix: string list, scope: C.scope, theorem: thm option}
  type column = R.reference R.expr * C.expected
  type row = {scope: C.scope, equation: C.equation}
  datatype lambda_use = Value | Returned | Immediate
  type draft

  val lower_typ: C.context -> C.shape -> R.reference R.ty
  val lower_pat: env -> C.expected -> C.term ->
    R.reference R.pat * R.reference R.local_stmt list * C.scope
  val lower_term: env -> C.expected option -> C.term -> R.reference R.expr
  val lower_lambda: env -> lambda_use -> C.expected option -> C.term -> R.reference R.expr
  val lower_app: env -> C.expected option ->
    Code_Thingol.const * C.term list -> R.reference R.expr
  (* Each RHS inherits the result expectation. Columns type the scrutinees. *)
  val compile_match: env -> C.expected option -> column list -> row list ->
    R.reference R.expr -> R.reference R.expr
  val adapt: env -> {source: C.shape, target: C.shape} -> C.term ->
    R.reference R.expr
  val lower_def: env -> C.binding -> R.reference R.definition
  val lower_impl: env -> C.instance -> R.reference R.item
  val lower_stmt: C.context -> string list -> C.group -> R.reference R.item list
  val build: C.context -> draft
  val finish: C.context -> draft -> R.crate
  val rust_program_of_program: C.context -> R.crate
end;


(** Structural output only.  No access to C, name allocation or syntax callbacks. **)

signature RUST_PRINT =
sig
  structure R: RUST_IR
  val print_typ: R.path R.ty -> Pretty.T
  val print_pat: R.path R.pat -> Pretty.T
  val print_expr: R.position -> R.path R.expr -> Pretty.T
  val print_def: R.path R.definition -> Pretty.T
  val print_rust_stmt: R.path R.item -> Pretty.T
  val print_rust_module: R.path R.rust_module -> Pretty.T
  val print_file: R.file -> Pretty.T
  val print_crate: R.crate -> Code_Target.pretty_modules
end;


(** Generic serializer and Isar setup.  Keep these names private. **)

signature RUST_SERIALIZER =
sig
  structure Lower: RUST_LOWER
  structure Print: RUST_PRINT
  (* The manifest aliases already agree. Share the generative datatypes. *)
  sharing type Lower.R.root = Print.R.root
  sharing type Lower.R.spelling = Print.R.spelling
  sharing type Lower.R.side = Print.R.side
  sharing type Lower.R.position = Print.R.position
  sharing type Lower.R.fragment = Print.R.fragment
  sharing type Lower.R.ty = Print.R.ty
  sharing type Lower.R.bound = Print.R.bound
  sharing type Lower.R.pat = Print.R.pat
  sharing type Lower.R.expr = Print.R.expr
  sharing type Lower.R.local_stmt = Print.R.local_stmt
  sharing type Lower.R.definition = Print.R.definition
  sharing type Lower.R.import = Print.R.import
  sharing type Lower.R.item = Print.R.item
  sharing type Lower.R.rust_module = Print.R.rust_module
  sharing type Lower.R.file = Print.R.file

  val literals_rust: Code_Printer.literals
  val serialize_rust: Proof.context -> Lower.C.config -> Code_Thingol.program ->
    Code_Symbol.T list -> Code_Target.pretty_modules * (Code_Symbol.T -> string option)
  val serializer_rust: Code_Target.serializer
  val setup: theory -> theory
end;

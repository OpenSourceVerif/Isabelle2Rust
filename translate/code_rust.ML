(*  Title:      translate/code_rust.ML
    Isabelle2Rust, Stage 1.  Signatures only.  Loading this file installs no target.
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


(* Private outline for the body of Code_Rust : CODE_RUST. *)
signature RUST_BACKEND =
sig
  type sym = Code_Symbol.T
  type itype = Code_Thingol.itype
  type iterm = Code_Thingol.iterm

  (* H1. Each Fn marks one Rust call. Erasing the groups recovers the itype. *)
  datatype shape = V of string | App of string * shape list | Fn of shape list * shape

  (* Active equations only. The scheme includes inferred variable bounds.
     Predicates carry the remaining obligations on compound types. *)
  type equation = (iterm list * iterm) * thm option
  type binding = {name: string, scheme: Code_Thingol.typscheme,
    equations: equation list, result: shape, predicates: (itype * class) list}

  datatype method_body = Equations of binding | Native of Code_Thingol.const
    | Constructor of sym | Stub
  type method = {param: string, typ: itype, arity: int, body: method_body}

  (* A namespace slot may contain several declarations, including extra impls. *)
  datatype rust_stmt =
      Fun of binding
    | Exc of string * Code_Thingol.typscheme * int
    | Data of {tyco: string, params: string list, phantoms: string list,
        variants: (string * {typ: itype, boxed: bool} list) list}
    | Class of class * (string * ((class * class) list * (string * itype) list))
    | Impl of {class: class, tyco: string, vs: (string * sort) list,
        predicates: (itype * class) list, methods: method list}

  (* The configuration comes directly from Code_Target.serializer. *)
  type config =
    {module_name: string, reserved_syms: string list,
     identifiers: Code_Printer.identifiers, includes: (string * Pretty.T) list,
     class_syntax: string -> string option,
     tyco_syntax: string -> Code_Printer.tyco_syntax option,
     const_syntax: string -> Code_Printer.const_syntax option}
  type context
  val collect_context: Proof.context -> config -> Code_Thingol.program -> sym list -> context
  val rust_program_of_program: context ->
    {deresolver: string list -> sym -> string,
     hierarchical_program: (rust_stmt list, unit) Code_Namespace.hierarchical_program}

  (* A2, after the special syntax cases in M. Expand carries the total arity
     wanted by Code_Thingol.saturated_application. Apply splits the supplied
     arguments into one direct call and zero or more closure calls. *)
  type vars = Code_Printer.var_ctxt * shape Symtab.table
  datatype call_head = Direct of sym | Variant of sym
    | Method of {receiver: shape, trait: class option, param: string}
  datatype call_plan =
      Expand of int
    | Apply of {head: call_head, first: int, groups: int list,
        args: shape option list, tyargs: shape option list}
  val plan_application: context -> vars -> shape option ->
    Code_Thingol.const * iterm list -> call_plan

  (* As in code_ml.ML, print_term, print_app, print_bind and print_case
     are local to print_rust_stmt. The resolver is scoped to one module. *)
  val print_rust_stmt: context -> (sym -> string) ->
    sym * (Code_Namespace.export * rust_stmt list) -> Pretty.T
  val print_rust_module: {imports: string list, body: Pretty.T list} -> Pretty.T
  val serializer_rust: Code_Target.serializer
end;

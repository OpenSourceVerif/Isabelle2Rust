use isabelle2rust_optimize::stage2::{optimize, Options, Source};

fn input(module: &str, source: &str) -> Source {
    Source {
        module: module.into(),
        source: source.into(),
    }
}
fn only(source: &str, options: Options) -> String {
    optimize(vec![input("crate", source)], options)
        .unwrap()
        .files
        .remove(0)
        .source
}

#[test]
fn analysis_reports_binding_identity_and_move_without_writing_output() {
    let out = optimize(
        vec![input(
            "crate",
            "pub fn f(x:String)->(String,String){ (x.clone(),x.clone()) }",
        )],
        Options {
            analysis_only: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(out.files.is_empty());
    let sites = out.report["last_use"][0]["clone_sites_reverse_order"]
        .as_array()
        .unwrap();
    assert_eq!(sites.len(), 2);
    assert_eq!(sites[0]["decision"], "move");
    assert_eq!(sites[1]["decision"], "read on a continuation");
    assert_eq!(sites[0]["binding"], sites[1]["binding"]);
}

#[test]
fn function_values_and_opaque_callers_keep_the_public_interface() {
    let opaque =
        "// @isabelle2rust:raw_code_module\npub fn call(x: crate::D)->bool { crate::inspect(x) }";
    let program = optimize(vec![
        input("crate","pub mod raw; #[derive(Clone)] pub enum D { X(Box<bool>) } pub fn inspect(x:D)->bool {match x {D::X(_) => true}} pub fn addr()->fn(D)->bool {inspect}"),
        input("crate::raw",opaque)
    ],Options::default()).unwrap();
    assert_eq!(program.files[1].source, opaque);
    let text = &program.files[0].source;
    assert!(text.contains("fn inspect(x: D)"));
    assert!(text.contains("fn inspect_borrowed(x: &D)"));
}

#[test]
fn custom_clone_and_a_reference_alias_keep_the_materialization() {
    let text = only(
        "pub struct V(i32); impl Clone for V { fn clone(&self)->Self {V(self.0+1)} }
        pub fn f(x:V)->V{x.clone()} pub type R<'a>=&'a String;
        pub fn g(x:R<'_>)->String{x.clone()}",
        Options {
            disable_borrow: true,
            ..Options::default()
        },
    );
    assert_eq!(text.matches("x.clone()").count(), 2, "{text}");
}

#[test]
fn generic_call_returning_a_reference_remains_borrowed() {
    let text = only(
        "fn id<A>(x:A)->A{x} fn f(x:&String)->String {let y=id(x); y.clone()}",
        Options {
            disable_borrow: true,
            ..Options::default()
        },
    );
    assert!(text.contains("y.clone()"), "{text}");
}

#[test]
fn lexical_bindings_and_the_callee_loan_protect_distinct_reads() {
    let source = "use std::rc::Rc; fn sink(f:Rc<dyn Fn(i32)->i32>)->i32 { (*f)(2) }
        fn apply(f:Rc<dyn Fn(i32)->i32>)->i32 { (*f)(sink(f.clone())) }
        fn shadow(x:String)->(String,String) {({let x=x.clone(); x.clone()}, x.clone())}";
    let text = only(
        source,
        Options {
            disable_borrow: true,
            ..Options::default()
        },
    );
    assert!(text.contains("sink(f.clone())"), "{text}");
    assert_eq!(text.matches("x.clone()").count(), 1, "{text}");
}

#[test]
fn mutation_requires_equal_types_and_avoids_printed_name_capture() {
    let text = only(
        "fn different(x:u32)->(u32,bool){let n=x; let na=(n,true); na}
       fn capture(x:String)->String{let n=x.clone();let na=n.clone();{let n=x;na.clone()}}",
        Options {
            disable_borrow: true,
            ..Options::default()
        },
    );
    assert!(!text.contains("let mut n"), "{text}");
}

#[test]
fn copy_specializations_are_reachable_and_respect_the_switch() {
    let src="fn dup<T:Clone>(x:T)->(T,T){(x.clone(),x.clone())} pub fn use_it(x:u32)->(u32,u32){dup(x)}";
    let enabled = only(src, Options::default());
    let off = only(
        src,
        Options {
            disable_copy: true,
            ..Options::default()
        },
    );
    assert!(enabled.contains("fn dup_copy"), "{enabled}");
    assert!(enabled.contains("crate::dup_copy("), "{enabled}");
    assert!(!off.contains("dup_copy"));
}

#[test]
fn direct_crate_api_preserves_paths_and_uses_the_shared_symbol_table() {
    use rustlight::{
        parser::parse_crate, printer::print_crate, Bytes::List, RustLight::Option as Opt,
    };
    let sources = List::cons(
        (List::nil(), List::literal(b"pub mod other;")),
        List::cons(
            (
                List::cons(List::literal(b"other"), List::nil()),
                List::literal(b"pub fn f(x:String)->String{x.clone()}"),
            ),
            List::nil(),
        ),
    );
    let Opt::Some(input) = parse_crate(sources) else {
        panic!("expected package")
    };
    let (output, report) =
        isabelle2rust_optimize::stage2::optimize_crate(input, Options::default()).unwrap();
    let mut files = print_crate(output);
    let _ = files.pop().unwrap();
    let (mut path, mut bytes) = files.pop().unwrap();
    assert!(path.pop().is_some());
    let mut text = Vec::new();
    while let Some(b) = bytes.pop() {
        text.push(b);
    }
    assert!(!String::from_utf8(text).unwrap().contains(".clone()"));
    assert_eq!(report["functions"][0]["function"], "crate::other::f");
}

#[test]
fn match_coverage_retains_row_correlations_and_guards() {
    let src="fn partial(a:bool,b:bool)->bool{match (a,b){(true,true)=>true,(false,false)=>true,_=>panic!(\"non-exhaustive match\")}}
        fn full(a:bool,b:bool)->bool{match (a,b){(true,true)=>true,(false,false)=>true,(false,true)=>false,(true,false)=>false,_=>panic!(\"non-exhaustive match\")}}
        fn guarded(a:bool)->bool{match a{true if a=>true,false=>false,_=>panic!(\"non-exhaustive match\")}}";
    let text = only(src, Options::default());
    assert_eq!(text.matches("non-exhaustive match").count(), 2, "{text}");
}

#[test]
fn copy_variants_can_be_kept_explicitly_and_pruned_by_default() {
    let src = "fn dup<T:Clone>(x:T)->(T,T){(x.clone(),x.clone())}";
    assert!(only(
        src,
        Options {
            keep_unused_copy: true,
            ..Options::default()
        }
    )
    .contains("fn dup_copy"));
    assert!(!only(src, Options::default()).contains("fn dup_copy"));
}

#[test]
fn raw_declarations_do_not_grant_unmaterialized_copy() {
    let pkg = optimize(
        vec![
            input(
                "crate",
                "pub mod data; pub fn twice(x:data::D)->(data::D,data::D){(x.clone(),x.clone())}",
            ),
            input(
                "crate::data",
                "// @isabelle2rust:raw_code_module\n#[derive(Clone)] pub struct D(pub bool);",
            ),
        ],
        Options {
            disable_borrow: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(pkg.files[0].source.matches("x.clone()").count(), 1);
}

#[test]
fn closure_capture_aliases_fold_only_without_shadowing() {
    let src="use std::rc::Rc; fn f(n:String)->Rc<dyn Fn()->String> {let cap=n;Rc::new(move ||cap.clone())}
             fn g(n:String)->Rc<dyn Fn(String)->String> {let cap=n;Rc::new(move |n:String|cap.clone())}";
    let text = only(
        src,
        Options {
            disable_borrow: true,
            ..Options::default()
        },
    );
    assert_eq!(text.matches("let cap = n").count(), 1, "{text}");
}

#[test]
fn nested_lexical_functions_do_not_resolve_to_an_unrelated_package_function() {
    let code="fn pick(x:String)->i32{0} fn f(x:String)->String{fn pick(x:String)->String{x.clone()}pick(x)}";
    let text = only(code, Options::default());
    assert!(
        text.contains("fn pick(x: String) -> String { x }"),
        "{text}"
    );
    assert!(text.contains("pick(x)"), "{text}");
}

#[test]
fn borrowed_recursive_lookup_transfers_only_the_selected_payload() {
    let source = "pub enum L<A> {Nil, Cons(A,Box<L<A>>)}
        pub fn nth<A:Clone>(x:L<A>, n:usize)->A { match x {
        L::Cons(v,p)=> {let xs=*p; if n==0 {v.clone()}else{nth(xs,n-1)}}, L::Nil=>panic!() } }";
    let out = only(source, Options::default());
    assert!(out.contains("fn nth_borrowed"), "{out}");
    assert!(!out.contains("xs.clone()"), "{out}");
    assert!(out.contains("(*v).clone()"), "{out}");
}

#[test]
fn immediate_and_escaping_closures_have_different_borrow_lifetimes() {
    let src = "use std::rc::Rc; #[derive(Clone)] pub enum Tree { Leaf(Box<i32>) }
        fn inspect(t:Tree)->bool {match t{Tree::Leaf(_)=>true}}
        fn now(t:Tree)->bool {(move ||inspect(t.clone()))()}
        fn later(t:Tree)->Rc<dyn Fn()->bool> {Rc::new(move ||inspect(t.clone()))}";
    let out = only(src, Options::default());
    assert!(out.contains("fn now(t: &Tree)"), "{out}");
    assert!(out.contains("fn later(t: Tree)"), "{out}");
}

#[test]
fn imports_follow_local_submodules_and_transitive_reexports() {
    let result = optimize(vec![
        input("crate", "pub mod outer; pub mod facade; use crate::facade::*; fn call(x:i32)->i32 {view(x)}"),
        input("crate::outer", "pub mod inner; pub use inner::id as view;"),
        input("crate::outer::inner", "pub fn id(x:i32)->i32{x}"),
        input("crate::facade", "pub use super::outer::view;"),
    ], Options { analysis_only: true, ..Options::default() }).unwrap();
    let call = result.report["functions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["function"] == "crate::call")
        .unwrap();
    assert_eq!(call["calls"][0]["target"], "crate::outer::inner::id");
}

#[test]
fn borrowed_comparisons_do_not_clone_their_operands() {
    let out = only(
        "pub fn equal<T:Clone+PartialEq>(a:T,b:T)->bool{a==b}",
        Options::default(),
    );
    assert!(out.contains("fn equal_borrowed"), "{out}");
    assert!(!out.contains(".clone()"), "{out}");
}

#[test]
fn structural_cleanup_runs_on_the_generated_ast() {
    let out = only(
        "use std::rc::Rc;
        fn choose(a:bool)->bool {let b=if a {false}else{true}; b}
        fn pure<T>(x:T)->T where T:Clone+'static {x}
        fn first<A>(f:Rc<dyn Fn(Rc<dyn Fn(A)->(A,A)>,A)->(A,A)>){}
        fn second<B>(g:Rc<dyn Fn(Rc<dyn Fn(B)->(B,B)>,B)->(B,B)>){}
    ",
        Options::default(),
    );
    assert!(out.contains("-> bool { !a }"), "{out}");
    assert!(out.contains("fn pure<T>(x: T) -> T { x }"), "{out}");
    assert_eq!(out.matches("type I2rComplexTypeH").count(), 1, "{out}");
}

#[test]
fn inferred_constructor_arguments_reach_tuple_result_bindings() {
    let source = "#[derive(Clone)] pub enum L<A>{Nil,Cons(A,Box<L<A>>)}
        fn split<A:Clone>(l:L<A>)->(A,L<A>){match l{L::Cons(x,y)=>(x,*y),_=>panic!()}}
        pub fn walk<A:Clone>(l:L<A>)->L<A>{match l{L::Cons(x,y)=>{
          match split(L::Cons(x,Box::new(*y))){(h,t)=>L::Cons(h.clone(),Box::new(walk(t.clone())))}
        },_=>L::Nil}}";
    let result = only(
        source,
        Options {
            disable_borrow: true,
            ..Options::default()
        },
    );
    // Unrestricted public A can implement Clone with observable effects.
    assert!(
        result.contains("t.clone()") && result.contains("h.clone()"),
        "{result}"
    );
    let concrete = source.replace("walk<A:Clone>(l:L<A>)->L<A>", "walk(l:L<i32>)->L<i32>");
    let result = only(
        &concrete,
        Options {
            disable_borrow: true,
            ..Options::default()
        },
    );
    assert!(!result.contains("t.clone()"), "{result}");
    assert!(!result.contains("h.clone()"), "{result}");
}

#[test]
fn mixed_tuple_match_exposes_a_public_shared_list_parameter() {
    let result = only(
        "#[derive(Clone)] pub enum L{Nil,Next(Box<L>)}
        pub fn length(n:usize,x:L)->usize{match (n,x){(n,L::Nil)=>n,
        (n,L::Next(p))=>{let tail=*p;length(n+1,tail.clone())}}}",
        Options::default(),
    );
    assert!(
        result.contains("pub fn length_borrowed(n: usize, x: &L)"),
        "{result}"
    );
    assert!(result.contains("pub fn length(n: usize, x: L)"), "{result}");
    assert!(!result.contains("tail.clone()"), "{result}");
}

#[test]
fn an_observed_local_reference_protects_the_owner_until_its_last_read() {
    let options = Options {
        disable_borrow: true,
        ..Options::default()
    };
    let after = only(
        "pub fn f(x:String)->(usize,String){let n={let r=&x;r.len()};(n,x.clone())}",
        options,
    );
    let before = only(
        "pub fn f(x:String)->(String,usize){let r=&x;(x.clone(),r.len())}",
        options,
    );
    let escape = only("fn read(r:&String)->&String{r} pub fn f(x:String)->(String,usize){let r=&x;let a=read(r);(x.clone(),a.len())}", options);
    assert!(!after.contains("x.clone()"), "{after}");
    assert!(before.contains("x.clone()"), "{before}");
    assert!(escape.contains("x.clone()"), "{escape}");
}

#[test]
fn a_mutable_owned_accumulator_keeps_its_input() {
    let code = "#[derive(Clone)] pub enum Nat { Z, S(Box<Nat>) }
        pub fn grow(n:Nat)->Nat{let mut x=n;x=Nat::S(Box::new(x));x}";
    let result = only(code, Options::default());
    assert!(!result.contains("grow_borrowed"), "{result}");
    assert!(!result.contains(".clone()"), "{result}");
}

#[test]
fn matching_a_box_in_a_borrowed_node_inspects_its_contents() {
    let code = "#[derive(Clone)] pub enum Tree { Leaf, Pair(Box<Tree>,Box<Tree>) }
        pub fn left_leaf(t:Tree)->bool{match t{Tree::Leaf=>true,
        Tree::Pair(l,_)=>match *l{Tree::Leaf=>true,_=>false}}}";
    let result = only(code, Options::default());
    assert!(result.contains("fn left_leaf_borrowed"), "{result}");
    assert!(!result.contains(".clone()"), "{result}");
}

#[test]
fn overlapping_borrow_and_move_retain_the_temporary() {
    let code = "#[derive(Clone)] pub enum Nat { Z, S(Box<Nat>) }
        pub fn plus(n:Nat,m:Nat)->Nat {match n {Nat::Z=>m,Nat::S(p)=>Nat::S(Box::new(plus(*p,m)))}}
        pub fn twice(x:Nat)->Nat {plus(x.clone(),x)}";
    let result = only(code, Options::default());
    assert!(result.contains("fn plus_borrowed"), "{result}");
    assert!(result.contains("plus_borrowed(&x.clone(), x)"), "{result}");
}

#[test]
fn generic_unit_patterns_and_values_keep_their_type_arguments() {
    let src = "#[derive(Clone)] pub enum L<T>{Nil,Cons(T,Box<L<T>>)}
        pub fn change<T:Clone>(a:L<T>)->L<bool> {match a{
        L::<T>::Nil=>L::<bool>::Nil,L::Cons(_,t)=>change(*t)}}";
    let pkg = optimize(vec![input("crate", src)], Options::default()).unwrap();
    assert_eq!(pkg.files[0].raw, 0);
    assert!(pkg.files[0].source.contains("L::<T>::Nil"));
    assert!(pkg.files[0].source.contains("L::<bool>::Nil"));
}

#[test]
fn raw_copy_evidence_requires_an_unconditional_trivial_clone() {
    let raw = "// @isabelle2rust:raw_code_module\nuse std::marker::PhantomData;
        pub struct Token<T>{value:u64,marker:PhantomData<T>}
        impl<T> Copy for Token<T>{} impl<T> Clone for Token<T>{fn clone(&self)->Self{*self}}
        pub struct Odd(pub u64); impl Copy for Odd{}
        impl Clone for Odd{fn clone(&self)->Self{Odd(self.0+1)}}";
    let code = "pub mod raw; pub fn token<T>(a:raw::Token<T>)->raw::Token<T>{a.clone()}
        pub fn odd(a:raw::Odd)->raw::Odd{a.clone()}";
    let pkg = optimize(
        vec![input("crate", code), input("crate::raw", raw)],
        Options::default(),
    )
    .unwrap();
    assert_eq!(pkg.files[1].source, raw);
    assert_eq!(
        pkg.files[0].source.matches("a.clone()").count(),
        1,
        "{}",
        pkg.files[0].source
    );
}

fn hol() -> Options {
    Options {
        hol_values: true,
        ..Options::default()
    }
}

#[test]
fn closed_export_rewrites_in_place_but_respects_function_values() {
    let src = "#[derive(Clone)] pub enum T{P(bool,String)}
        pub fn read(x:T)->bool {match x{T::P(b,_)=>b}}
        pub fn caller(x:T)->bool {read(x.clone())}";
    let closed = only(src, hol());
    assert!(
        closed.contains("fn read(x: &T)") && !closed.contains("_borrowed"),
        "{closed}"
    );
    let open = only(src, Options::default());
    assert!(
        open.contains("fn read(x: T)") && open.contains("fn read_borrowed"),
        "{open}"
    );
    let pinned = only(&format!("{src} pub fn addr()->fn(T)->bool{{read}}"), hol());
    assert!(
        pinned.contains("fn read(x: T)") && pinned.contains("fn read_borrowed"),
        "{pinned}"
    );
    assert!(optimize(
        vec![input("crate", src)],
        Options {
            preserve_api: true,
            ..hol()
        }
    )
    .is_err());
}

#[test]
fn closed_export_respects_a_renamed_call_from_an_opaque_module() {
    let text="// @isabelle2rust:raw_code_module\nuse crate::read as inspect; pub fn call(t: crate::T) -> bool { inspect(t) }";
    let files=optimize(vec![input("crate","pub mod raw; #[derive(Clone)] pub enum T{P(bool,String)} pub fn read(x:T)->bool{match x{T::P(b,_)=>b}}"),input("crate::raw",text)],hol()).unwrap().files;
    assert_eq!(files[1].source, text);
    assert!(
        files[0].source.contains("fn read(x: T)"),
        "{}",
        files[0].source
    );
}

#[test]
fn closed_generics_reborrow_the_spine_and_materialize_only_the_payload() {
    let src="#[derive(Clone)] pub enum L<A>{Nil,Cons(A,Box<L<A>>)}
        pub fn nth<A:Clone>(x:L<A>, n:usize)->A { match x {
        L::Cons(v,p)=> {let xs=*p; if n==0 {v.clone()}else{nth(xs.clone(),n-1)}}, L::Nil=>panic!() } }";
    let text = only(src, hol());
    assert!(
        text.contains("x: &L<A>") && text.contains("(*v).clone()"),
        "{text}"
    );
    assert_eq!(text.matches(".clone()").count(), 1, "{text}");
    let generic = "pub fn take<T:Clone>(x:T)->T{x.clone()}";
    assert!(only(generic, Options::default()).contains("x.clone()"));
    assert!(!only(generic, hol()).contains("x.clone()"));
}

#[test]
fn local_call_only_capture_borrows_until_the_owner_moves() {
    let src="#[derive(Clone)] pub enum Tree{Leaf(bool),Node(Box<Tree>)}
        fn read(t:Tree)->bool{match t{Tree::Leaf(b)=>b,Tree::Node(_)=>false}}
        pub fn twice(t:Tree)->(bool,Tree){let cap=t.clone();let f=move ||read(cap.clone());(f()&&f(),t)}";
    let text = only(src, Options::default());
    assert!(
        text.contains("let cap = &t;") && !text.contains("_borrowed"),
        "{text}"
    );
    assert!(only(
        src,
        Options {
            disable_closure: true,
            ..Options::default()
        }
    )
    .contains("let cap = t.clone()"));
    let moved = src
        .replace("(bool,Tree)", "(Tree,bool)")
        .replace("(f()&&f(),t)", "(t,f()&&f())");
    assert!(only(&moved, Options::default()).contains("let cap = t.clone()"));
}

#[test]
fn an_immediately_called_rc_can_borrow_a_capture_and_return_the_owner() {
    let text=only("use std::rc::Rc;
        #[derive(Clone)] pub enum Tree{Leaf(bool),Node(Box<Tree>)}
        fn read(t:Tree)->bool {match t{Tree::Leaf(b)=>b,Tree::Node(_)=>false}}
        pub fn now(t:Tree)->(bool,Tree){((*{let cap=t.clone();Rc::new(move |_:bool|read(cap.clone()))})(true),t.clone())}",Options::default());
    assert!(
        text.contains("let cap = &t;") && !text.contains(".clone()"),
        "{text}"
    );
}

#[test]
fn symbol_remapping_preserves_spelling_and_tuple_indices() {
    let source = "#[derive(Clone)] pub enum A{K(bool)}
        pub fn prefill(a:A)->A {a}
        pub fn view<'a>(pair:&'a (bool,String))->&'a String {&pair.1}";
    let text = only(source, Options::default());
    assert!(
        text.contains("pair.1") && text.contains("fn view<'a>"),
        "{text}"
    );
}

#[test]
fn qualified_opaque_calls_through_reexports_pin_the_abi() {
    let opaque =
        "// @isabelle2rust:raw_code_module\npub fn call(x: crate::T)->bool{crate::api::inspect(x)}";
    let files=optimize(vec![input("crate","pub mod raw; #[derive(Clone)] pub enum T{P(bool,String)}
            pub mod api{pub use crate::read as inspect;} pub fn read(t:T)->bool{match t{T::P(b,_)=>b}}"),
            input("crate::raw",opaque)],hol()).unwrap().files;
    assert!(
        files[0].source.contains("fn read(t: T)"),
        "{}",
        files[0].source
    );
}

#[test]
fn hol_total_prefix_removes_computed_and_patterned_fallbacks() {
    let src = r#"
        fn eq(a:bool,b:bool)->bool {match (a,b) {
            (x,true)=>x,(x,false)=>!x,(true,y)=>y,(false,y)=>!y
        }}
        fn read(x:bool)->bool {match x {
            true=>false,false=>true,_=>eq(x, x)
        }}
    "#;
    let out = only(src, hol());
    assert!(
        !out.contains("=> eq(") && !out.contains("(true, y)"),
        "{out}"
    );
    for options in [
        Options::default(),
        Options {
            disable_match_cleanup: true,
            ..hol()
        },
    ] {
        let out = only(src, options);
        assert!(
            out.contains("eq(x, x)") && out.contains("(true, y)"),
            "{out}"
        );
    }
}

#[test]
fn hol_pattern_evidence_does_not_require_a_generic_call_result() {
    let src = r#"
        pub enum L<A> { Nil, Cons(A,Box<L<A>>) }
        pub trait Input: Sized { fn input() -> L<Self>; fn pair() -> (Self,Self); }
        pub fn complete<A: Input>() -> bool {match <A as Input>::input() {
            L::Nil => false, L::Cons(_,_) => true,
            _ => panic!("non-exhaustive match")
        }}
        pub fn pair<A: Input>() -> A {match <A as Input>::pair() {
            (a,_) => a, _ => panic!("non-exhaustive match")
        }}
    "#;
    let out = only(src, hol());
    assert!(!out.contains("non-exhaustive match"), "{out}");
    for partial in [
        src.replace("L::Cons(_,_)", "L::Cons(_,_) if false"),
        src.replace("L::Nil => false,", ""),
    ] {
        let out = only(&partial, hol());
        assert_eq!(out.matches("non-exhaustive match").count(), 1, "{out}");
    }
}

#[test]
fn hol_retains_reachable_fallbacks_and_mixed_predicates() {
    let src = r#"
        pub enum Maybe { None, Some(bool) }
        fn partial(a:Maybe)->bool {match a {
            Maybe::Some(true)=>true, Maybe::None=>false, _=>panic!("non-exhaustive match")
        }}
        fn correlated(a:bool,b:bool)->bool{match (a,b){
            (true,true)=>true, (false,false)=>true, _=>panic!("non-exhaustive match")
        }}
        fn bounded<T>(x:T)->T where T:Clone+PartialEq { if x==x {x.clone()} else {x} }
        fn mixed<T>(x:T)->T where T:Clone, (T,T):PartialEq {x.clone()}
    "#;
    let out = only(src, hol());
    assert_eq!(out.matches("non-exhaustive match").count(), 2, "{out}");
    assert!(
        out.contains("bounded<T:") && out.contains("PartialEq") && out.contains("where"),
        "{out}"
    );
}

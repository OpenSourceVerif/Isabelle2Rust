//! Compile emitted text as a library. The caller is a separate crate.
use isabelle2rust_optimize::stage2::{optimize, roundtrip, Options, Source};
use std::{fs, process::Command};

fn input(s: &str) -> Vec<Source> {
    vec![Source {
        module: "crate".into(),
        source: s.into(),
    }]
}
fn emit(s: &str, opts: Options) -> String {
    let pkg = optimize(input(s), opts).unwrap();
    assert!(pkg.files[0].parsed > 0, "{s}");
    pkg.files[0].source.clone()
}
fn closed() -> Options {
    Options {
        hol_values: true,
        ..Options::default()
    }
}
fn run(name: &str, s: &str, caller: &str) {
    let temp = std::env::temp_dir().join(format!("stage2-{}-{name}", std::process::id()));
    fs::create_dir_all(&temp).unwrap();
    fs::write(temp.join("lib.rs"), s).unwrap();
    fs::write(
        temp.join("caller.rs"),
        format!("use tested::*;\nfn main(){{ {caller} }}"),
    )
    .unwrap();
    for args in [
        &["--crate-type=lib", "--crate-name=tested", "lib.rs"][..],
        &["--extern", "tested=libtested.rlib", "caller.rs"][..],
    ] {
        let out = Command::new("rustc")
            .current_dir(&temp)
            .arg("--edition=2024")
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{s}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    assert!(Command::new(temp.join("caller"))
        .status()
        .unwrap()
        .success());
    fs::remove_dir_all(temp).unwrap();
}

#[test]
fn exported_user_copy_is_not_marker_copy() {
    for opts in [Options::default(), closed()] {
        let s = emit(include_str!("gaps/Gap_Copy.rs"), opts);
        assert!(
            s.contains("::std::marker::Copy") && s.contains("dup_copy"),
            "{s}"
        );
        run("user_copy", &s, "assert_eq!(call_dup(true),(true,true));");
        let t = emit(include_str!("gaps/Gap_Trait.rs"), opts);
        assert!(t.contains("a.clone()"), "{t}");
        run("user_bound",&t,"#[derive(Clone)] struct T; impl tested::Copy for T {fn copy_element(x:T)->T{x}} let _=twice_copy(T);");
    }
}

#[test]
fn trait_identity_survives_imports_and_shadowed_roots() {
    for prefix in [
        "pub trait Copy {type Output;}",
        "pub mod other {pub trait Copy {}} pub use other::Copy;",
        "pub mod other {pub trait Local {}} use other::Local as Copy;",
        "pub mod other {pub trait Copy {}} use other::*;",
        "pub mod std {pub mod marker {pub trait Copy {}}} use crate::std::marker::Copy;",
    ] {
        let s = emit(
            &format!("{prefix} pub fn use_twice<A:Clone+Copy>(x:A)->(A,A){{(x.clone(),x)}}"),
            closed(),
        );
        assert!(s.contains("x.clone()"), "{s}");
    }
    for (prefix, t) in [
        ("use std::marker::Copy as Value;", "Value"),
        ("", "core::marker::Copy"),
        ("", "::std::marker::Copy"),
    ] {
        let s = emit(
            &format!("{prefix} pub fn f<A:Clone+{t}>(x:A)->(A,A){{(x.clone(),x)}}"),
            closed(),
        );
        assert!(!s.contains("x.clone()"), "{s}");
    }
}

#[test]
fn observable_fields_are_not_elided() {
    let src = r#"use std::rc::Rc;
    use std::sync::atomic::{AtomicUsize,Ordering};
    pub static COUNT: AtomicUsize=AtomicUsize::new(0);
    pub struct E(pub u8);
    impl Clone for E {fn clone(&self)->Self {COUNT.fetch_add(1,Ordering::SeqCst);E(self.0+1)}}
    pub type Packed=Box<E>;
    #[derive(Clone)] pub struct O(pub (Packed,u8));
    pub fn go(o:O)->O{o.clone()}
    #[derive(Clone)] pub struct R(pub Rc<u32>);
    pub fn observe(x:R)->(R,usize){let y=x.clone();(y.clone(),Rc::strong_count(&x.0))}"#;
    for opts in [
        Options::default(),
        closed(),
        Options {
            preserve_api: true,
            ..Options::default()
        },
    ] {
        let s = emit(src, opts);
        run(
            "observable",
            &s,
            r#"assert_eq!(go(O((Box::new(E(1)),0))).0.0.0,2);
        assert_eq!(COUNT.load(std::sync::atomic::Ordering::SeqCst),1);
        assert_eq!(observe(R(std::rc::Rc::new(7))).1,3);"#,
        );
    }
}

#[test]
fn temporary_loans_cover_later_operands() {
    let s = r#"#[derive(Clone, PartialEq)] pub enum T { A(String) }
        pub fn take(x:T)->T{x}
        pub fn moves(x:T)->bool{x.clone()==take(x)}
        pub fn writes(mut x:T,y:T)->bool{x.clone()=={x=y.clone();x.clone()}}
        pub fn maybe(mut x:T,y:T,b:bool)->bool{x.clone()=={if b {x=y.clone();} x.clone()}}
        pub fn same(x:T)->bool{x.clone()==x.clone()}
        pub fn handlers()->(fn(T)->bool,fn(T)->bool,fn(T,T)->bool,fn(T,T,bool)->bool){(same,moves,writes,maybe)}"#;
    for opts in [
        Options::default(),
        closed(),
        Options {
            disable_borrow: true,
            ..closed()
        },
        Options {
            disable_last_use: true,
            ..closed()
        },
    ] {
        let out = emit(s, opts);
        run(
            "cmp",
            &out,
            r#"let a=||T::A("abc".into());let b=||T::A("def".into());
            assert!(moves(a()) && same(a()) && !writes(a(),b()));
            assert!(maybe(a(),b(),false) && !maybe(a(),b(),true));"#,
        );
    }
}

#[test]
fn total_prefix_keeps_its_type_witness() {
    let src = r#"pub enum L<A>{Nil,Cons(A)}
    pub fn f(x:bool)->bool{let y=match x{true=>L::Nil,false=>L::Nil,_=>L::Cons(true)};match y{L::Nil=>true,L::Cons(_)=>false}}
    pub fn tuple(x:bool)->bool{let (y,b)=match x{true=>(L::Nil,true),false=>(L::Nil,false),_=>(L::Cons(true),true)};match y{L::Nil=>b,L::Cons(_)=>false}}"#;
    let s = emit(src, closed());
    assert!(
        s.contains("L<bool>") && s.matches("L::Cons(true)").count() == 1,
        "{s}"
    );
    run(
        "anchor",
        &s,
        "assert!(f(true)&&f(false)&&tuple(true)&&!tuple(false));",
    );
}

#[test]
fn helpers_avoid_raw_names_and_keep_real_forwarders() {
    let src = r#"pub extern "C" fn dup_copy() -> bool { true }
    pub extern "C" fn dup_copy_() -> bool { false }
    pub fn dup<A:Clone>(x:A)->(A,A){(x.clone(),x.clone())}
    pub fn call(x:bool)->(bool,bool){dup(x.clone())}
    #[derive(Clone)] pub enum T{End(bool),Next(Box<T>)}
    pub fn read(t:T)->bool{match t{T::End(b)=>b.clone(),T::Next(p)=>{let l=*p;read(l.clone())}}}
    pub extern "C" fn read_borrowed()->bool{true}
    pub fn read_borrowed_()->bool{false}
    pub fn ptr()->fn(T)->bool{read}"#;
    let s = emit(src, closed());
    assert!(
        s.contains("dup_copy__") && s.contains("read_borrowed__"),
        "{s}"
    );
    assert_eq!(s, emit(src, closed()));
    let again = emit(&s, closed());
    assert!(!again.contains("fn read_borrowed___"), "{again}");
    run("fresh",&again,"assert!(read_borrowed()&&!read_borrowed_()&&dup_copy()&&!dup_copy_());assert!(ptr()(T::Next(Box::new(T::End(true)))));assert_eq!(call(true),(true,true));");
}

#[test]
fn local_calls_release_captures_before_owners_move() {
    let src = include_str!("gaps/Gap.rs");
    let s = emit(src, closed());
    assert_eq!(s.matches("let i2r_calls").count(), 2, "{s}");
    assert_eq!(s.matches("t_cap = t.clone()").count(), 1, "{s}");
    assert!(!s.contains("p.clone()"), "{s}");
    run(
        "scoped",
        &s,
        r#"struct NoClone<'a>(&'a str);
        let owned=String::from("short"); let a=NoClone(&owned);
        let b=NoClone(&owned); assert_eq!(gap_forward(gap_ignore(a,&b),&b).0,"short");
        let (f,t)=gap_escape(Tree::Leaf(true));drop(t);assert!(f(true)&&!f(false));"#,
    );
    for opts in [
        Options {
            disable_borrow: true,
            ..closed()
        },
        Options {
            disable_closure: true,
            ..closed()
        },
    ] {
        assert!(!emit(src, opts).contains("let i2r_calls"));
    }
}

#[test]
fn typed_tuple_variant_is_editable_only_with_type_evidence() {
    let src="pub enum L<A,B>{Left(A),Right(B)} pub fn f<A,B>(x:L<A,B>)->bool{match x{L::<A,_>::Left(_)=>true,L::Right(_)=>false}}";
    let pkg = roundtrip(input(src)).unwrap();
    assert_eq!(pkg.files[0].raw, 0);
    run(
        "typed",
        &pkg.files[0].source,
        "assert!(f(L::<bool,u8>::Left(true)));",
    );
    let opaque = format!("// @isabelle2rust:raw_code_module\n{src}");
    assert_eq!(emit_raw(&opaque), opaque);
    assert!(emit_raw(&src.replace("match x", "match make()")).contains("::<A,_>"));
    fn emit_raw(text: &str) -> String {
        roundtrip(input(text)).unwrap().files.remove(0).source
    }
}

#[test]
fn bare_prelude_variant_and_empty_factory_still_infer() {
    let src = r#"pub fn f(b:bool)->bool {let y=match b{true=>None,false=>None,_=>Some(true)};y.is_none()}
    pub fn g(b:bool)->bool{let y=match b{true=>Vec::new(),false=>Vec::new(),_=>Vec::<bool>::new()};y.is_empty()}"#;
    run("empty", &emit(src, closed()), "assert!(f(false)&&g(true));");
}

#[test]
fn clone_demand_follows_the_actual_parameter() {
    let src = r#"pub fn foo<A:Clone+'static,B:Clone+'static>(a:A,b:B)->(A,A,B){(a.clone(),a,b)}
    pub fn bar<X:Clone+'static,Y:Clone+'static>(x:X,y:Y)->(Y,Y,X){foo(y,x)}"#;
    let s = emit(src, closed());
    run(
        "bounds",
        &s,
        r#"struct B<'a>(&'a str);let txt=String::from("value");
        let (a,b,c)=bar(B(&txt),true);assert!(a&&b&&c.0=="value");"#,
    );
}

#[test]
fn signature_can_supply_the_result_type_to_a_tail_match() {
    let src = r#"pub fn f(b:bool)->Option<bool>{match b{true=>None,false=>None,_=>Some(true)}}"#;
    let s = emit(src, closed());
    assert!(!s.contains("Some(true)"), "{s}");
    run("typed_tail", &s, "assert_eq!(f(true),None);");
}

#[test]
fn computed_pattern_witnesses_and_formatted_panics_survive_printing() {
    let src = r#"
pub enum L<A,B> { Left(A), Right(B) }
pub fn make<A>() -> L<A,bool> { L::Right(true) }
pub fn direct() -> bool { match make() { L::<u16,_>::Left(_) => false, L::Right(x) => x } }
pub fn shadow(x:L<u16,bool>) -> bool { let x = make(); match x { L::<u8,_>::Left(_) => false, L::Right(y)=>y } }
pub fn nested() -> bool { let x = make(); if let L::<u8,_>::Right(y) = x { y } else { false } }
pub fn tagged() -> bool { match Some(make()) { Some(L::<u16,_>::Right(x)) => x, _=>false } }
pub fn empty() -> bool { let std::marker::PhantomData::<u16> = std::marker::PhantomData; true }
pub fn abort(x: &str) { let y=x; panic!("{}", y) }
pub fn count(x: usize) { let y=x; panic!("{}",y) }
"#;
    let caller = r#"
std::panic::set_hook(Box::new(|_| {}));
assert!(direct() && nested() && tagged() && empty() && shadow(L::Right(false)));
let s = String::from("local");
for (p, expected) in [(std::panic::catch_unwind(||abort(&s)), "local"),(std::panic::catch_unwind(||count(17)), "17")] {
    assert_eq!(p.unwrap_err().downcast_ref::<String>().unwrap(), expected);
}"#;
    run("witness_input", src, caller);
    for (i, pkg) in [
        roundtrip(input(src)),
        optimize(input(src), Options::default()),
        optimize(input(src), closed()),
    ]
    .into_iter()
    .enumerate()
    {
        run(
            &format!("witness_{i}"),
            &pkg.unwrap().files[0].source,
            caller,
        );
    }
}

#[test]
fn fixed_panic_keeps_its_string_and_allows_borrowing_through_the_caller() {
    let src = r#"
#[derive(Clone)]
pub enum Tree { Leaf, Node(Box<Tree>) }
pub fn missing(x: Tree) -> bool {
    ::std::panic::panic_any(::std::string::String::from("Test.missing"))
}
pub fn check(fail: bool, x: Tree) -> bool {
    if fail { missing(x.clone()) } else { true }
}
"#;
    let out = optimize(input(src), closed()).unwrap().files.remove(0);
    assert_eq!((out.parsed, out.raw), (3, 0), "{}", out.source);
    assert!(!out.source.contains(".clone()"), "{}", out.source);
    run(
        "fixed_panic",
        &out.source,
        r#"
        std::panic::set_hook(Box::new(|_| {}));
        let x = Tree::Node(Box::new(Tree::Leaf));
        assert!(check(false, &x));
        let payload = std::panic::catch_unwind(|| check(true, &x)).unwrap_err();
        assert_eq!(payload.downcast_ref::<String>().unwrap(), "Test.missing");
        "#,
    );
}

#[test]
fn same_module_factory_and_formatted_abort_are_editable() {
    let src = r#"
pub enum L<A,B>{Left(A),Right(B)}
pub fn f<A,B>(x:L<A,B>)->bool{match make(){L::<A,_>::Left(_)=>true,L::Right(_)=>false}}
pub fn make<T>()->L<T,bool>{L::Right(true)}
pub fn abort(x:&str){let y=x; panic!("{}",y)}
pub fn number(x:u32){panic!("{}",x)}
"#;
    for (i, pkg) in [
        roundtrip(input(src)),
        optimize(input(src), Options::default()),
        optimize(input(src), closed()),
        optimize(
            input(src),
            Options {
                preserve_api: true,
                ..Options::default()
            },
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let out = pkg.unwrap().files.remove(0);
        assert_eq!((out.parsed, out.raw), (5, 0), "{}", out.source);
        assert_eq!(out.source.matches("fn make").count(), 1, "{}", out.source);
        // Only --hol-values changes this public input to a shared reference.
        let call = if i == 2 {
            "assert!(!f(&L::<u8,bool>::Right(false)));"
        } else {
            "assert!(!f(L::<u8,bool>::Right(false)));"
        };
        let check = r#"
            std::panic::set_hook(Box::new(|_| {}));
            let s=String::from("owned");
            let caught=std::panic::catch_unwind(||abort(&s)).unwrap_err();
            assert_eq!(caught.downcast_ref::<String>(),Some(&s));
            let caught=std::panic::catch_unwind(||number(42)).unwrap_err();
            assert_eq!(caught.downcast_ref::<String>().unwrap(),"42");
        "#;
        run(
            &format!("computed_{i}"),
            &out.source,
            &format!("{call}{check}"),
        );
    }
}

#[test]
fn closed_clone_pattern_recovery_respects_scope() {
    let src = r#"#[derive(Clone)] pub enum Either<A,B>{Left(A),Right(B)}
pub fn known<A:Clone,B:Clone>(x:Either<A,B>)->bool {match x.clone() {Either::<A,_>::Left(_)=>true,Either::<_,B>::Right(_)=>false}}"#;
    let out = optimize(input(src), closed()).unwrap().files.remove(0);
    assert_eq!(out.raw, 0, "{}", out.source);
    run(
        "known_clone",
        &out.source,
        "assert!(known(&Either::<bool,u8>::Left(true)));",
    );
}

#[test]
fn concrete_sum_result_fixes_both_pattern_witnesses() {
    let src = r#"
pub enum Sum<A,B> { Inl(A), Inr(B) }
pub fn sum_decode(n:u8)->Sum<u8,u8>{ if n==0 { Sum::Inl(n) } else { Sum::Inr(n) } }
pub fn int_decode(n:u8)->u8{ match sum_decode(n.clone()) {
    Sum::<_, u8>::Inl(a) => a.clone(),
    Sum::<u8, _>::Inr(b) => b.clone(),
    _ => panic!("non-exhaustive match")
} }
"#;
    let caller = "assert_eq!(int_decode(0),0); assert_eq!(int_decode(9),9);";
    run("sum_source", src, caller);
    let out = optimize(input(src), closed()).unwrap().files.remove(0);
    assert_eq!((out.parsed, out.raw), (3, 0), "{}", out.source);
    for redundant in ["panic!", "identity", ".clone()"] {
        assert!(!out.source.contains(redundant), "{}", out.source);
    }
    run("sum_result", &out.source, caller);
}

use isabelle2rust_optimize::stage2::{optimize, roundtrip, Options, Source};
use std::{fs, process::Command};

fn input(text: &str) -> Vec<Source> {
    vec![Source {
        module: "crate".into(),
        source: text.into(),
    }]
}

#[test]
fn raw_bytes_and_clones_survive_roundtrip() {
    let raw = "// @isabelle2rust:raw_code_module\n// 中文\npub fn opaque() {}  \n";
    let mut sources=input("#![allow(dead_code)]\npub fn f(x:String)->String{x.clone()}\nmacro_rules! nothing { () => {} }");
    sources.push(Source {
        module: "crate::external".into(),
        source: raw.into(),
    });
    let out = roundtrip(sources).unwrap();
    assert_eq!(out.files[0].parsed, 1);
    assert_eq!(out.files[0].raw, 2);
    assert!(out.files[0].source.contains(".clone()"));
    assert!(out.files[0]
        .source
        .ends_with("macro_rules! nothing { () => {} }"));
    assert_eq!(out.files[1].source, raw);
    assert!(out.report.get("functions").is_none());
}

fn compare(name: &str, source: &str, main: &str) {
    compare_raw(name, source, main, 0)
}
fn compare_raw(name: &str, source: &str, main: &str, raw: usize) {
    let dir = std::env::temp_dir().join(format!("stage2-{}-{name}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let run = |text: &str| {
        let src = dir.join("probe.rs");
        let exe = dir.join("probe");
        fs::write(&src, format!("{text}\nfn main(){{{main}}}")).unwrap();
        let build = Command::new("rustc")
            .arg("--edition=2024")
            .arg(&src)
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "{text}\n{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let result = Command::new(exe).output().unwrap();
        assert!(result.status.success());
        result.stdout
    };
    let expected = run(source);
    for result in [
        roundtrip(input(source)),
        optimize(input(source), Options::default()),
    ] {
        let out = result.unwrap();
        let file = &out.files[0];
        assert_eq!(file.raw, raw, "{}", out.report);
        assert!(file.parsed > 0);
        assert_eq!(expected, run(&file.source), "{}", file.source);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn chain_failure_keeps_outer_binding() {
    compare(
        "chain",
        r#"pub fn f(x:String,y:Option<String>,ok:bool)->String{
if let Some(x)=y && ok { x.clone() } else { x.clone() }
}"#,
        r#"for ok in [false,true]{for y in [Some("inner".to_owned()),None]{println!("{}",f("outer".to_owned(),y,ok));}}"#,
    );
}
#[test]
fn loop_uses_owner_across_iterations() {
    compare(
        "while",
        r#"pub fn f(x:String,mut n:i32)->String{
while n>0 {let y=x.clone();n=n-1;} x.clone()
}"#,
        r#"println!("{}",f("hello".to_owned(),3));"#,
    );
}
#[test]
fn conditional_assignment_may_be_skipped() {
    compare(
        "and",
        r#"pub fn f(mut x:String,b:bool)->(String,String){
let y=x.clone(); let z=b && {x=y.clone();true};(y,x)
}"#,
        r#"for b in [false,true]{println!("{:?}",f("hello".to_owned(),b));}"#,
    );
}
#[test]
fn or_assignment_may_be_skipped() {
    compare(
        "or",
        r#"pub fn f(mut x:String,b:bool)->(String,String){
let y=x.clone(); let z=b || {x=y.clone();true};(y,x)
}"#,
        r#"for b in [false,true]{println!("{:?}",f("hello".to_owned(),b));}"#,
    );
}

#[test]
fn at_binding_cannot_capture_a_renamed_read() {
    compare(
        "at_pattern",
        r#"pub fn f(x:i32)->i32 {let n=x;let na=n+1;match x { n @ 0 => na, _ => na }}"#,
        r#"for x in [0,3]{println!("{}",f(x));}"#,
    );
}

#[test]
fn specialization_respects_existing_constant() {
    compare(
        "collision",
        r#"pub const dup_copy:u32=9;
           fn dup<T:Clone>(x:T)->(T,T){(x.clone(),x.clone())}
           pub fn f(x:u32)->(u32,u32){dup(x)}"#,
        r#"println!("{:?} {}",f(1),dup_copy);"#,
    );
}

#[test]
fn nested_shadow_does_not_change_closure_capture() {
    compare(
        "capture",
        r#"use std::rc::Rc;
           pub fn f(n:i32)->Rc<dyn Fn(i32)->i32>{
               let cap=n;
               Rc::new(move |x:i32|match x {n @ 0=>cap,_=>x})
           }"#,
        r#"println!("{} {}",f(42)(0),f(42)(7));"#,
    );
}

#[test]
fn nested_pattern_constraints_and_names_survive() {
    compare(
        "at_matrix",
        "pub fn f(b:bool)->i32{match b{x @ _=>match x{true=>1,false=>2}}}",
        r#"println!("{:?}",(f(false),f(true)));"#,
    );
    compare(
        "overlap",
        "pub fn f(p:(bool,i32))->i32{match p{(x,y)=>match x{true=>y,y=>3}}}",
        r#"println!("{:?}",(f((true,5)),f((false,5))));"#,
    );
}

#[test]
fn panic_format_reads_survive_moves_and_renaming() {
    for (name, format) in [("old", "{n}"), ("new", "{na}"), ("both", "{{{n}}} {na:?}")] {
        compare(name,&r#"pub fn f(x:i32)->i32{let n:i32=x;let na:i32=n+1;if na>0{panic!("FORMAT")}else{na}}"#.replace("FORMAT",format),
            r#"let err=std::panic::catch_unwind(||f(1)).unwrap_err();println!("{}",err.downcast_ref::<String>().unwrap());"#);
    }
    compare(
        "moved",
        r#"pub fn f(x:String)->String{let y=x.clone();if y.is_empty(){panic!("empty {x}")}else{y}}"#,
        r#"let err=std::panic::catch_unwind(||f(String::new())).unwrap_err();println!("{}",err.downcast_ref::<String>().unwrap());"#,
    );
}

#[test]
fn annotated_destructuring_and_owned_match_source() {
    compare(
        "tuple",
        "pub fn f(x:(String,i32))->i32{let (s,n):(String,i32)=x;n}",
        r#"println!("{}",f(("abc".into(),3)));"#,
    );
    compare("owned_source","#[derive(Clone)]pub enum T{A(i32),B(Box<T>)} pub fn f(xs:T)->(T,T){match xs.clone(){T::A(_)=>(xs.clone(),xs),T::B(p)=>(*p,xs)}}",
        r#"let (a,b)=f(T::A(1));if let (T::A(x),T::A(y))=(a,b){println!("{x} {y}")}"#);
}

#[test]
fn user_defined_clone_is_observable_across_a_generic_call() {
    compare_raw("observable","pub struct S(pub i32); impl Clone for S {fn clone(&self)->Self{S(self.0+1)}} pub fn dup<T:Clone>(x:T)->T {x.clone()} pub fn f(x:S)->i32{dup(x).0}",
        r#"println!("{}",f(S(1)));"#,1);
}

#[test]
fn clone_audit_accounts_for_payloads_and_specializations() {
    let pkg=optimize(input("#[derive(Clone)] pub enum T{A(String),B(String)} pub fn f(x:T)->String {match x{T::A(s)=>s.clone(),T::B(s)=>s.clone()}} fn id<T:Clone>(x:T)->T{x.clone()} pub fn g(x:u32)->u32{id(x)}"),Options::default()).unwrap();
    assert_eq!(pkg.files[0].raw, 0);
    assert!(!pkg.files[0].source.contains("id_copy"));
    let audit = &pkg.report["clone_audit"];
    assert_eq!(audit["before"], 3);
    assert_eq!(audit["after"], 1);
    assert_eq!(pkg.files[0].source.matches(".clone()").count(), 1);
    let mut total = 3;
    for stage in audit["stages"].as_array().unwrap() {
        total += stage["net_added_by_function"].as_i64().unwrap()
            - stage["net_removed_by_function"].as_i64().unwrap();
    }
    assert_eq!(total, 1);
}

#[test]
fn diagnostics_do_not_change_rewrites() {
    let code="#[derive(Clone)]pub enum Tree { A(i32), B(Box<Tree>) } pub fn read(t:Tree)->i32 {match t {Tree::A(n)=>n,Tree::B(t)=>read(*t)}}";
    let with = optimize(input(code), Options::default()).unwrap();
    let without = optimize(
        input(code),
        Options {
            omit_diagnostics: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(with.files[0].source, without.files[0].source);
    assert!(with.report.get("clone_audit").is_some());
    assert!(without.report.get("clone_audit").is_none());
    let locked = optimize(
        input(code),
        Options {
            preserve_api: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(
        locked.files[0]
            .source
            .contains("pub(crate) fn read_borrowed"),
        "{}",
        locked.files[0].source
    );
    assert!(!locked.files[0].source.contains("Copy"));
}

#[test]
fn disk_output_formats_only_the_generated_runs() {
    use isabelle2rust_optimize::stage2::emit;
    let raw = "macro_rules! untouched { () => {  123  } }";
    let text = format!("pub fn a()->bool{{true}}\n{raw}\npub fn b()->bool{{false}}");
    let opaque = "// @isabelle2rust:raw_code_module\r\npub fn opaque() {{   }}  \r\n";
    for mode in [None, Some(Options::default())] {
        let mut sources = input(&text);
        sources.push(Source { module: "crate::opaque".into(), source: opaque.into() });
        let package = emit(sources, mode).unwrap();
        let file = &package.files[0];
        assert_eq!((file.parsed, file.raw), (2, 1));
        assert!(file.source.contains("pub fn a() -> bool {\n    true\n}"));
        assert!(file.source.contains(raw));
        assert!(file.source.contains("pub fn b() -> bool {\n    false\n}"));
        assert_eq!(package.files[1].source, opaque);
        syn::parse_file(&file.source).unwrap();
    }
}

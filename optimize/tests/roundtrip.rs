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
        assert_eq!(file.raw, 0, "{}", out.report);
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

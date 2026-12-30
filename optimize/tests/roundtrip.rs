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
    compare_options(name, source, main, raw, Options::default());
}
fn compare_options(name: &str, source: &str, main: &str, raw: usize, options: Options) {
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
    for result in [roundtrip(input(source)), optimize(input(source), options)] {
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
    compare("observable","pub struct S(pub i32); impl Clone for S {fn clone(&self)->Self{S(self.0+1)}} pub fn dup<T:Clone>(x:T)->T {x.clone()} pub fn f(x:S)->i32{dup(x).0}",
        r#"println!("{}",f(S(1)));"#);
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
        sources.push(Source {
            module: "crate::opaque".into(),
            source: opaque.into(),
        });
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

#[test]
fn reordered_alias_selects_by_expanded_arguments() {
    compare(
        "flip",
        r#"
        #[derive(Clone)] pub enum Pair<A,B>{ P(A,B) }
        pub type Flip<A,B> = Pair<B,A>;
        pub fn dup<A:Clone,B:Clone>(p:Flip<A,B>)->(A,A){
            let Pair::P(_,a)=p; (a.clone(),a.clone())
        }
        pub fn go(p:Pair<bool,String>)->(String,String){dup(p)}
        pub fn yes(p:Pair<String,bool>)->(bool,bool){dup(p)}
    "#,
        r#"println!("{:?} {:?}",go(Pair::P(true,String::from("a"))),yes(Pair::P(String::new(),false)))"#,
    );
}

#[test]
fn alias_order_must_not_bypass_observable_clone() {
    compare(
        "observed_flip",
        r#"
        pub struct Odd(pub u32);
        impl Copy for Odd {}
        impl Clone for Odd {fn clone(&self)->Self{Odd(self.0+1)}}
        #[derive(Clone)] pub enum Pair<A,B>{ P(A,B) }
        pub type Flip<A,B> = Pair<B,A>;
        pub fn dup<A:Clone,B:Clone>(p:Flip<A,B>)->(A,A){
            let Pair::P(_,a)=p; (a.clone(),a.clone())
        }
        pub fn go(p:Pair<bool,Odd>)->(Odd,Odd){dup(p)}
    "#,
        r#"let (a,b)=go(Pair::P(true,Odd(1)));println!("{} {}",a.0,b.0)"#,
    );
}

#[test]
fn canonical_parameters_do_not_hide_concrete_types() {
    compare(
        "alias_capture",
        r#"
        use std::rc::Rc;
        #[derive(Clone)] pub enum I2rT0{Value}
        pub fn f<A>(x:Rc<dyn Fn(Rc<dyn Fn(A)->I2rT0>,A)->I2rT0>)->Rc<dyn Fn(Rc<dyn Fn(A)->I2rT0>,A)->I2rT0>{x}
    "#,
        r#"let g:Rc<dyn Fn(Rc<dyn Fn(bool)->I2rT0>,bool)->I2rT0>=Rc::new(|f,x|f(x)); let _=f::<bool>(g);"#,
    );
}

#[test]
fn private_reexports_remain_callable() {
    compare(
        "reexport",
        r#"
        pub mod outer {
            mod inner {
                #[derive(Clone)] pub enum T { Node(Box<bool>) }
                pub fn read(x:T)->bool{match x{T::Node(_)=>true}}
                pub fn dup<A:Clone>(x:A)->(A,A){(x.clone(),x.clone())}
            }
            pub use inner::{T,read as view,dup as twice};
        }
        pub fn go(t:outer::T)->(bool,(bool,bool)){(outer::view(t),outer::twice(true))}
    "#,
        r#"println!("{:?}",go(outer::T::Node(Box::new(true))))"#,
    );
}

#[test]
fn observable_reference_counts_keep_the_last_clone() {
    compare("rc_count",
        "use std::rc::Rc; pub fn counts(x:Rc<u32>)->(Rc<u32>,usize){let y=x.clone();(y.clone(),Rc::strong_count(&x))}",
        "let (a,b)=counts(std::rc::Rc::new(1)); assert_eq!(b,3); println!(\"{a} {b}\");");
}

#[test]
fn destructuring_a_copy_leaf_ends_the_loan_before_reassignment() {
    compare("let_leaf",
        "#[derive(Clone)] pub enum T{P(bool,String)}
        pub fn inspect(mut x:T)->(bool,T){let T::P(b,_)=x.clone();x=T::P(false,String::new());(b,x)}",
        "let (b,T::P(c,_))=inspect(T::P(true,String::new()));println!(\"{b} {c}\");");
}

#[test]
fn a_borrowed_box_projection_cannot_outlive_another_argument_move() {
    compare("boxed_overlap",
        "#[derive(Clone)] pub enum T{P(bool,String)}
         fn read(x:T,y:Box<T>)->(bool,Box<T>){match x{T::P(b,_)=>(b,y)}}
         pub fn both(x:Box<T>)->(bool,Box<T>){read((*x).clone(),x)}",
        "let (b,y)=both(Box::new(T::P(true,String::new())));let T::P(c,_)=*y;println!(\"{b} {c}\");");
}

const LITERAL: &str = "pub enum Literal {
    ZeroLiteral,
    Literal(bool, bool, bool, bool, bool, bool, bool, Box<Literal>)
}";

fn spine(bytes: &[u8]) -> String {
    bytes
        .iter()
        .rev()
        .fold("Literal::ZeroLiteral".to_owned(), |tail, byte| {
            let bits = (0..7)
                .map(|bit| (byte & (1 << bit) != 0).to_string())
                .collect::<Vec<_>>()
                .join(",");
            format!("Literal::Literal({bits}, Box::new({tail}))")
        })
}

#[test]
fn hol_literals_preserve_all_bit_patterns_including_escapes() {
    let mut source = format!("{LITERAL}\nfn i2r_literal() -> bool {{false}}\n");
    let mut main = String::new();
    for (i, bytes) in (0u8..128).collect::<Vec<_>>().chunks(16).enumerate() {
        source.push_str(&format!(
            "pub fn sample{i}() -> Literal {{ {} }}\n",
            spine(bytes)
        ));
        main.push_str(&format!(
            r#"
            let mut value=sample{i}();
            while let Literal::Literal(a,b,c,d,e,f,g,tail)=value {{
                print!("{{:?}}", [a,b,c,d,e,f,g]);
                value=*tail;
            }}
        "#
        ));
    }
    let options = Options {
        hol_values: true,
        ..Options::default()
    };
    let out = optimize(input(&source), options).unwrap();
    let text = &out.files[0].source;
    assert_eq!(text.matches("crate::i2r_literal_(b\"").count(), 8, "{text}");
    assert_eq!(text.matches("Box::new(").count(), 1, "{text}");
    compare_options("packed", &source, &main, 0, options);
}

#[test]
fn packing_requires_the_hol_contract_and_closed_builtin_spines() {
    let source = format!(
        "{LITERAL}\npub fn sample()->Literal{{ {} }}",
        spine(b"0123456789abcdef")
    );
    let hol = Options {
        hol_values: true,
        ..Options::default()
    };
    let output = |s: &str, options| optimize(input(s), options).unwrap().files.remove(0).source;
    for options in [
        Options::default(),
        Options {
            disable_literal_packing: true,
            ..hol
        },
        Options {
            preserve_api: true,
            ..Options::default()
        },
    ] {
        assert!(!output(&source, options).contains("i2r_literal"));
    }
    let dynamic = source
        .replace("sample()", "sample(tail: Literal)")
        .replace("Literal::ZeroLiteral", "tail");
    let shadowed = format!(
        "pub struct Box<T>(T);\nimpl<T> Box<T> {{ pub fn new(t:T)->Self{{Box(t)}} }}\n{source}"
    );
    let wrong_type = source.replace("ZeroLiteral,", "ZeroLiteral, Extra,");
    let small = format!("{LITERAL}\npub fn tiny()->Literal{{ {} }}", spine(b"hi"));
    for s in [dynamic, shadowed, wrong_type, small] {
        assert!(!output(&s, hol).contains("i2r_literal"), "{s}");
    }
}

#[test]
fn packed_literal_avoids_raw_symbols_and_never_consumes_a_dynamic_head() {
    let tail = spine(b"abcdefghijklmnop");
    let src=format!("{LITERAL}\npub extern \"C\" fn i2r_literal() {{}}\npub fn make(bit:bool)->Literal {{ Literal::Literal(bit,false,false,false,false,false,false,Box::new({tail})) }}");
    let out = optimize(
        input(&src),
        Options {
            hol_values: true,
            ..Options::default()
        },
    )
    .unwrap();
    let text = &out.files[0].source;
    assert!(
        text.contains("crate::i2r_literal_(b") && text.contains("Literal::Literal(bit,"),
        "{text}"
    );
}

#[test]
fn hol_char_lists_preserve_all_eight_bits_and_the_list_type() {
    let mut source = String::from(
        "
        pub enum List<A> { Nil, Cons(A,Box<List<A>>) }
        pub enum Char { Char(bool,bool,bool,bool,bool,bool,bool,bool) }
    ",
    );
    let mut main = String::new();
    for (i, bytes) in (0..=u8::MAX).collect::<Vec<_>>().chunks(16).enumerate() {
        let value = bytes.iter().rev().fold("List::Nil".to_string(), |tail, b| {
            let bits = (0..8)
                .map(|bit| (b & (1 << bit) != 0).to_string())
                .collect::<Vec<_>>()
                .join(",");
            format!("List::Cons(Char::Char({bits}), Box::new({tail}))")
        });
        source.push_str(&format!("pub fn news{i}() -> List<Char> {{ {value} }}\n"));
        main.push_str(&format!(
            r#"
            let mut value=news{i}();
            while let List::Cons(Char::Char(a,b,c,d,e,f,g,h),tail)=value {{
                print!("{{:?}}", [a,b,c,d,e,f,g,h]);
                value=*tail;
            }}
        "#
        ));
    }
    let options = Options {
        hol_values: true,
        ..Options::default()
    };
    let out = optimize(input(&source), options).unwrap();
    let text = &out.files[0].source;
    assert_eq!(text.matches("crate::i2r_chars(b\"").count(), 16, "{text}");
    compare_options("chars", &source, &main, 0, options);
}

#[test]
fn macro_items_are_recognized_but_expansion_is_not_an_optimization_target() {
    let text = "macro_rules! make { ($x:ident) => { fn $x() {} }; }\nmake!(run);";
    let result = roundtrip(input(text)).unwrap();
    assert_eq!(result.files[0].source.trim_end(), text);
    assert_eq!(result.report["files"][0]["parsed_macro_fragments"], 2);
    let nested = "mod inner { macro_rules! make { () => {} } }";
    let result = roundtrip(input(nested)).unwrap();
    assert_eq!(result.files[0].source.trim_end(), nested);
    assert_eq!(result.report["files"][0]["parsed_macro_fragments"], 1);
    let invalid = roundtrip(input("macro_rules! bad { () -> {} }")).unwrap();
    assert_eq!(invalid.report["files"][0]["parsed_macro_fragments"], 0);
}

#[test]
fn generic_trait_head_associated_type_and_receiver_roundtrip() {
    compare(
        "assoc_and_receiver",
        r#"
        pub struct Count(pub u128);
        impl From<Count> for u128 { fn from(x: Count) -> u128 { x.0 } }
        impl std::ops::Sub for Count {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self {
                if self.0 <= rhs.0 { Self::ZERO } else { Self(self.0 - rhs.0) }
            }
        }
        impl Count {
            const ZERO: Self = Self(0);
            pub fn value(&self) -> u128 { self.0 }
        }"#,
        r#"println!("{} {}", (Count(1) - Count(2)).value(), u128::from(Count(10) - Count(6)));"#,
    );
}

#[test]
fn assertion_arguments_remain_observable_to_the_macro() {
    for text in [
        "fn f(x: u128) { assert_eq!(x, 1); }",
        "fn f(x: u128) { if x != 0 { assert!(x == 1); } }",
    ] {
        for out in [roundtrip(input(text)), optimize(input(text), Options::default())] {
            let out = out.unwrap();
            assert_eq!(out.files[0].source.trim_end(), text);
            assert_eq!(out.report["files"][0]["parsed_macro_fragments"], 1);
        }
    }
}

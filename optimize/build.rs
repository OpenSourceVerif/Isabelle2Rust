use std::{fs, path::Path};
fn main() {
    let syntax =
        Path::new("../../RustLightAST/theories/frontend/generated/split/export1/src/RL_Syntax.rs");
    println!("cargo:rerun-if-changed={}", syntax.display());
    println!("cargo:rustc-check-cfg=cfg(rl_path_ref)");
    println!("cargo:rustc-check-cfg=cfg(rl_assign_op)");
    println!("cargo:rustc-check-cfg=cfg(rl_owned_path)");
    println!("cargo:rustc-check-cfg=cfg(rl_container_path)");
    println!("cargo:rustc-check-cfg=cfg(rl_item_attrs)");
    let source = fs::read_to_string(syntax).expect("generate the RustLight split export");
    if source.contains("EPath (PathRef,") {
        println!("cargo:rustc-cfg=rl_path_ref");
    }
    if source.contains("EAssignOp (") {
        println!("cargo:rustc-cfg=rl_assign_op");
    }
    if source.contains("EBoxNew (Option") {
        println!("cargo:rustc-cfg=rl_owned_path");
    }
    if source.contains("IInnerAllow (") {
        println!("cargo:rustc-cfg=rl_item_attrs");
    }
    let types = syntax.with_file_name("RL_Types.rs");
    println!("cargo:rerun-if-changed={}", types.display());
    if fs::read_to_string(types)
        .expect("generate the RustLight split export")
        .contains("TyContainer (")
    {
        println!("cargo:rustc-cfg=rl_container_path");
    }
}

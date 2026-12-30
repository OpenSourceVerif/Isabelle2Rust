mod format;
pub(crate) use format::Mode as FormatMode;
mod normalization;
mod package;
mod parse;
mod print;
mod raw_copy;
mod remap;
pub(crate) use remap::parse_fragment;
mod symbols;
pub(crate) use package::*;
pub(crate) use parse::parse;
pub(crate) use print::render;
use std::collections::BTreeMap;
pub(crate) use symbols::Symbols;
pub struct Source {
    pub module: String,
    pub source: String,
}
pub struct Output {
    pub source: String,
    pub parsed: usize,
    pub raw: usize,
}
pub struct ResultPackage {
    pub files: Vec<Output>,
    pub report: serde_json::Value,
}

pub(crate) enum Part {
    Original(String),
    // Expansion can refer to local names and observe token spelling. Keep
    // macro-bearing fragments immutable even after a successful parse.
    ParsedMacro(String),
    Parsed(usize),
}

pub(crate) type Layout = Vec<(String, Vec<Part>)>;
#[derive(Default)]
pub(crate) struct RawFacts {
    pub declarations: Modules,
    pub effects: Vec<(String, String)>,
    pub proven: BTreeMap<String, usize>,
}
pub(crate) struct ParsedPackage {
    pub mods: Modules,
    pub layout: Layout,
    pub symbols: Symbols,
    pub raw: RawFacts,
}

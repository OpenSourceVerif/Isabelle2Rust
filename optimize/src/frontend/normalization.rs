//! Reuse the RustLight parser when a fragment needs facts from its
//! surrounding file or from the closed HOL clone contract.
use super::{parse::declaration, remap, Symbols};
use crate::transform::{list, vec, Module};
use syn::visit::{self, Visit};
use syn::{Block, Expr, FnArg, Item, Pat, PathArguments, Signature, Stmt};

pub(super) fn recover(
    source: &str,
    parts: &[&str],
    tab: &mut Symbols,
    hol_values: bool,
) -> Option<Module> {
    if !source.contains("::") || !source.contains('<') {
        return None;
    }
    let item = syn::parse_str::<Item>(source).ok()?;
    if let Item::Fn(f) = &item {
        if let Some(m) = with_callee(f, source, parts, tab) {
            return Some(m);
        }
    }
    let mut edits = Edits {
        hol_values,
        ranges: Vec::new(),
    };
    edits.visit_item(&item);
    if edits.ranges.is_empty() {
        return None;
    }
    let mut text = source.to_owned();
    edits.ranges.sort_by_key(|r| r.start);
    for range in edits.ranges.into_iter().rev() {
        let tokens = text.get(range.clone())?;
        if !tokens.starts_with("::") || !tokens.ends_with('>') {
            return None;
        }
        text.replace_range(range, "");
    }
    remap::parse_fragment(&text, tab)
}

// Splitting top-level items can hide the return type which the parser
// needs to keep a pattern witness on a generic call. Supply only a unique
// declaration from this file and discard it before building the index.
fn with_callee(f: &syn::ItemFn, source: &str, parts: &[&str], tab: &mut Symbols) -> Option<Module> {
    let [Stmt::Expr(Expr::Match(m), None)] = f.block.stmts.as_slice() else {
        return None;
    };
    let Expr::Call(call) = &*m.expr else {
        return None;
    };
    let Expr::Path(path) = &*call.func else {
        return None;
    };
    let name = path.path.get_ident()?;
    if path.qself.is_some() {
        return None;
    }
    let spelling = name.to_string();
    let mut matches = parts
        .iter()
        .filter(|s| s.contains(&spelling))
        .filter_map(|s| {
            let header = declaration(s)?;
            let decl = syn::parse_str::<syn::ItemFn>(&header).ok()?;
            (decl.sig.ident == *name && decl.attrs.is_empty()).then_some(header)
        });
    let header = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let Module::Module(path, items) = remap::parse_fragment(&format!("{header}\n{source}"), tab)?;
    let mut items = vec(items);
    if items.len() != 2 {
        return None;
    }
    Some(Module::Module(path, list(vec![items.pop()?])))
}

struct Edits {
    hol_values: bool,
    ranges: Vec<std::ops::Range<usize>>,
}

#[derive(Default)]
struct Inferred(bool);
impl<'a> Visit<'a> for Inferred {
    fn visit_type_infer(&mut self, _: &'a syn::TypeInfer) {
        self.0 = true;
    }
}

fn parameter(p: &syn::PatType) -> Option<&syn::Ident> {
    let Pat::Ident(x) = &*p.pat else { return None };
    let mut inferred = Inferred::default();
    inferred.visit_type(&p.ty);
    (x.by_ref.is_none() && x.subpat.is_none() && !inferred.0).then_some(&x.ident)
}

impl<'a> Edits {
    // Restrict evidence to the first statement. Later uses of the same name
    // can refer to a shadow binding with a type inferred from the pattern.
    fn body(&mut self, args: Vec<&syn::Ident>, block: &'a Block) {
        match block.stmts.first() {
            Some(Stmt::Local(s)) => {
                if let Some(init) = &s.init {
                    self.pair(&args, &init.expr, &s.pat);
                }
            }
            Some(Stmt::Expr(Expr::Match(m), _)) => {
                for a in &m.arms {
                    self.pair(&args, &m.expr, &a.pat);
                }
            }
            _ => (),
        }
    }

    fn function(&mut self, sig: &Signature, body: &'a Block) {
        self.body(
            sig.inputs
                .iter()
                .filter_map(|a| match a {
                    FnArg::Typed(p) => parameter(p),
                    _ => None,
                })
                .collect(),
            body,
        );
    }

    fn pair(&mut self, args: &[&syn::Ident], x: &Expr, pat: &'a Pat) {
        match (x, pat) {
            (Expr::Tuple(xs), Pat::Tuple(ps))
                if xs.elems.len() == ps.elems.len()
                    && !ps.elems.iter().any(|p| matches!(p, Pat::Rest(_))) =>
            {
                for (x, p) in xs.elems.iter().zip(&ps.elems) {
                    self.pair(args, x, p);
                }
            }
            (Expr::Paren(x), _) => self.pair(args, &x.expr, pat),
            // Only the closed HOL contract identifies this as a value copy.
            (Expr::MethodCall(c), _)
                if self.hol_values
                    && c.method == "clone"
                    && c.args.is_empty()
                    && c.turbofish.is_none() =>
            {
                self.pair(args, &c.receiver, pat)
            }
            (Expr::Path(p), _)
                if p.qself.is_none() && p.path.get_ident().is_some_and(|id| args.contains(&id)) =>
            {
                Witnesses(&mut self.ranges).visit_pat(pat)
            }
            _ => (),
        }
    }
}

impl<'a> Visit<'a> for Edits {
    fn visit_item_fn(&mut self, f: &'a syn::ItemFn) {
        self.function(&f.sig, &f.block);
        visit::visit_item_fn(self, f);
    }
    fn visit_impl_item_fn(&mut self, f: &'a syn::ImplItemFn) {
        self.function(&f.sig, &f.block);
        visit::visit_impl_item_fn(self, f);
    }
    fn visit_expr_closure(&mut self, f: &'a syn::ExprClosure) {
        if let Expr::Block(b) = &*f.body {
            self.body(
                f.inputs
                    .iter()
                    .filter_map(|p| match p {
                        Pat::Type(t) => parameter(t),
                        _ => None,
                    })
                    .collect(),
                &b.block,
            );
        }
        visit::visit_expr_closure(self, f);
    }
}
struct Witnesses<'a>(&'a mut Vec<std::ops::Range<usize>>);
impl Witnesses<'_> {
    fn record(&mut self, s: &syn::PathSegment) {
        if let PathArguments::AngleBracketed(g) = &s.arguments {
            if let Some(colon) = g.colon2_token {
                self.0
                    .push(colon.spans[0].byte_range().start..g.gt_token.span.byte_range().end);
            }
        }
    }
}
impl<'a> Visit<'a> for Witnesses<'_> {
    fn visit_pat(&mut self, p: &'a Pat) {
        match p {
            Pat::TupleStruct(t) if t.qself.is_none() => {
                if let Some(owner) = t.path.segments.iter().rev().nth(1) {
                    self.record(owner);
                }
            }
            Pat::Path(t) if t.qself.is_none() => {
                if let Some(marker) = t.path.segments.last().filter(|s| s.ident == "PhantomData") {
                    self.record(marker);
                }
            }
            _ => (),
        }
        visit::visit_pat(self, p);
    }
}

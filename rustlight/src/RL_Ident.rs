use ::std::convert::identity;
use crate::Bytes::List;
use crate::HOL::Equal;
use crate::List::append;
use crate::List::mapa;
use crate::Option::bind;
use crate::Option::map_option;
use crate::RustLight::Option;

use std::rc::Rc;

#[derive(Clone)]
pub enum Ident {
    Raw (u64),
    Local (u64, u64),
    Global (u64, List<u64>),
    Gen (u64)
}

impl Equal for u64 {
    fn equal (native_arg: u64, native_arh: u64) -> bool {
        native_arg.clone() == native_arh.clone()
    }
}

impl Equal for Ident {
    fn equal (x0: Ident, x1: Ident) -> bool {
        match (x0, x1) {
            (Ident::Global (_, _), Ident::Gen (_)) => false,
            (Ident::Gen (_), Ident::Global (_, _)) => false,
            (Ident::Local (_, _), Ident::Gen (_)) => false,
            (Ident::Gen (_), Ident::Local (_, _)) => false,
            (Ident::Local (_, _), Ident::Global (_, _)) => false,
            (Ident::Global (_, _), Ident::Local (_, _)) => false,
            (Ident::Raw (_), Ident::Gen (_)) => false,
            (Ident::Gen (_), Ident::Raw (_)) => false,
            (Ident::Raw (_), Ident::Global (_, _)) => false,
            (Ident::Global (_, _), Ident::Raw (_)) => false,
            (Ident::Raw (_), Ident::Local (_, _)) => false,
            (Ident::Local (_, _), Ident::Raw (_)) => false,
            (Ident::Gen (x4), Ident::Gen (y4)) => x4.clone() == y4.clone(),
            (Ident::Global (x31, x32), Ident::Global (y31, y32)) => x31.clone() ==
                              y31.clone() &&
                              <List<u64> as Equal>::equal(x32.clone(), y32.clone()),
            (Ident::Local (x21, x22), Ident::Local (y21, y22)) => x21.clone() ==
                            y21.clone() &&
                            x22.clone() == y22.clone(),
            (Ident::Raw (x1), Ident::Raw (y1)) => x1.clone() == y1.clone(),
            _ => panic!("non-exhaustive match")
        }
    }
}

#[derive(Clone)]
pub enum LintPath {
    LintPath (List<List<u8>>)
}

impl Equal for LintPath {
    fn equal (x0: LintPath, x1: LintPath) -> bool {
        let (LintPath::LintPath (x), LintPath::LintPath (ya)) = (x0, x1);
        <List<List<u8>> as Equal>::equal(x.clone(), ya.clone())
    }
}

#[derive(Clone)]
pub enum Lt {
    LtStatic,
    LtAnon,
    LtNamed (u64)
}

#[derive(Clone)]
pub enum Mut {
    Shared,
    Mut
}

#[derive(Clone)]
pub enum Vis {
    Priv,
    Pub,
    PubCrate
}

#[derive(Clone)]
pub enum LintSettings {
    LintSettings (List<LintPath>, Option<List<u8>>)
}

#[derive(Clone)]
pub enum Derive {
    DClone,
    DCopy,
    DPartialEq,
    DEq,
    DDebug
}

#[derive(Clone)]
pub enum Attr {
    Derive (List<Derive>),
    Inline,
    Allow (LintSettings)
}

#[derive(Clone)]
pub enum Member {
    NamedField (u64),
    TupleIdx (u64)
}

#[derive(Clone)]
pub enum Symtab {
    SymTab (List<List<u8>>)
}

#[derive(Clone)]
pub enum PathRef {
    PathRef (List<u64>, Option<List<u64>>)
}

pub fn symbol_position
    (x1ca: List<u8>, x2ca: u64, xa: List<List<u8>>) -> Option<(u64, bool)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(List<u8>, List<List<u8>>)>::None => Option::Some ((x2ca.clone(), false)),
        Option::Some ((y, ys)) => if crate::Bytes::text_equal(x1ca.clone(), y.clone()) {
            Option::Some ((x2ca.clone(), true))
        } else {
            bind(
                crate::RustLight_Index::next(x2ca.clone()),
                (({
                    let ys_cap = ys.clone();
                    let x1ca_cap = x1ca.clone();
                    Rc::new(move |j: u64| -> Option<(u64, bool)> {
                        symbol_position(x1ca_cap.clone(), j.clone(), ys_cap.clone())
                    })
                }) as Rc<dyn Fn(u64) -> Option<(u64, bool)>>)
            )
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn intern (x0: Symtab, name: List<u8>) -> Option<(Symtab, u64)> {
    let (Symtab::SymTab (names), name) = (x0, name);
    map_option(
        (({
            let name_cap = name.clone();
            let names_cap = names.clone();
            Rc::new(move |a: (u64, bool)| -> (Symtab, u64) {
                match a.clone() {
                    (i, found) => (Symtab::SymTab (
                        if found.clone() {
                            names_cap.clone()
                        } else {
                            append(names_cap.clone(), identity::<List<List<u8>>>(List::cons(name_cap.clone(),
   identity::<List<List<u8>>>(List::nil()))))
                        }
                    ), i.clone()),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((u64, bool)) -> (Symtab, u64)>),
        symbol_position(name.clone(), 0u64, names.clone())
    )
}

pub fn spelling (x0: Symtab, i: u64) -> Option<List<u8>> {
    let (Symtab::SymTab (names), i) = (x0, i);
    crate::RustLight_Index::at(names.clone(), i.clone())
}

pub fn sym_clone () -> u64 {
    0u64
}

pub fn lookup_symbol (x0: Symtab, name: List<u8>) -> Option<u64> {
    let (Symtab::SymTab (names), name) = (x0, name);
    match symbol_position(name.clone(), 0u64, names.clone()) {
        Option::<(u64, bool)>::None => Option::<u64>::None,
        Option::Some ((i, true)) => Option::Some (i.clone()),
        Option::Some ((_, false)) => Option::<u64>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn initial_symtab () -> Symtab {
    Symtab::SymTab (mapa(((Rc::new(move |a: List<u8>| -> List<u8> {
        mapa(((Rc::new(move |aa: u8| -> u8 {
            aa.clone()
        })) as Rc<dyn Fn(u8) -> u8>), a.clone())
    })) as Rc<dyn Fn(List<u8>) -> List<u8>>), identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"clone")),
                                   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Copy")),
                        identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Box")),
             identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Rc")),
  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"identity")),
                               identity::<List<List<u8>>>(List::nil())))))))))))))
}

pub fn written_path (x0: PathRef) -> List<u64> {
    let PathRef::PathRef (x1, _) = x0;
    x1.clone()
}

pub fn equal_vis (x0: Vis, x1: Vis) -> bool {
    match (x0, x1) {
        (Vis::Pub, Vis::PubCrate) => false,
        (Vis::PubCrate, Vis::Pub) => false,
        (Vis::Priv, Vis::PubCrate) => false,
        (Vis::PubCrate, Vis::Priv) => false,
        (Vis::Priv, Vis::Pub) => false,
        (Vis::Pub, Vis::Priv) => false,
        (Vis::PubCrate, Vis::PubCrate) => true,
        (Vis::Pub, Vis::Pub) => true,
        (Vis::Priv, Vis::Priv) => true,
        _ => panic!("non-exhaustive match")
    }
}

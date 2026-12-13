use num_bigint::*;
use num_traits::sign::Signed as _;

use ::std::convert::identity;
use crate::Arith::One;
use crate::Bytes::List;
use crate::Fun::comp;
use crate::Fun::id;
use crate::List::append;
use crate::List::concat;
use crate::List::filter;
use crate::List::foldr;
use crate::List::list_all;
use crate::List::mapa;
use crate::List::maps;
use crate::List::member;
use crate::List::null;
use crate::List::remdups;
use crate::List::size_list;
use crate::Option::is_none;
use crate::Option::map_option;
use crate::Product_Type::fst;
use crate::Product_Type::map_prod;
use crate::Product_Type::snd;
use crate::RL_Ident::Attr;
use crate::RL_Ident::Derive;
use crate::RL_Ident::Ident;
use crate::RL_Ident::LintPath;
use crate::RL_Ident::LintSettings;
use crate::RL_Ident::Lt;
use crate::RL_Ident::Member;
use crate::RL_Ident::Mut;
use crate::RL_Ident::PathRef;
use crate::RL_Ident::Symtab;
use crate::RL_Ident::Vis;
use crate::RL_Ident::sym_clone;
use crate::RL_Ops::Bop;
use crate::RL_Ops::Lit;
use crate::RL_Ops::RangeK;
use crate::RL_Ops::Uop;
use crate::RL_Ops::compound_operator;
use crate::RL_Syntax::Arm;
use crate::RL_Syntax::Blk;
use crate::RL_Syntax::Bound;
use crate::RL_Syntax::Crate;
use crate::RL_Syntax::Ekind;
use crate::RL_Syntax::Expr;
use crate::RL_Syntax::Fields;
use crate::RL_Syntax::FnDecl;
use crate::RL_Syntax::FnSig;
use crate::RL_Syntax::Gparam;
use crate::RL_Syntax::Item;
use crate::RL_Syntax::MacroStringLiteral;
use crate::RL_Syntax::Module;
use crate::RL_Syntax::Pat;
use crate::RL_Syntax::Stmt;
use crate::RL_Syntax::UseTree;
use crate::RL_Syntax::Wpred;
use crate::RL_Types::ContainerKind;
use crate::RL_Types::IntTy;
use crate::RL_Types::Ty;
use crate::RL_Types::equal_container_kind;
use crate::RustLight::Option;

use std::rc::Rc;

pub fn pat_bindings (x0: Pat) -> List<Ident> {
    match x0 {
        Pat::PWild => identity::<List<Ident>>(List::nil()),
        Pat::PRawIdent (s) => identity::<List<Ident>>(List::cons(Ident::Raw (s.clone()),
                identity::<List<Ident>>(List::nil()))),
        Pat::PVar (_, x) => identity::<List<Ident>>(List::cons(x.clone(),
              identity::<List<Ident>>(List::nil()))),
        Pat::PAt (_, x, p0) => {
            let p = *p0;
            identity::<List<Ident>>(List::cons(x.clone(),
                                      pat_bindings(p.clone())))
        },
        Pat::PLit (_) => identity::<List<Ident>>(List::nil()),
        Pat::PRef (_, p0) => {
            let p = *p0;
            pat_bindings(p.clone())
        },
        Pat::PTuple (p0) => {
            let ps = *p0;
            maps(((Rc::new(move |a: Pat| -> List<Ident> {
                pat_bindings(a.clone())
            })) as Rc<dyn Fn(Pat) -> List<Ident>>), ps.clone())
        },
        Pat::PCtor (_, p0) => {
            let ps = *p0;
            match map_option(((Rc::new(move |a: List<Pat>| -> List<List<Ident>> {
                mapa(((Rc::new(move |aa: Pat| -> List<Ident> {
                    pat_bindings(aa.clone())
                })) as Rc<dyn Fn(Pat) -> List<Ident>>), a.clone())
            })) as Rc<dyn Fn(List<Pat>) -> List<List<Ident>>>), ps.clone()) {
                Option::<List<List<Ident>>>::None => identity::<List<Ident>>(List::nil()),
                Option::Some (a) => concat(a.clone()),
                _ => panic!("non-exhaustive match")
            }
        },
        Pat::PAssocUnit (_, _, _) => identity::<List<Ident>>(List::nil()),
        Pat::PStruct (_, p0, _) => {
            let fs = *p0;
            maps(((Rc::new(move |a: (u64, List<Ident>)| -> List<Ident> {
                snd(a.clone())
            })) as Rc<dyn Fn((u64, List<Ident>)) -> List<Ident>>), mapa(((Rc::new(move |a: (u64, Pat)| -> (u64, List<Ident>) {
                map_prod(((Rc::new(move |aa: u64| -> u64 {
                    id(aa.clone())
                })) as Rc<dyn Fn(u64) -> u64>), ((Rc::new(move |aa: Pat| -> List<Ident> {
                    pat_bindings(aa.clone())
                })) as Rc<dyn Fn(Pat) -> List<Ident>>), a.clone())
            })) as Rc<dyn Fn((u64, Pat)) -> (u64, List<Ident>)>), fs.clone()))
        },
        Pat::POr (p0) => {
            let ps = *p0;
            remdups(maps(((Rc::new(move |a: Pat| -> List<Ident> {
                pat_bindings(a.clone())
            })) as Rc<dyn Fn(Pat) -> List<Ident>>), ps.clone()))
        },
        Pat::PRange (_, _, _) => identity::<List<Ident>>(List::nil()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn option_list <A> (x0: Option<A>) -> List<A>
where
    A : Clone + 'static
{
    match x0 {
        Option::<A>::None => identity::<List<A>>(List::nil()),
        Option::Some (x) => identity::<List<A>>(List::cons(x.clone(),
          identity::<List<A>>(List::nil()))),
        _ => panic!("non-exhaustive match")
    }
}

pub fn outside
    (bound_names: List<Ident>) -> Rc<dyn Fn(List<Ident>) -> List<Ident>> {
    (({
        let bound_names_cap = bound_names.clone();
        Rc::new(move |a: List<Ident>| -> List<Ident> {
            filter(
                (({
                    let bound_names_capa = bound_names_cap.clone();
                    Rc::new(move |x: Ident| -> bool {
                        ! member(bound_names_capa.clone(), x.clone())
                    })
                }) as Rc<dyn Fn(Ident) -> bool>),
                a.clone()
            )
        })
    }) as Rc<dyn Fn(List<Ident>) -> List<Ident>>)
}

pub fn local_fn_names (x0: Stmt) -> List<Ident> {
    match x0 {
        Stmt::SLocalFn (p0) => match *p0 {
            FnDecl::FnDecl (_, _, p0c, _) => match p0c {
                FnSig::FnSig (s, _, _, _, _) => identity::<List<Ident>>(List::cons(Ident::Raw (s.clone()),
                                  identity::<List<Ident>>(List::nil()))),
                _ => panic!("non-exhaustive match")
            },
            _ => panic!("non-exhaustive match")
        },
        Stmt::SLet (_, _, _) => identity::<List<Ident>>(List::nil()),
        Stmt::SExpr (_, _) => identity::<List<Ident>>(List::nil()),
        Stmt::SReturn (_) => identity::<List<Ident>>(List::nil()),
        Stmt::SBreak => identity::<List<Ident>>(List::nil()),
        Stmt::SContinue => identity::<List<Ident>>(List::nil()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn arg_bindings (x0: FnSig) -> List<Ident> {
    let FnSig::FnSig (_, _, args, _, _) = x0;
    maps(((Rc::new(move |a: (Pat, Ty)| -> List<Ident> {
        (*comp(((Rc::new(move |aa: Pat| -> List<Ident> {
            pat_bindings(aa.clone())
        })) as Rc<dyn Fn(Pat) -> List<Ident>>), ((Rc::new(move |aa: (Pat, Ty)| -> Pat {
            fst(aa.clone())
        })) as Rc<dyn Fn((Pat, Ty)) -> Pat>)))(a.clone())
    })) as Rc<dyn Fn((Pat, Ty)) -> List<Ident>>), args.clone())
}

pub fn fv_arm (x0: Arm) -> List<Ident> {
    match x0 {
        Arm::Arm (p, p0, p1) => {
            let guard = *p0;
            let e = *p1;
            (*outside(pat_bindings(p.clone())))(append(concat(option_list(map_option(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), guard.clone()))), fv_expr(e.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fv_ekind (x0: Ekind) -> List<Ident> {
    match x0 {
        Ekind::ELit (_) => identity::<List<Ident>>(List::nil()),
        Ekind::EVar (x) => match x.clone() {
            Ident::Raw (_) => identity::<List<Ident>>(List::cons(x.clone(),
                identity::<List<Ident>>(List::nil()))),
            Ident::Local (_, _) => identity::<List<Ident>>(List::cons(x.clone(),
                     identity::<List<Ident>>(List::nil()))),
            Ident::Global (_, _) => identity::<List<Ident>>(List::nil()),
            Ident::Gen (_) => identity::<List<Ident>>(List::cons(x.clone(),
                identity::<List<Ident>>(List::nil()))),
            _ => panic!("non-exhaustive match")
        },
        Ekind::EPath (_, _) => identity::<List<Ident>>(List::nil()),
        Ekind::EAssocPath (_, _, _) => identity::<List<Ident>>(List::nil()),
        Ekind::ETuple (p0) => {
            let es = *p0;
            maps(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), es.clone())
        },
        Ekind::EArray (p0) => {
            let es = *p0;
            maps(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), es.clone())
        },
        Ekind::ECtor (_, _, p0) => {
            let es = *p0;
            maps(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), es.clone())
        },
        Ekind::EStruct (_, _, p0) => {
            let fs = *p0;
            maps(((Rc::new(move |a: (u64, List<Ident>)| -> List<Ident> {
                snd(a.clone())
            })) as Rc<dyn Fn((u64, List<Ident>)) -> List<Ident>>), mapa(((Rc::new(move |a: (u64, Expr)| -> (u64, List<Ident>) {
                map_prod(((Rc::new(move |aa: u64| -> u64 {
                    id(aa.clone())
                })) as Rc<dyn Fn(u64) -> u64>), ((Rc::new(move |aa: Expr| -> List<Ident> {
                    fv_expr(aa.clone())
                })) as Rc<dyn Fn(Expr) -> List<Ident>>), a.clone())
            })) as Rc<dyn Fn((u64, Expr)) -> (u64, List<Ident>)>), fs.clone()))
        },
        Ekind::EField (p0, _) => {
            let e = *p0;
            fv_expr(e.clone())
        },
        Ekind::EIndex (p0, p1) => {
            let e = *p0;
            let i = *p1;
            append(fv_expr(e.clone()), fv_expr(i.clone()))
        },
        Ekind::EUnOp (_, p0) => {
            let e = *p0;
            fv_expr(e.clone())
        },
        Ekind::EBinOp (_, p0, p1) => {
            let ea = *p0;
            let e = *p1;
            append(fv_expr(ea.clone()), fv_expr(e.clone()))
        },
        Ekind::ECast (p0, _) => {
            let e = *p0;
            fv_expr(e.clone())
        },
        Ekind::EBorrow (_, p0) => {
            let e = *p0;
            fv_expr(e.clone())
        },
        Ekind::ECall (p0, _, p1) => {
            let e = *p0;
            let args = *p1;
            append(fv_expr(e.clone()), maps(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), args.clone()))
        },
        Ekind::EMethod (p0, _, _, p1, _) => {
            let e = *p0;
            let args = *p1;
            append(fv_expr(e.clone()), maps(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), args.clone()))
        },
        Ekind::ETraitCall (_, _, _, _, p0) => {
            let args = *p0;
            maps(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), args.clone())
        },
        Ekind::EIdentity (_, _, p0) => {
            let e = *p0;
            fv_expr(e.clone())
        },
        Ekind::EBoxNew (_, p0) => {
            let e = *p0;
            fv_expr(e.clone())
        },
        Ekind::ERcNew (_, p0) => {
            let e = *p0;
            fv_expr(e.clone())
        },
        Ekind::EPanic (_) => identity::<List<Ident>>(List::nil()),
        Ekind::EClosure (_, args, _, p0) => {
            let e = *p0;
            (*outside(maps(((Rc::new(move |a: (Pat, Option<Ty>)| -> List<Ident> {
                (*comp(((Rc::new(move |aa: Pat| -> List<Ident> {
                    pat_bindings(aa.clone())
                })) as Rc<dyn Fn(Pat) -> List<Ident>>), ((Rc::new(move |aa: (Pat, Option<Ty>)| -> Pat {
                    fst(aa.clone())
                })) as Rc<dyn Fn((Pat, Option<Ty>)) -> Pat>)))(a.clone())
            })) as Rc<dyn Fn((Pat, Option<Ty>)) -> List<Ident>>), args.clone())))(fv_expr(e.clone()))
        },
        Ekind::EBlock (p0) => {
            let b = *p0;
            fv_blk(b.clone())
        },
        Ekind::EIf (p0, p1, p2) => {
            let c = *p0;
            let b = *p1;
            let alt = *p2;
            append(fv_expr(c.clone()), append(fv_blk(b.clone()), concat(option_list(map_option(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), alt.clone())))))
        },
        Ekind::EIfLet (p, p0, p1, p2) => {
            let c = *p0;
            let b = *p1;
            let alt = *p2;
            append(fv_expr(c.clone()), append((*outside(pat_bindings(p.clone())))(fv_blk(b.clone())), concat(option_list(map_option(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), alt.clone())))))
        },
        Ekind::EIfLetChain (p0, p1, p2) => {
            let cs = *p0;
            let b = *p1;
            let alt = *p2;
            append((*foldr(((Rc::new(move |a: (Option<Pat>, Expr), ba: List<Ident>| -> List<Ident> {
                (*(*comp(
                    ((Rc::new(move |aa: (List<Ident>, List<Ident>)| {
                        match aa.clone() {
                            (bound_names, refs) => (({
                                let bound_names_cap = bound_names.clone();
                                let refs_cap = refs.clone();
                                Rc::new(move |later: List<Ident>| -> List<Ident> {
                                    append(refs_cap.clone(), (*outside(bound_names_cap.clone()))(later.clone()))
                                })
                            }) as Rc<dyn Fn(List<Ident>) -> List<Ident>>),
                            _ => panic!("non-exhaustive match")
                        }
                    })) as Rc<dyn Fn((List<Ident>, List<Ident>)) -> Rc<dyn Fn(List<Ident>) -> List<Ident>>>),
                    ((Rc::new(move |aa: (Option<Pat>, Expr)| -> (List<Ident>, List<Ident>) {
                        map_prod(
                            ((Rc::new(move |ab: Option<Pat>| -> List<Ident> {
                                match ab.clone() {
                                    Option::<Pat>::None => identity::<List<Ident>>(List::nil()),
                                    Option::Some (ac) => pat_bindings(ac.clone()),
                                    _ => panic!("non-exhaustive match")
                                }
                            })) as Rc<dyn Fn(Option<Pat>) -> List<Ident>>),
                            ((Rc::new(move |ab: Expr| -> List<Ident> {
                                fv_expr(ab.clone())
                            })) as Rc<dyn Fn(Expr) -> List<Ident>>),
                            aa.clone()
                        )
                    })) as Rc<dyn Fn((Option<Pat>, Expr)) -> (List<Ident>, List<Ident>)>)
                ))(a.clone()))(ba.clone())
            })) as Rc<dyn Fn((Option<Pat>, Expr),
                              List<Ident>) -> List<Ident>>), cs.clone()))(fv_blk(b.clone())), concat(option_list(map_option(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), alt.clone()))))
        },
        Ekind::EMatch (p0, p1) => {
            let e = *p0;
            let arms = *p1;
            append(fv_expr(e.clone()), maps(((Rc::new(move |a: Arm| -> List<Ident> {
                fv_arm(a.clone())
            })) as Rc<dyn Fn(Arm) -> List<Ident>>), arms.clone()))
        },
        Ekind::ELoop (p0) => {
            let b = *p0;
            fv_blk(b.clone())
        },
        Ekind::EWhile (p0, p1) => {
            let c = *p0;
            let b = *p1;
            append(fv_expr(c.clone()), fv_blk(b.clone()))
        },
        Ekind::EAssign (p0, p1) => {
            let e = *p0;
            let rhs = *p1;
            append(fv_expr(e.clone()), fv_expr(rhs.clone()))
        },
        Ekind::EAssignOp (_, p0, p1) => {
            let e = *p0;
            let rhs = *p1;
            append(fv_expr(e.clone()), fv_expr(rhs.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fv_expr (x0: Expr) -> List<Ident> {
    match x0 {
        Expr::Expr (p0, _) => {
            let k = *p0;
            fv_ekind(k.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fv_stmt (x0: Stmt) -> (List<Ident>, List<Ident>) {
    match x0 {
        Stmt::SLet (p, _, p0) => {
            let init = *p0;
            (pat_bindings(p.clone()), concat(option_list(map_option(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), init.clone()))))
        },
        Stmt::SExpr (p0, _) => {
            let e = *p0;
            (identity::<List<Ident>>(List::nil()), fv_expr(e.clone()))
        },
        Stmt::SReturn (p0) => {
            let e = *p0;
            (identity::<List<Ident>>(List::nil()), concat(option_list(map_option(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), e.clone()))))
        },
        Stmt::SBreak => (identity::<List<Ident>>(List::nil()), identity::<List<Ident>>(List::nil())),
        Stmt::SContinue => (identity::<List<Ident>>(List::nil()), identity::<List<Ident>>(List::nil())),
        Stmt::SLocalFn (p0) => {
            let f = *p0;
            (identity::<List<Ident>>(List::nil()), fv_fn_decl(f.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fv_blk (x0: Blk) -> List<Ident> {
    match x0 {
        Blk::Body (p0, p1) => {
            let ss = *p0;
            let tail = *p1;
            (*outside(maps(((Rc::new(move |a: Stmt| -> List<Ident> {
                local_fn_names(a.clone())
            })) as Rc<dyn Fn(Stmt) -> List<Ident>>), ss.clone())))((*foldr(((Rc::new(move |a: Stmt, b: List<Ident>| -> List<Ident> {
                (*(*comp(
                    ((Rc::new(move |aa: (List<Ident>, List<Ident>)| {
                        match aa.clone() {
                            (bound_names, refs) => (({
                                let bound_names_cap = bound_names.clone();
                                let refs_cap = refs.clone();
                                Rc::new(move |later: List<Ident>| -> List<Ident> {
                                    append(refs_cap.clone(), (*outside(bound_names_cap.clone()))(later.clone()))
                                })
                            }) as Rc<dyn Fn(List<Ident>) -> List<Ident>>),
                            _ => panic!("non-exhaustive match")
                        }
                    })) as Rc<dyn Fn((List<Ident>, List<Ident>)) -> Rc<dyn Fn(List<Ident>) -> List<Ident>>>),
                    ((Rc::new(move |aa: Stmt| -> (List<Ident>, List<Ident>) {
                        fv_stmt(aa.clone())
                    })) as Rc<dyn Fn(Stmt) -> (List<Ident>, List<Ident>)>)
                ))(a.clone()))(b.clone())
            })) as Rc<dyn Fn(Stmt,
                              List<Ident>) -> List<Ident>>), ss.clone()))(concat(option_list(map_option(((Rc::new(move |a: Expr| -> List<Ident> {
                fv_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> List<Ident>>), tail.clone())))))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fv_fn_decl (x0: FnDecl) -> List<Ident> {
    match x0 {
        FnDecl::FnDecl (_, _, siga, p0) => {
            let b = *p0;
            (*outside(arg_bindings(siga.clone())))(fv_blk(b.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn all_opt <A> (f: Rc<dyn Fn(A) -> bool>, x: Option<A>) -> bool
where
    A : Clone + 'static
{
    match x.clone() {
        Option::<A>::None => true,
        Option::Some (a) => (*f)(a.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn map_arm (f: Rc<dyn Fn(Expr) -> Expr>, x1: Arm) -> Arm {
    match (f, x1) {
        (f, Arm::Arm (p, p0, p1)) => {
            let guard = *p0;
            let e = *p1;
            Arm::Arm (p.clone(), Box::new(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), guard.clone())), Box::new(map_expr(f.clone(), e.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn map_ekind (f: Rc<dyn Fn(Expr) -> Expr>, x1: Ekind) -> Ekind {
    match (f, x1) {
        (_, Ekind::ELit (l)) => Ekind::ELit (l.clone()),
        (_, Ekind::EVar (x)) => Ekind::EVar (x.clone()),
        (_, Ekind::EPath (path, ts)) => Ekind::EPath (path.clone(), ts.clone()),
        (_, Ekind::EAssocPath (p, ts, n)) => Ekind::EAssocPath (p.clone(), ts.clone(), n.clone()),
        (f, Ekind::ETuple (p0)) => {
            let es = *p0;
            Ekind::ETuple (Box::new(mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), es.clone())))
        },
        (f, Ekind::EArray (p0)) => {
            let es = *p0;
            Ekind::EArray (Box::new(mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), es.clone())))
        },
        (f, Ekind::ECtor (path, ts, p0)) => {
            let es = *p0;
            Ekind::ECtor (path.clone(), ts.clone(), Box::new(mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), es.clone())))
        },
        (f, Ekind::EStruct (path, ts, p0)) => {
            let fs = *p0;
            Ekind::EStruct (path.clone(), ts.clone(), Box::new(mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: (u64, Expr)| -> (u64, Expr) {
                    map_prod(((Rc::new(move |aa: u64| -> u64 {
                        id(aa.clone())
                    })) as Rc<dyn Fn(u64) -> u64>), (({
                        let f_capa = f_cap.clone();
                        Rc::new(move |aa: Expr| -> Expr {
                            map_expr(f_capa.clone(), aa.clone())
                        })
                    }) as Rc<dyn Fn(Expr) -> Expr>), a.clone())
                })
            }) as Rc<dyn Fn((u64, Expr)) -> (u64, Expr)>), fs.clone())))
        },
        (f, Ekind::EField (p0, fld)) => {
            let e = *p0;
            Ekind::EField (Box::new(map_expr(f.clone(), e.clone())), fld.clone())
        },
        (f, Ekind::EIndex (p0, p1)) => {
            let e = *p0;
            let i = *p1;
            Ekind::EIndex (Box::new(map_expr(f.clone(), e.clone())), Box::new(map_expr(f.clone(), i.clone())))
        },
        (f, Ekind::EUnOp (opr, p0)) => {
            let e = *p0;
            Ekind::EUnOp (opr.clone(), Box::new(map_expr(f.clone(), e.clone())))
        },
        (f, Ekind::EBinOp (opr, p0, p1)) => {
            let ea = *p0;
            let e = *p1;
            Ekind::EBinOp (opr.clone(), Box::new(map_expr(f.clone(), ea.clone())), Box::new(map_expr(f.clone(), e.clone())))
        },
        (f, Ekind::ECast (p0, t)) => {
            let e = *p0;
            Ekind::ECast (Box::new(map_expr(f.clone(), e.clone())), t.clone())
        },
        (f, Ekind::EBorrow (m, p0)) => {
            let e = *p0;
            Ekind::EBorrow (m.clone(), Box::new(map_expr(f.clone(), e.clone())))
        },
        (f, Ekind::ECall (p0, ts, p1)) => {
            let e = *p0;
            let args = *p1;
            Ekind::ECall (Box::new(map_expr(f.clone(), e.clone())), ts.clone(), Box::new(mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), args.clone())))
        },
        (f, Ekind::EMethod (p0, s, ts, p1, target)) => {
            let e = *p0;
            let args = *p1;
            Ekind::EMethod (Box::new(map_expr(f.clone(), e.clone())), s.clone(), ts.clone(), Box::new(mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), args.clone())), target.clone())
        },
        (f, Ekind::ETraitCall (tr, t, s, ts, p0)) => {
            let args = *p0;
            Ekind::ETraitCall (tr.clone(), t.clone(), s.clone(), ts.clone(), Box::new(mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), args.clone())))
        },
        (f, Ekind::EIdentity (p, ts, p0)) => {
            let e = *p0;
            Ekind::EIdentity (p.clone(), ts.clone(), Box::new(map_expr(f.clone(), e.clone())))
        },
        (f, Ekind::EBoxNew (p, p0)) => {
            let e = *p0;
            Ekind::EBoxNew (p.clone(), Box::new(map_expr(f.clone(), e.clone())))
        },
        (f, Ekind::ERcNew (p, p0)) => {
            let e = *p0;
            Ekind::ERcNew (p.clone(), Box::new(map_expr(f.clone(), e.clone())))
        },
        (_, Ekind::EPanic (msg)) => Ekind::EPanic (msg.clone()),
        (f, Ekind::EClosure (mv, args, ret, p0)) => {
            let e = *p0;
            Ekind::EClosure (mv.clone(), args.clone(), ret.clone(), Box::new(map_expr(f.clone(), e.clone())))
        },
        (f, Ekind::EBlock (p0)) => {
            let b = *p0;
            Ekind::EBlock (Box::new(map_blk(f.clone(), b.clone())))
        },
        (f, Ekind::EIf (p0, p1, p2)) => {
            let c = *p0;
            let b = *p1;
            let alt = *p2;
            Ekind::EIf (Box::new(map_expr(f.clone(), c.clone())), Box::new(map_blk(f.clone(), b.clone())), Box::new(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), alt.clone())))
        },
        (f, Ekind::EIfLet (p, p0, p1, p2)) => {
            let c = *p0;
            let b = *p1;
            let alt = *p2;
            Ekind::EIfLet (p.clone(), Box::new(map_expr(f.clone(), c.clone())), Box::new(map_blk(f.clone(), b.clone())), Box::new(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), alt.clone())))
        },
        (f, Ekind::EIfLetChain (p0, p1, p2)) => {
            let cs = *p0;
            let b = *p1;
            let alt = *p2;
            Ekind::EIfLetChain (Box::new(mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: (Option<Pat>, Expr)| -> (Option<Pat>, Expr) {
                    map_prod(((Rc::new(move |aa: Option<Pat>| -> Option<Pat> {
                        id(aa.clone())
                    })) as Rc<dyn Fn(Option<Pat>) -> Option<Pat>>), (({
                        let f_capa = f_cap.clone();
                        Rc::new(move |aa: Expr| -> Expr {
                            map_expr(f_capa.clone(), aa.clone())
                        })
                    }) as Rc<dyn Fn(Expr) -> Expr>), a.clone())
                })
            }) as Rc<dyn Fn((Option<Pat>, Expr)) -> (Option<Pat>, Expr)>), cs.clone())), Box::new(map_blk(f.clone(), b.clone())), Box::new(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), alt.clone())))
        },
        (f, Ekind::EMatch (p0, p1)) => {
            let e = *p0;
            let arms = *p1;
            Ekind::EMatch (Box::new(map_expr(f.clone(), e.clone())), Box::new(mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Arm| -> Arm {
                    map_arm(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Arm) -> Arm>), arms.clone())))
        },
        (f, Ekind::ELoop (p0)) => {
            let b = *p0;
            Ekind::ELoop (Box::new(map_blk(f.clone(), b.clone())))
        },
        (f, Ekind::EWhile (p0, p1)) => {
            let c = *p0;
            let b = *p1;
            Ekind::EWhile (Box::new(map_expr(f.clone(), c.clone())), Box::new(map_blk(f.clone(), b.clone())))
        },
        (f, Ekind::EAssign (p0, p1)) => {
            let e = *p0;
            let rhs = *p1;
            Ekind::EAssign (Box::new(map_expr(f.clone(), e.clone())), Box::new(map_expr(f.clone(), rhs.clone())))
        },
        (f, Ekind::EAssignOp (op, p0, p1)) => {
            let e = *p0;
            let rhs = *p1;
            Ekind::EAssignOp (op.clone(), Box::new(map_expr(f.clone(), e.clone())), Box::new(map_expr(f.clone(), rhs.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn map_expr (f: Rc<dyn Fn(Expr) -> Expr>, x1: Expr) -> Expr {
    match (f, x1) {
        (f, Expr::Expr (p0, ann)) => {
            let k = *p0;
            (*f)(Expr::Expr (Box::new(map_ekind(f.clone(), k.clone())), ann.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn map_stmt (f: Rc<dyn Fn(Expr) -> Expr>, x1: Stmt) -> Stmt {
    match (f, x1) {
        (f, Stmt::SLet (p, ann, p0)) => {
            let init = *p0;
            Stmt::SLet (p.clone(), ann.clone(), Box::new(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), init.clone())))
        },
        (f, Stmt::SExpr (p0, semi)) => {
            let e = *p0;
            Stmt::SExpr (Box::new(map_expr(f.clone(), e.clone())), semi.clone())
        },
        (f, Stmt::SReturn (p0)) => {
            let e = *p0;
            Stmt::SReturn (Box::new(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), e.clone())))
        },
        (_, Stmt::SBreak) => Stmt::SBreak,
        (_, Stmt::SContinue) => Stmt::SContinue,
        (f, Stmt::SLocalFn (p0)) => {
            let decl = *p0;
            Stmt::SLocalFn (Box::new(map_fn_decl(f.clone(), decl.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn map_blk (f: Rc<dyn Fn(Expr) -> Expr>, x1: Blk) -> Blk {
    match (f, x1) {
        (f, Blk::Body (p0, p1)) => {
            let ss = *p0;
            let tail = *p1;
            Blk::Body (Box::new(mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Stmt| -> Stmt {
                    map_stmt(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Stmt) -> Stmt>), ss.clone())), Box::new(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> Expr {
                    map_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), tail.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn map_fn_decl (f: Rc<dyn Fn(Expr) -> Expr>, x1: FnDecl) -> FnDecl {
    match (f, x1) {
        (f, FnDecl::FnDecl (attrs, v, siga, p0)) => {
            let b = *p0;
            FnDecl::FnDecl (attrs.clone(), v.clone(), siga.clone(), Box::new(map_blk(f.clone(), b.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fold_arm <A> (f: Rc<dyn Fn(Expr, List<A>) -> A>, x1: Arm) -> List<A>
where
    A : Clone + 'static
{
    match (f, x1) {
        (f, Arm::Arm (_, p0, p1)) => {
            let guard = *p0;
            let e = *p1;
            append(option_list(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), guard.clone())), identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
 identity::<List<A>>(List::nil()))))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fold_ekind <A> (f: Rc<dyn Fn(Expr, List<A>) -> A>, x1: Ekind) -> List<A>
where
    A : Clone + 'static
{
    match (f, x1) {
        (_, Ekind::ELit (_)) => identity::<List<A>>(List::nil()),
        (_, Ekind::EVar (_)) => identity::<List<A>>(List::nil()),
        (_, Ekind::EPath (_, _)) => identity::<List<A>>(List::nil()),
        (_, Ekind::EAssocPath (_, _, _)) => identity::<List<A>>(List::nil()),
        (f, Ekind::ETuple (p0)) => {
            let es = *p0;
            mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), es.clone())
        },
        (f, Ekind::EArray (p0)) => {
            let es = *p0;
            mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), es.clone())
        },
        (f, Ekind::ECtor (_, _, p0)) => {
            let es = *p0;
            mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), es.clone())
        },
        (f, Ekind::EStruct (_, _, p0)) => {
            let fs = *p0;
            mapa(((Rc::new(move |a: (u64, A)| -> A {
                snd(a.clone())
            })) as Rc<dyn Fn((u64, A)) -> A>), mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: (u64, Expr)| -> (u64, A) {
                    map_prod(((Rc::new(move |aa: u64| -> u64 {
                        id(aa.clone())
                    })) as Rc<dyn Fn(u64) -> u64>), (({
                        let f_capa = f_cap.clone();
                        Rc::new(move |aa: Expr| -> A {
                            fold_expr(f_capa.clone(), aa.clone())
                        })
                    }) as Rc<dyn Fn(Expr) -> A>), a.clone())
                })
            }) as Rc<dyn Fn((u64, Expr)) -> (u64, A)>), fs.clone()))
        },
        (f, Ekind::EField (p0, _)) => {
            let e = *p0;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::nil())))
        },
        (f, Ekind::EIndex (p0, p1)) => {
            let e = *p0;
            let i = *p1;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::cons(fold_expr(f.clone(), i.clone()),
                identity::<List<A>>(List::nil())))))
        },
        (f, Ekind::EUnOp (_, p0)) => {
            let e = *p0;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::nil())))
        },
        (f, Ekind::EBinOp (_, p0, p1)) => {
            let ea = *p0;
            let e = *p1;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), ea.clone()),
                                  identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                identity::<List<A>>(List::nil())))))
        },
        (f, Ekind::ECast (p0, _)) => {
            let e = *p0;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::nil())))
        },
        (f, Ekind::EBorrow (_, p0)) => {
            let e = *p0;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::nil())))
        },
        (f, Ekind::ECall (p0, _, p1)) => {
            let e = *p0;
            let args = *p1;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
            mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), args.clone())))
        },
        (f, Ekind::EMethod (p0, _, _, p1, _)) => {
            let e = *p0;
            let args = *p1;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
            mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), args.clone())))
        },
        (f, Ekind::ETraitCall (_, _, _, _, p0)) => {
            let args = *p0;
            mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), args.clone())
        },
        (f, Ekind::EIdentity (_, _, p0)) => {
            let e = *p0;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::nil())))
        },
        (f, Ekind::EBoxNew (_, p0)) => {
            let e = *p0;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::nil())))
        },
        (f, Ekind::ERcNew (_, p0)) => {
            let e = *p0;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::nil())))
        },
        (_, Ekind::EPanic (_)) => identity::<List<A>>(List::nil()),
        (f, Ekind::EClosure (_, _, _, p0)) => {
            let e = *p0;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::nil())))
        },
        (f, Ekind::EBlock (p0)) => {
            let b = *p0;
            fold_blk(f.clone(), b.clone())
        },
        (f, Ekind::EIf (p0, p1, p2)) => {
            let c = *p0;
            let b = *p1;
            let alt = *p2;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), c.clone()),
            append(fold_blk(f.clone(), b.clone()), option_list(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), alt.clone())))))
        },
        (f, Ekind::EIfLet (_, p0, p1, p2)) => {
            let c = *p0;
            let b = *p1;
            let alt = *p2;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), c.clone()),
            append(fold_blk(f.clone(), b.clone()), option_list(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), alt.clone())))))
        },
        (f, Ekind::EIfLetChain (p0, p1, p2)) => {
            let cs = *p0;
            let b = *p1;
            let alt = *p2;
            append(mapa(((Rc::new(move |a: (Option<Pat>, A)| -> A {
                snd(a.clone())
            })) as Rc<dyn Fn((Option<Pat>, A)) -> A>), mapa((({
                let f_cap = f.clone();
                Rc::new(move |a: (Option<Pat>, Expr)| -> (Option<Pat>, A) {
                    map_prod(((Rc::new(move |aa: Option<Pat>| -> Option<Pat> {
                        id(aa.clone())
                    })) as Rc<dyn Fn(Option<Pat>) -> Option<Pat>>), (({
                        let f_capa = f_cap.clone();
                        Rc::new(move |aa: Expr| -> A {
                            fold_expr(f_capa.clone(), aa.clone())
                        })
                    }) as Rc<dyn Fn(Expr) -> A>), a.clone())
                })
            }) as Rc<dyn Fn((Option<Pat>, Expr)) -> (Option<Pat>, A)>), cs.clone())), append(fold_blk(f.clone(), b.clone()), option_list(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), alt.clone()))))
        },
        (f, Ekind::EMatch (p0, p1)) => {
            let e = *p0;
            let arms = *p1;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
            maps((({
                let f_cap = f.clone();
                Rc::new(move |a: Arm| -> List<A> {
                    fold_arm(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Arm) -> List<A>>), arms.clone())))
        },
        (f, Ekind::ELoop (p0)) => {
            let b = *p0;
            fold_blk(f.clone(), b.clone())
        },
        (f, Ekind::EWhile (p0, p1)) => {
            let c = *p0;
            let b = *p1;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), c.clone()),
                                  fold_blk(f.clone(), b.clone())))
        },
        (f, Ekind::EAssign (p0, p1)) => {
            let e = *p0;
            let rhs = *p1;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::cons(fold_expr(f.clone(), rhs.clone()),
                identity::<List<A>>(List::nil())))))
        },
        (f, Ekind::EAssignOp (_, p0, p1)) => {
            let e = *p0;
            let rhs = *p1;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::cons(fold_expr(f.clone(), rhs.clone()),
                identity::<List<A>>(List::nil())))))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fold_expr <A> (f: Rc<dyn Fn(Expr, List<A>) -> A>, x1: Expr) -> A
where
    A : Clone + 'static
{
    match (f, x1) {
        (f, Expr::Expr (p0, ann)) => {
            let k = *p0;
            (*f)(Expr::Expr (Box::new(k.clone()), ann.clone()), fold_ekind(f.clone(), k.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fold_stmt <A> (f: Rc<dyn Fn(Expr, List<A>) -> A>, x1: Stmt) -> List<A>
where
    A : Clone + 'static
{
    match (f, x1) {
        (f, Stmt::SLet (_, _, p0)) => {
            let init = *p0;
            option_list(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), init.clone()))
        },
        (f, Stmt::SExpr (p0, _)) => {
            let e = *p0;
            identity::<List<A>>(List::cons(fold_expr(f.clone(), e.clone()),
                                  identity::<List<A>>(List::nil())))
        },
        (f, Stmt::SReturn (p0)) => {
            let e = *p0;
            option_list(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), e.clone()))
        },
        (_, Stmt::SBreak) => identity::<List<A>>(List::nil()),
        (_, Stmt::SContinue) => identity::<List<A>>(List::nil()),
        (f, Stmt::SLocalFn (p0)) => {
            let decl = *p0;
            fold_fn_decl(f.clone(), decl.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fold_blk <A> (f: Rc<dyn Fn(Expr, List<A>) -> A>, x1: Blk) -> List<A>
where
    A : Clone + 'static
{
    match (f, x1) {
        (f, Blk::Body (p0, p1)) => {
            let ss = *p0;
            let tail = *p1;
            append(maps((({
                let f_cap = f.clone();
                Rc::new(move |a: Stmt| -> List<A> {
                    fold_stmt(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Stmt) -> List<A>>), ss.clone()), option_list(map_option((({
                let f_cap = f.clone();
                Rc::new(move |a: Expr| -> A {
                    fold_expr(f_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Expr) -> A>), tail.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn fold_fn_decl <A>
    (f: Rc<dyn Fn(Expr, List<A>) -> A>, x1: FnDecl) -> List<A>
where
    A : Clone + 'static
{
    match (f, x1) {
        (f, FnDecl::FnDecl (_, _, _, p0)) => {
            let b = *p0;
            fold_blk(f.clone(), b.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn free_vars (e: Expr) -> List<Ident> {
    remdups(fv_expr(e.clone()))
}

pub fn wf_mono_ty (x0: Ty) -> bool {
    match x0 {
        Ty::TyUnit => true,
        Ty::TyBool => true,
        Ty::TyInt (_) => true,
        Ty::TyNever => true,
        Ty::TyTuple (p0) => {
            let ts = *p0;
            list_all(((Rc::new(move |a: Ty| -> bool {
                wf_mono_ty(a.clone())
            })) as Rc<dyn Fn(Ty) -> bool>), ts.clone())
        },
        Ty::TyRef (_, _, p0) => {
            let t = *p0;
            wf_mono_ty(t.clone())
        },
        Ty::TyBox (p0) => {
            let t = *p0;
            wf_mono_ty(t.clone())
        },
        Ty::TyRc (p0) => {
            let t = *p0;
            wf_mono_ty(t.clone())
        },
        Ty::TyContainer (_, k, p0) => {
            let t = *p0;
            ! equal_container_kind(k.clone(), ContainerKind::CPhantom) &&
              wf_mono_ty(t.clone())
        },
        Ty::TyAdt (_, p0) => {
            let ts = *p0;
            null(ts.clone())
        },
        Ty::TyBigInt => false,
        Ty::TyStr => false,
        Ty::TyDynFn (_, _) => false,
        Ty::TyPhantom (_) => false,
        Ty::TySlice (_) => false,
        Ty::TyArray (_, _) => false,
        Ty::TyVar (_) => false,
        Ty::TySelf => false,
        Ty::TyInfer => false,
        _ => panic!("non-exhaustive match")
    }
}

pub fn mono_annotation (k: Ekind, t: Ty) -> bool {
    match t.clone() {
        Ty::TyUnit => wf_mono_ty(t.clone()),
        Ty::TyBool => wf_mono_ty(t.clone()),
        Ty::TyInt (_) => wf_mono_ty(t.clone()),
        Ty::TyBigInt => wf_mono_ty(t.clone()),
        Ty::TyStr => wf_mono_ty(t.clone()),
        Ty::TyNever => wf_mono_ty(t.clone()),
        Ty::TyTuple (_) => wf_mono_ty(t.clone()),
        Ty::TyRef (_, _, _) => wf_mono_ty(t.clone()),
        Ty::TyBox (_) => wf_mono_ty(t.clone()),
        Ty::TyRc (_) => wf_mono_ty(t.clone()),
        Ty::TyDynFn (p0, p1) => {
            let args = *p0;
            let ret = *p1;
            (match k.clone() {
                Ekind::ELit (_) => false,
                Ekind::EVar (Ident::Raw (_)) => false,
                Ekind::EVar (Ident::Local (_, _)) => false,
                Ekind::EVar (Ident::Global (_, _)) => true,
                Ekind::EVar (Ident::Gen (_)) => false,
                Ekind::EPath (_, xs) => match crate::Bytes::uncons(xs.clone()) {
                    Option::<(Ty, List<Ty>)>::None => true,
                    Option::Some ((_, _)) => false,
                    _ => panic!("non-exhaustive match")
                },
                Ekind::EAssocPath (_, _, _) => false,
                Ekind::ETuple (_) => false,
                Ekind::EArray (_) => false,
                Ekind::ECtor (_, _, _) => false,
                Ekind::EStruct (_, _, _) => false,
                Ekind::EField (_, _) => false,
                Ekind::EIndex (_, _) => false,
                Ekind::EUnOp (_, _) => false,
                Ekind::EBinOp (_, _, _) => false,
                Ekind::ECast (_, _) => false,
                Ekind::EBorrow (_, _) => false,
                Ekind::ECall (_, _, _) => false,
                Ekind::EMethod (_, _, _, _, _) => false,
                Ekind::ETraitCall (_, _, _, _, _) => false,
                Ekind::EIdentity (_, _, _) => false,
                Ekind::EBoxNew (_, _) => false,
                Ekind::ERcNew (_, _) => false,
                Ekind::EPanic (_) => false,
                Ekind::EClosure (_, _, _, _) => false,
                Ekind::EBlock (_) => false,
                Ekind::EIf (_, _, _) => false,
                Ekind::EIfLet (_, _, _, _) => false,
                Ekind::EIfLetChain (_, _, _) => false,
                Ekind::EMatch (_, _) => false,
                Ekind::ELoop (_) => false,
                Ekind::EWhile (_, _) => false,
                Ekind::EAssign (_, _) => false,
                Ekind::EAssignOp (_, _, _) => false,
                _ => panic!("non-exhaustive match")
            }) &&
            (list_all(((Rc::new(move |a: Ty| -> bool {
                wf_mono_ty(a.clone())
            })) as Rc<dyn Fn(Ty) -> bool>), args.clone()) &&
            wf_mono_ty(ret.clone()))
        },
        Ty::TyPhantom (_) => wf_mono_ty(t.clone()),
        Ty::TyAdt (_, _) => wf_mono_ty(t.clone()),
        Ty::TySlice (_) => wf_mono_ty(t.clone()),
        Ty::TyArray (_, _) => wf_mono_ty(t.clone()),
        Ty::TyVar (_) => wf_mono_ty(t.clone()),
        Ty::TySelf => wf_mono_ty(t.clone()),
        Ty::TyInfer => wf_mono_ty(t.clone()),
        Ty::TyContainer (_, _, _) => wf_mono_ty(t.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_lit (x0: Lit) -> bool {
    match x0 {
        Lit::LUnit => true,
        Lit::LBool (_) => true,
        Lit::LInt (_, _) => true,
        Lit::LByte (_) => true,
        Lit::LChar (_) => false,
        Lit::LStr (_) => false,
        Lit::LByteStr (_) => false,
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_pat (x0: Pat) -> bool {
    match x0 {
        Pat::PWild => true,
        Pat::PRawIdent (_) => true,
        Pat::PVar (_, _) => true,
        Pat::PAt (_, _, p0) => {
            let p = *p0;
            wf_mono_pat(p.clone())
        },
        Pat::PLit (l) => wf_mono_lit(l.clone()),
        Pat::PRef (_, p0) => {
            let p = *p0;
            wf_mono_pat(p.clone())
        },
        Pat::PTuple (p0) => {
            let ps = *p0;
            list_all(((Rc::new(move |a: Pat| -> bool {
                wf_mono_pat(a.clone())
            })) as Rc<dyn Fn(Pat) -> bool>), ps.clone())
        },
        Pat::PCtor (_, p0) => {
            let ps = *p0;
            all_opt(((Rc::new(move |a: List<Pat>| -> bool {
                list_all(((Rc::new(move |aa: Pat| -> bool {
                    wf_mono_pat(aa.clone())
                })) as Rc<dyn Fn(Pat) -> bool>), a.clone())
            })) as Rc<dyn Fn(List<Pat>) -> bool>), ps.clone())
        },
        Pat::PAssocUnit (_, _, _) => false,
        Pat::PStruct (_, p0, _) => {
            let fs = *p0;
            list_all(
                ((Rc::new(move |a: (u64, Pat)| -> bool {
                    match a.clone() {
                        (_, aa) => wf_mono_pat(aa.clone()),
                        _ => panic!("non-exhaustive match")
                    }
                })) as Rc<dyn Fn((u64, Pat)) -> bool>),
                fs.clone()
            )
        },
        Pat::POr (p0) => {
            let ps = *p0;
            list_all(((Rc::new(move |a: Pat| -> bool {
                wf_mono_pat(a.clone())
            })) as Rc<dyn Fn(Pat) -> bool>), ps.clone())
        },
        Pat::PRange (lo, _, hi) => all_opt(((Rc::new(move |a: Lit| -> bool {
            wf_mono_lit(a.clone())
        })) as Rc<dyn Fn(Lit) -> bool>), lo.clone()) &&
        all_opt(((Rc::new(move |a: Lit| -> bool {
            wf_mono_lit(a.clone())
        })) as Rc<dyn Fn(Lit) -> bool>), hi.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_fn_sig (x0: FnSig) -> bool {
    let FnSig::FnSig (_, gs, args, ret, ws) = x0;
    null(gs.clone()) &&
    (list_all(
        ((Rc::new(move |a: (Pat, Ty)| -> bool {
            match a.clone() {
                (p, t) => wf_mono_pat(p.clone()) && wf_mono_ty(t.clone()),
                _ => panic!("non-exhaustive match")
            }
        })) as Rc<dyn Fn((Pat, Ty)) -> bool>),
        args.clone()
    ) &&
    (all_opt(((Rc::new(move |a: Ty| -> bool {
        wf_mono_ty(a.clone())
    })) as Rc<dyn Fn(Ty) -> bool>), ret.clone()) && null(ws.clone())))
}

pub fn wf_mono_lint (x0: LintSettings) -> bool {
    let LintSettings::LintSettings (ps, _) = x0;
    ! member(ps.clone(), LintPath::LintPath (identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"overflowing_literals")),
                                  identity::<List<List<u8>>>(List::nil())))))
}

pub fn wf_mono_attr (x0: Attr) -> bool {
    match x0 {
        Attr::Allow (spec) => wf_mono_lint(spec.clone()),
        Attr::Derive (_) => true,
        Attr::Inline => true,
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_arm (x0: Arm) -> bool {
    match x0 {
        Arm::Arm (p, p0, p1) => {
            let guard = *p0;
            let e = *p1;
            wf_mono_pat(p.clone()) &&
            (all_opt(((Rc::new(move |a: Expr| -> bool {
                wf_mono_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> bool>), guard.clone()) &&
            wf_mono_expr(e.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_ekind (x0: Ekind) -> bool {
    match x0 {
        Ekind::ELit (l) => wf_mono_lit(l.clone()),
        Ekind::EVar (_) => true,
        Ekind::EPath (_, ts) => null(ts.clone()),
        Ekind::EAssocPath (_, _, _) => false,
        Ekind::ETuple (p0) => {
            let es = *p0;
            list_all(((Rc::new(move |a: Expr| -> bool {
                wf_mono_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> bool>), es.clone())
        },
        Ekind::EArray (_) => false,
        Ekind::ECtor (_, ts, p0) => {
            let es = *p0;
            null(ts.clone()) &&
            list_all(((Rc::new(move |a: Expr| -> bool {
                wf_mono_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> bool>), es.clone())
        },
        Ekind::EStruct (_, ts, p0) => {
            let fs = *p0;
            null(ts.clone()) &&
            list_all(
                ((Rc::new(move |a: (u64, Expr)| -> bool {
                    match a.clone() {
                        (_, aa) => wf_mono_expr(aa.clone()),
                        _ => panic!("non-exhaustive match")
                    }
                })) as Rc<dyn Fn((u64, Expr)) -> bool>),
                fs.clone()
            )
        },
        Ekind::EField (p0, _) => {
            let e = *p0;
            wf_mono_expr(e.clone())
        },
        Ekind::EIndex (_, _) => false,
        Ekind::EUnOp (_, p0) => {
            let e = *p0;
            wf_mono_expr(e.clone())
        },
        Ekind::EBinOp (_, p0, p1) => {
            let ea = *p0;
            let e = *p1;
            wf_mono_expr(ea.clone()) && wf_mono_expr(e.clone())
        },
        Ekind::ECast (p0, t) => {
            let e = *p0;
            wf_mono_expr(e.clone()) && wf_mono_ty(t.clone())
        },
        Ekind::EBorrow (_, p0) => {
            let e = *p0;
            wf_mono_expr(e.clone())
        },
        Ekind::ECall (p0, ts, p1) => {
            let e = *p0;
            let args = *p1;
            wf_mono_expr(e.clone()) &&
            (null(ts.clone()) &&
            list_all(((Rc::new(move |a: Expr| -> bool {
                wf_mono_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> bool>), args.clone()))
        },
        Ekind::EMethod (p0, s, ts, p1, _) => {
            let e = *p0;
            let args = *p1;
            wf_mono_expr(e.clone()) &&
              (null(ts.clone()) &&
                (s.clone() == sym_clone() && null(args.clone())))
        },
        Ekind::ETraitCall (_, _, _, _, _) => false,
        Ekind::EIdentity (_, ts, p0) => {
            let e = *p0;
            size_list(ts.clone()) <= <BigInt as One>::one() &&
            (list_all(((Rc::new(move |a: Ty| -> bool {
                wf_mono_ty(a.clone())
            })) as Rc<dyn Fn(Ty) -> bool>), ts.clone()) &&
            wf_mono_expr(e.clone()))
        },
        Ekind::EBoxNew (_, p0) => {
            let e = *p0;
            wf_mono_expr(e.clone())
        },
        Ekind::ERcNew (_, p0) => {
            let e = *p0;
            wf_mono_expr(e.clone())
        },
        Ekind::EPanic (_) => true,
        Ekind::EClosure (_, _, _, _) => false,
        Ekind::EBlock (p0) => {
            let b = *p0;
            wf_mono_blk(b.clone())
        },
        Ekind::EIf (p0, p1, p2) => {
            let c = *p0;
            let b = *p1;
            let alt = *p2;
            wf_mono_expr(c.clone()) &&
            (wf_mono_blk(b.clone()) &&
            all_opt(((Rc::new(move |a: Expr| -> bool {
                wf_mono_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> bool>), alt.clone()))
        },
        Ekind::EIfLet (p, p0, p1, p2) => {
            let c = *p0;
            let b = *p1;
            let alt = *p2;
            wf_mono_pat(p.clone()) &&
            (wf_mono_expr(c.clone()) &&
            (wf_mono_blk(b.clone()) &&
            all_opt(((Rc::new(move |a: Expr| -> bool {
                wf_mono_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> bool>), alt.clone())))
        },
        Ekind::EIfLetChain (_, _, _) => false,
        Ekind::EMatch (p0, p1) => {
            let e = *p0;
            let arms = *p1;
            wf_mono_expr(e.clone()) &&
            list_all(((Rc::new(move |a: Arm| -> bool {
                wf_mono_arm(a.clone())
            })) as Rc<dyn Fn(Arm) -> bool>), arms.clone())
        },
        Ekind::ELoop (_) => false,
        Ekind::EWhile (_, _) => false,
        Ekind::EAssign (p0, p1) => {
            let e = *p0;
            let rhs = *p1;
            wf_mono_expr(e.clone()) && wf_mono_expr(rhs.clone())
        },
        Ekind::EAssignOp (op, p0, p1) => {
            let e = *p0;
            let rhs = *p1;
            compound_operator(op.clone()) &&
              (wf_mono_expr(e.clone()) && wf_mono_expr(rhs.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_expr (x0: Expr) -> bool {
    match x0 {
        Expr::Expr (p0, ann) => {
            let k = *p0;
            wf_mono_ekind(k.clone()) &&
            all_opt((({
                let k_cap = k.clone();
                Rc::new(move |a: Ty| -> bool {
                    mono_annotation(k_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(Ty) -> bool>), ann.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_stmt (x0: Stmt) -> bool {
    match x0 {
        Stmt::SLet (p, ann, p0) => {
            let init = *p0;
            wf_mono_pat(p.clone()) &&
            (all_opt(((Rc::new(move |a: Ty| -> bool {
                wf_mono_ty(a.clone())
            })) as Rc<dyn Fn(Ty) -> bool>), ann.clone()) &&
            all_opt(((Rc::new(move |a: Expr| -> bool {
                wf_mono_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> bool>), init.clone()))
        },
        Stmt::SExpr (p0, _) => {
            let e = *p0;
            wf_mono_expr(e.clone())
        },
        Stmt::SReturn (p0) => {
            let e = *p0;
            all_opt(((Rc::new(move |a: Expr| -> bool {
                wf_mono_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> bool>), e.clone())
        },
        Stmt::SBreak => false,
        Stmt::SContinue => false,
        Stmt::SLocalFn (p0) => {
            let f = *p0;
            wf_mono_fn_decl(f.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_blk (x0: Blk) -> bool {
    match x0 {
        Blk::Body (p0, p1) => {
            let ss = *p0;
            let tail = *p1;
            list_all(((Rc::new(move |a: Stmt| -> bool {
                wf_mono_stmt(a.clone())
            })) as Rc<dyn Fn(Stmt) -> bool>), ss.clone()) &&
            all_opt(((Rc::new(move |a: Expr| -> bool {
                wf_mono_expr(a.clone())
            })) as Rc<dyn Fn(Expr) -> bool>), tail.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_fn_decl (x0: FnDecl) -> bool {
    match x0 {
        FnDecl::FnDecl (attrs, _, siga, p0) => {
            let b = *p0;
            list_all(((Rc::new(move |a: Attr| -> bool {
                wf_mono_attr(a.clone())
            })) as Rc<dyn Fn(Attr) -> bool>), attrs.clone()) &&
            (wf_mono_fn_sig(siga.clone()) && wf_mono_blk(b.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_fields (x0: Fields) -> bool {
    match x0 {
        Fields::FUnit => true,
        Fields::FTuple (fs) => list_all(
            ((Rc::new(move |a: (Vis, Ty)| -> bool {
                match a.clone() {
                    (_, aa) => wf_mono_ty(aa.clone()),
                    _ => panic!("non-exhaustive match")
                }
            })) as Rc<dyn Fn((Vis, Ty)) -> bool>),
            fs.clone()
        ),
        Fields::FNamed (fs) => list_all(
            ((Rc::new(move |a: (Vis, (u64, Ty))| -> bool {
                match a.clone() {
                    (_, (_, aa)) => wf_mono_ty(aa.clone()),
                    _ => panic!("non-exhaustive match")
                }
            })) as Rc<dyn Fn((Vis, (u64, Ty))) -> bool>),
            fs.clone()
        ),
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_item (x0: Item) -> bool {
    match x0 {
        Item::IFn (f) => wf_mono_fn_decl(f.clone()),
        Item::IStruct (_, _, _, gs, ws, fs) => null(gs.clone()) &&
         (null(ws.clone()) && wf_mono_fields(fs.clone())),
        Item::IEnum (_, _, _, gs, ws, variants) => null(gs.clone()) &&
        (null(ws.clone()) &&
        list_all(
            ((Rc::new(move |a: (u64, Fields)| -> bool {
                match a.clone() {
                    (_, aa) => wf_mono_fields(aa.clone()),
                    _ => panic!("non-exhaustive match")
                }
            })) as Rc<dyn Fn((u64, Fields)) -> bool>),
            variants.clone()
        )),
        Item::ITrait (_, _, _, _, _, _, _) => false,
        Item::IImpl (attrs, gs, tr, t, ws, fns) => list_all(((Rc::new(move |a: Attr| -> bool {
            wf_mono_attr(a.clone())
        })) as Rc<dyn Fn(Attr) -> bool>), attrs.clone()) &&
        (null(gs.clone()) &&
        (is_none(tr.clone()) &&
        (wf_mono_ty(t.clone()) &&
        (null(ws.clone()) &&
        list_all(((Rc::new(move |a: FnDecl| -> bool {
            wf_mono_fn_decl(a.clone())
        })) as Rc<dyn Fn(FnDecl) -> bool>), fns.clone()))))),
        Item::IAlias (_, _, gs, ws, t) => null(gs.clone()) &&
    (null(ws.clone()) && wf_mono_ty(t.clone())),
        Item::IConst (_, _, t, e) => wf_mono_ty(t.clone()) &&
                                       wf_mono_expr(e.clone()),
        Item::IUse (_, _) => true,
        Item::IMod (_, _, p0) => {
            let items = *p0;
            all_opt(((Rc::new(move |a: List<Item>| -> bool {
                list_all(((Rc::new(move |aa: Item| -> bool {
                    wf_mono_item(aa.clone())
                })) as Rc<dyn Fn(Item) -> bool>), a.clone())
            })) as Rc<dyn Fn(List<Item>) -> bool>), items.clone())
        },
        Item::IAttributed (attrs, p0) => {
            let i = *p0;
            list_all(((Rc::new(move |a: Attr| -> bool {
                wf_mono_attr(a.clone())
            })) as Rc<dyn Fn(Attr) -> bool>), attrs.clone()) &&
            wf_mono_item(i.clone())
        },
        Item::IModuleLints (lints, p0) => {
            let xs = *p0;
            list_all(((Rc::new(move |a: LintSettings| -> bool {
                wf_mono_lint(a.clone())
            })) as Rc<dyn Fn(LintSettings) -> bool>), lints.clone()) &&
            list_all(((Rc::new(move |a: Item| -> bool {
                wf_mono_item(a.clone())
            })) as Rc<dyn Fn(Item) -> bool>), xs.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn wf_mono_module (x0: Module) -> bool {
    let Module::Module (_, items) = x0;
    list_all(((Rc::new(move |a: Item| -> bool {
        wf_mono_item(a.clone())
    })) as Rc<dyn Fn(Item) -> bool>), items.clone())
}

pub fn wf_mono_crate (x0: Crate) -> bool {
    let Crate::Crate (_, modules) = x0;
    list_all(((Rc::new(move |a: Module| -> bool {
        wf_mono_module(a.clone())
    })) as Rc<dyn Fn(Module) -> bool>), modules.clone())
}

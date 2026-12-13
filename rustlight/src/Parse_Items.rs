use num_bigint::*;
use num_traits::sign::Signed as _;

use ::std::convert::identity;
use crate::Arith::One;
use crate::Arith::suc;
use crate::Bytes::List;
use crate::Fun::comp;
use crate::HOL::Equal;
use crate::Lexer::Delim;
use crate::Lexer::LexKind;
use crate::Lexer::Lexeme;
use crate::List::append;
use crate::List::drop_while;
use crate::List::list_all;
use crate::List::null;
use crate::List::rev;
use crate::List::take_while;
use crate::List::tl;
use crate::Map::map_of;
use crate::Option::bind;
use crate::Option::map_option;
use crate::Parse_Expr::expression_fuel;
use crate::Parse_Expr::read_expr;
use crate::Parse_Expr::read_rust_block;
use crate::Parse_Expr::take_block;
use crate::Parse_Types::after_token;
use crate::Parse_Types::header_end;
use crate::Parse_Types::read_bounds;
use crate::Parse_Types::read_fn_sig;
use crate::Parse_Types::read_generics;
use crate::Parse_Types::read_lit;
use crate::Parse_Types::read_path;
use crate::Parse_Types::read_type;
use crate::Parse_Types::read_where;
use crate::Parse_Types::split_plain;
use crate::Parse_Types::symbol;
use crate::Parse_Types::take_name;
use crate::Parse_Types::token_name;
use crate::Parse_Types::ty_csv;
use crate::Parse_Types::ty_ident;
use crate::Parse_Types::ty_map_options;
use crate::Parse_Types::ty_starts;
use crate::Parse_Types::ty_sym;
use crate::Parse_Types::whole;
use crate::Product_Type::apfst;
use crate::RL_Ident::Attr;
use crate::RL_Ident::Derive;
use crate::RL_Ident::LintPath;
use crate::RL_Ident::LintSettings;
use crate::RL_Ident::Lt;
use crate::RL_Ident::Mut;
use crate::RL_Ident::PathRef;
use crate::RL_Ident::Symtab;
use crate::RL_Ident::Vis;
use crate::RL_Ident::equal_vis;
use crate::RL_Ident::written_path;
use crate::RL_Ops::Lit;
use crate::RL_Syntax::Blk;
use crate::RL_Syntax::Bound;
use crate::RL_Syntax::Expr;
use crate::RL_Syntax::Fields;
use crate::RL_Syntax::FnDecl;
use crate::RL_Syntax::FnSig;
use crate::RL_Syntax::Gparam;
use crate::RL_Syntax::Item;
use crate::RL_Syntax::UseTree;
use crate::RL_Syntax::Wpred;
use crate::RL_Types::ContainerKind;
use crate::RL_Types::IntTy;
use crate::RL_Types::Ty;
use crate::RustLight::Option;

use std::rc::Rc;

pub fn is_allow (x0: Attr) -> bool {
    match x0 {
        Attr::Allow (_) => true,
        Attr::Derive (_) => false,
        Attr::Inline => false,
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_vis (ts: List<Lexeme>) -> Option<(Vis, List<Lexeme>)> {
    if ty_starts(token_name(identity::<List<u8>>(List::literal(b"pub"))), ts.clone()) {
        match crate::Bytes::uncons(tl(ts.clone())) {
            Option::<(Lexeme, List<Lexeme>)>::None => Option::Some ((Vis::Pub, identity::<List<Lexeme>>(List::nil()))),
            Option::Some ((y, ys)) => if <Lexeme as Equal>::equal(y.clone(), Lexeme::Group (Delim::Round, Box::new(identity::<List<Lexeme>>(List::cons(token_name(identity::<List<u8>>(List::literal(b"crate"))),
                      identity::<List<Lexeme>>(List::nil())))))) {
                Option::Some ((Vis::PubCrate, ys.clone()))
            } else {
                Option::Some ((Vis::Pub, identity::<List<Lexeme>>(List::cons(y.clone(),
                            ys.clone()))))
            },
            _ => panic!("non-exhaustive match")
        }
    } else {
        Option::Some ((Vis::Priv, ts.clone()))
    }
}

pub fn read_lint_path (xa: List<Lexeme>) -> Option<List<List<u8>>> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::<List<List<u8>>>::None,
        Option::Some ((Lexeme::Atom (LexKind::NameTok, xda), ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => if ty_ident(xda.clone()) {
                Option::Some (identity::<List<List<u8>>>(List::cons(xda.clone(),
                   identity::<List<List<u8>>>(List::nil()))))
            } else {
                Option::<List<List<u8>>>::None
            },
            Option::Some ((Lexeme::Atom (LexKind::NameTok, _), _)) => Option::<List<List<u8>>>::None,
            Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<List<List<u8>>>::None,
            Option::Some ((Lexeme::Atom (LexKind::PunctTok, x2a), ysa)) => if ty_ident(xda.clone()) &&
crate::Bytes::text_equal(x2a.clone(), identity::<List<u8>>(List::literal(b"::"))) {
                map_option((({
                    let xda_cap = xda.clone();
                    Rc::new(move |a: List<List<u8>>| -> List<List<u8>> {
                        identity::<List<List<u8>>>(List::cons(xda_cap.clone(),
             a.clone()))
                    })
                }) as Rc<dyn Fn(List<List<u8>>) -> List<List<u8>>>), read_lint_path(ysa.clone()))
            } else {
                Option::<List<List<u8>>>::None
            },
            Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<List<List<u8>>>::None,
            Option::Some ((Lexeme::Group (_, _), _)) => Option::<List<List<u8>>>::None,
            _ => panic!("non-exhaustive match")
        },
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<List<List<u8>>>::None,
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => Option::<List<List<u8>>>::None,
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<List<List<u8>>>::None,
        Option::Some ((Lexeme::Group (_, _), _)) => Option::<List<List<u8>>>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_lint_settings (tokens: List<Lexeme>) -> Option<LintSettings> {
    let paths = ((Rc::new(move |a: List<List<Lexeme>>| -> Option<List<LintPath>> {
        ty_map_options(((Rc::new(move |aa: List<Lexeme>| -> Option<LintPath> {
            (*comp(((Rc::new(move |ab: Option<List<List<u8>>>| -> Option<LintPath> {
                map_option(((Rc::new(move |ac: List<List<u8>>| -> LintPath {
                    LintPath::LintPath (ac.clone())
                })) as Rc<dyn Fn(List<List<u8>>) -> LintPath>), ab.clone())
            })) as Rc<dyn Fn(Option<List<List<u8>>>) -> Option<LintPath>>), ((Rc::new(move |ab: List<Lexeme>| -> Option<List<List<u8>>> {
                read_lint_path(ab.clone())
            })) as Rc<dyn Fn(List<Lexeme>) -> Option<List<List<u8>>>>)))(aa.clone())
        })) as Rc<dyn Fn(List<Lexeme>) -> Option<LintPath>>), a.clone())
    })) as Rc<dyn Fn(List<List<Lexeme>>) -> Option<List<LintPath>>>);
    let args = ty_csv(tokens.clone());
    match crate::Bytes::uncons(rev(args.clone())) {
        Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => map_option(
            ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
            })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
            (*paths)(args.clone())
        ),
        Option::Some ((y, ys)) => match crate::Bytes::uncons(y.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => map_option(
                ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                    LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                (*paths)(args.clone())
            ),
            Option::Some ((Lexeme::Atom (LexKind::NameTok, n), ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => map_option(
                    ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                        LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                    })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                    (*paths)(args.clone())
                ),
                Option::Some ((Lexeme::Atom (LexKind::NameTok, _), _)) => map_option(
                    ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                        LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                    })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                    (*paths)(args.clone())
                ),
                Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => map_option(
                    ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                        LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                    })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                    (*paths)(args.clone())
                ),
                Option::Some ((Lexeme::Atom (LexKind::PunctTok, sep), ysaa)) => match crate::Bytes::uncons(ysaa.clone()) {
                    Option::<(Lexeme, List<Lexeme>)>::None => map_option(
                        ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                            LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                        })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                        (*paths)(args.clone())
                    ),
                    Option::Some ((ya, ysab)) => match crate::Bytes::uncons(ysab.clone()) {
                        Option::<(Lexeme, List<Lexeme>)>::None => if crate::Bytes::text_equal(n.clone(), identity::<List<u8>>(List::literal(b"reason"))) &&
                               crate::Bytes::text_equal(sep.clone(), identity::<List<u8>>(List::literal(b"="))) {
                            match read_lit(ya.clone()) {
                                Option::<Lit>::None => Option::<LintSettings>::None,
                                Option::Some (Lit::LUnit) => Option::<LintSettings>::None,
                                Option::Some (Lit::LBool (_)) => Option::<LintSettings>::None,
                                Option::Some (Lit::LInt (_, _)) => Option::<LintSettings>::None,
                                Option::Some (Lit::LChar (_)) => Option::<LintSettings>::None,
                                Option::Some (Lit::LByte (_)) => Option::<LintSettings>::None,
                                Option::Some (Lit::LStr (msg)) => map_option(
                                    (({
                                        let msg_cap = msg.clone();
Rc::new(move |ps: List<LintPath>| -> LintSettings {
    LintSettings::LintSettings (ps.clone(), Option::Some (msg_cap.clone()))
})
                                    }) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                                    (*paths)(rev(ys.clone()))
                                ),
                                Option::Some (Lit::LByteStr (_)) => Option::<LintSettings>::None,
                                _ => panic!("non-exhaustive match")
                            }
                        } else {
                            map_option(
                                ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                                    LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                                })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                                (*paths)(args.clone())
                            )
                        },
                        Option::Some ((_, _)) => map_option(
                            ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                                LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                            })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                            (*paths)(args.clone())
                        ),
                        _ => panic!("non-exhaustive match")
                    },
                    _ => panic!("non-exhaustive match")
                },
                Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => map_option(
                    ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                        LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                    })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                    (*paths)(args.clone())
                ),
                Option::Some ((Lexeme::Group (_, _), _)) => map_option(
                    ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                        LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                    })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                    (*paths)(args.clone())
                ),
                _ => panic!("non-exhaustive match")
            },
            Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => map_option(
                ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                    LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                (*paths)(args.clone())
            ),
            Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => map_option(
                ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                    LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                (*paths)(args.clone())
            ),
            Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => map_option(
                ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                    LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                (*paths)(args.clone())
            ),
            Option::Some ((Lexeme::Group (_, _), _)) => map_option(
                ((Rc::new(move |ps: List<LintPath>| -> LintSettings {
                    LintSettings::LintSettings (ps.clone(), Option::<List<u8>>::None)
                })) as Rc<dyn Fn(List<LintPath>) -> LintSettings>),
                (*paths)(args.clone())
            ),
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_derive (ts: List<Lexeme>) -> Option<Derive> {
    match crate::Bytes::uncons(ts.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::<Derive>::None,
        Option::Some ((Lexeme::Atom (LexKind::NameTok, s), ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => map_of(identity::<List<(List<u8>, Derive)>>(List::cons((identity::<List<u8>>(List::literal(b"Clone")), Derive::DClone),
                    identity::<List<(List<u8>, Derive)>>(List::cons((identity::<List<u8>>(List::literal(b"Copy")), Derive::DCopy),
                   identity::<List<(List<u8>, Derive)>>(List::cons((identity::<List<u8>>(List::literal(b"PartialEq")), Derive::DPartialEq),
                  identity::<List<(List<u8>, Derive)>>(List::cons((identity::<List<u8>>(List::literal(b"Eq")), Derive::DEq),
                 identity::<List<(List<u8>, Derive)>>(List::cons((identity::<List<u8>>(List::literal(b"Debug")), Derive::DDebug),
                identity::<List<(List<u8>, Derive)>>(List::nil()))))))))))), s.clone()),
            Option::Some ((_, _)) => Option::<Derive>::None,
            _ => panic!("non-exhaustive match")
        },
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<Derive>::None,
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => Option::<Derive>::None,
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<Derive>::None,
        Option::Some ((Lexeme::Group (_, _), _)) => Option::<Derive>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_attr (ts: List<Lexeme>) -> Option<Attr> {
    match crate::Bytes::uncons(ts.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::<Attr>::None,
        Option::Some ((Lexeme::Atom (LexKind::NameTok, s), ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"inline"))) {
                Option::Some (Attr::Inline)
            } else {
                Option::<Attr>::None
            },
            Option::Some ((Lexeme::Atom (_, _), _)) => Option::<Attr>::None,
            Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
                let args = *p0;
                match crate::Bytes::uncons(ysa.clone()) {
                    Option::<(Lexeme, List<Lexeme>)>::None => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"derive"))) {
                        map_option(((Rc::new(move |a: List<Derive>| -> Attr {
                            Attr::Derive (a.clone())
                        })) as Rc<dyn Fn(List<Derive>) -> Attr>), ty_map_options(((Rc::new(move |a: List<Lexeme>| -> Option<Derive> {
                            read_derive(a.clone())
                        })) as Rc<dyn Fn(List<Lexeme>) -> Option<Derive>>), ty_csv(args.clone())))
                    } else {
                        if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"allow"))) {
                            map_option(((Rc::new(move |a: LintSettings| -> Attr {
                                Attr::Allow (a.clone())
                            })) as Rc<dyn Fn(LintSettings) -> Attr>), read_lint_settings(args.clone()))
                        } else {
                            Option::<Attr>::None
                        }
                    },
                    Option::Some ((_, _)) => Option::<Attr>::None,
                    _ => panic!("non-exhaustive match")
                }
            },
            Option::Some ((Lexeme::Group (Delim::Square, _), _)) => Option::<Attr>::None,
            Option::Some ((Lexeme::Group (Delim::Curly, _), _)) => Option::<Attr>::None,
            _ => panic!("non-exhaustive match")
        },
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<Attr>::None,
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => Option::<Attr>::None,
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<Attr>::None,
        Option::Some ((Lexeme::Group (_, _), _)) => Option::<Attr>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_trait_method
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<(FnSig, List<Lexeme>)> {
    bind(
        after_token(token_name(identity::<List<u8>>(List::literal(b"fn"))), ts.clone()),
        (({
            let tab_cap = tab.clone();
            let fuel_cap = fuel.clone();
            Rc::new(move |rhs: List<Lexeme>| -> Option<(FnSig, List<Lexeme>)> {
                bind(
                    read_fn_sig(fuel_cap.clone(), tab_cap.clone(), rhs.clone()),
                    ((Rc::new(move |a: (FnSig, List<Lexeme>)| -> Option<(FnSig, List<Lexeme>)> {
                        match a.clone() {
                            (siga, tail) => map_option((({
                                let sig_cap = siga.clone();
                                Rc::new(move |aa: List<Lexeme>| -> (FnSig, List<Lexeme>) {
                                    (sig_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> (FnSig, List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), tail.clone())),
                            _ => panic!("non-exhaustive match")
                        }
                    })) as Rc<dyn Fn((FnSig, List<Lexeme>)) -> Option<(FnSig, List<Lexeme>)>>)
                )
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(FnSig, List<Lexeme>)>>)
    )
}

pub fn read_module_lints
    (xa: List<Lexeme>) -> Option<(List<LintSettings>, List<Lexeme>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::nil()))),
        Option::Some ((Lexeme::Atom (LexKind::NameTok, x4a), ys)) => Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::NameTok, x4a.clone()),
                                    ys.clone())))),
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, x4a), ys)) => Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::LiteralTok, x4a.clone()),
                                       ys.clone())))),
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, x4a), ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                     identity::<List<Lexeme>>(List::nil()))))),
            Option::Some ((Lexeme::Atom (LexKind::NameTok, x3a), ysa)) => Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
 identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::NameTok, x3a.clone()),
                            ysa.clone())))))),
            Option::Some ((Lexeme::Atom (LexKind::LiteralTok, x3a), ysa)) => Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
    identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::LiteralTok, x3a.clone()),
                               ysa.clone())))))),
            Option::Some ((Lexeme::Atom (LexKind::PunctTok, x3a), ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                         identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x3a.clone()),
            identity::<List<Lexeme>>(List::nil()))))))),
                Option::Some ((Lexeme::Atom (x3ga, x2ka), ysb)) => Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                                  identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x3a.clone()),
                     identity::<List<Lexeme>>(List::cons(Lexeme::Atom (x3ga.clone(), x2ka.clone()),
        ysb.clone())))))))),
                Option::Some ((Lexeme::Group (Delim::Round, p0), ysb)) => {
                    let x2a = *p0;
                    Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                           identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x3a.clone()),
              identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(x2a.clone())),
 ysb.clone()))))))))
                },
                Option::Some ((Lexeme::Group (Delim::Square, p0), ysb)) => {
                    let x2a = *p0;
                    if crate::Bytes::text_equal(x4a.clone(), identity::<List<u8>>(List::literal(b"#"))) &&
                         crate::Bytes::text_equal(x3a.clone(), identity::<List<u8>>(List::literal(b"!"))) {
                        match read_attr(x2a.clone()) {
                            Option::<Attr>::None => Option::<(List<LintSettings>, List<Lexeme>)>::None,
                            Option::Some (Attr::Derive (_)) => Option::<(List<LintSettings>, List<Lexeme>)>::None,
                            Option::Some (Attr::Inline) => Option::<(List<LintSettings>, List<Lexeme>)>::None,
                            Option::Some (Attr::Allow (args)) => map_option((({
                                let args_cap = args.clone();
                                Rc::new(move |a: (List<LintSettings>, List<Lexeme>)| -> (List<LintSettings>, List<Lexeme>) {
                                    apfst((({
                                        let args_capa = args_cap.clone();
Rc::new(move |aa: List<LintSettings>| -> List<LintSettings> {
    identity::<List<LintSettings>>(List::cons(args_capa.clone(), aa.clone()))
})
                                    }) as Rc<dyn Fn(List<LintSettings>) -> List<LintSettings>>), a.clone())
                                })
                            }) as Rc<dyn Fn((List<LintSettings>, List<Lexeme>)) -> (List<LintSettings>, List<Lexeme>)>), read_module_lints(ysb.clone())),
                            _ => panic!("non-exhaustive match")
                        }
                    } else {
                        Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                               identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x3a.clone()),
                  identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(x2a.clone())),
     ysb.clone()))))))))
                    }
                },
                Option::Some ((Lexeme::Group (Delim::Curly, p0), ysb)) => {
                    let x2a = *p0;
                    Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                           identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x3a.clone()),
              identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(x2a.clone())),
 ysb.clone()))))))))
                },
                _ => panic!("non-exhaustive match")
            },
            Option::Some ((Lexeme::Atom (LexKind::CommentTok, x3a), ysa)) => Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
    identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::CommentTok, x3a.clone()),
                               ysa.clone())))))),
            Option::Some ((Lexeme::Group (x3fa, p0), ysa)) => {
                let x2ia = *p0;
                Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                       identity::<List<Lexeme>>(List::cons(Lexeme::Group (x3fa.clone(), Box::new(x2ia.clone())),
          ysa.clone()))))))
            },
            _ => panic!("non-exhaustive match")
        },
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, x4a), ys)) => Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::CommentTok, x4a.clone()),
                                       ys.clone())))),
        Option::Some ((Lexeme::Group (x3ba, p0), ys)) => {
            let x2ea = *p0;
            Option::Some ((identity::<List<LintSettings>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Group (x3ba.clone(), Box::new(x2ea.clone())),
                   ys.clone()))))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_many <A>
    (fuel: BigInt, f: Rc<dyn Fn(List<Lexeme>) -> Option<(A, List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<List<A>>
where
    A : Clone + 'static
{
    if fuel.clone() == BigInt::ZERO {
        if null(ts.clone()) {
            Option::Some (identity::<List<A>>(List::nil()))
        } else {
            Option::<List<A>>::None
        }
    } else {
        if null(ts.clone()) {
            Option::Some (identity::<List<A>>(List::nil()))
        } else {
            bind(
                (*f)(ts.clone()),
                (({
                    let f_cap = f.clone();
                    let fuel_cap = fuel.clone();
                    Rc::new(move |a: (A, List<Lexeme>)| -> Option<List<A>> {
                        match a.clone() {
                            (value, rest) => map_option((({
                                let value_cap = value.clone();
                                Rc::new(move |aa: List<A>| -> List<A> {
                                    identity::<List<A>>(List::cons(value_cap.clone(),
                  aa.clone()))
                                })
                            }) as Rc<dyn Fn(List<A>) -> List<A>>), read_many((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), f_cap.clone(), rest.clone())),
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((A, List<Lexeme>)) -> Option<List<A>>>)
            )
        }
    }
}

pub fn read_module_items
    (fuel: BigInt,
      read: Rc<dyn Fn(List<Lexeme>) -> Option<(Item, List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<List<Item>> {
    bind(
        read_module_lints(ts.clone()),
        (({
            let read_cap = read.clone();
            let fuel_cap = fuel.clone();
            Rc::new(move |a: (List<LintSettings>, List<Lexeme>)| -> Option<List<Item>> {
                match a.clone() {
                    (attrs, rest) => bind(
                        read_many(fuel_cap.clone(), read_cap.clone(), rest.clone()),
                        (({
                            let attrs_cap = attrs.clone();
                            Rc::new(move |items: List<Item>| -> Option<List<Item>> {
                                Option::Some (
                                    if null(attrs_cap.clone()) {
                                        items.clone()
                                    } else {
                                        identity::<List<Item>>(List::cons(Item::IModuleLints (attrs_cap.clone(), Box::new(items.clone())),
                         identity::<List<Item>>(List::nil())))
                                    }
                                )
                            })
                        }) as Rc<dyn Fn(List<Item>) -> Option<List<Item>>>)
                    ),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<LintSettings>, List<Lexeme>)) -> Option<List<Item>>>)
    )
}

pub fn attributed_item (attrs: List<Attr>, i: Item) -> Item {
    if null(attrs.clone()) {
        i.clone()
    } else {
        Item::IAttributed (attrs.clone(), Box::new(i.clone()))
    }
}

pub fn read_impl_head
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<((Option<List<u64>>, Ty), List<Lexeme>)> {
    bind(
        read_type(fuel.clone(), tab.clone(), ts.clone()),
        (({
            let tab_cap = tab.clone();
            let fuel_cap = fuel.clone();
            Rc::new(move |a: (Ty, List<Lexeme>)| -> Option<((Option<List<u64>>, Ty), List<Lexeme>)> {
                match a.clone() {
                    (t, after) => if ty_starts(token_name(identity::<List<u8>>(List::literal(b"for"))), after.clone()) {
                        match t.clone() {
                            Ty::TyUnit => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyBool => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyInt (_) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyBigInt => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyStr => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyNever => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyTuple (_) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyRef (_, _, _) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyBox (_) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyRc (_) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyDynFn (_, _) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyPhantom (_) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyAdt (p, p0) => {
                                let xs = *p0;
                                match crate::Bytes::uncons(xs.clone()) {
                                    Option::<(Ty, List<Ty>)>::None => map_option((({
                                        let p_cap = p.clone();
Rc::new(move |aa: (Ty, List<Lexeme>)| -> ((Option<List<u64>>, Ty), List<Lexeme>) {
    apfst((({
        let p_capa = p_cap.clone();
        Rc::new(move |ab: Ty| -> (Option<List<u64>>, Ty) {
            (Option::Some (written_path(p_capa.clone())), ab.clone())
        })
    }) as Rc<dyn Fn(Ty) -> (Option<List<u64>>, Ty)>), aa.clone())
})
                                    }) as Rc<dyn Fn((Ty, List<Lexeme>)) -> ((Option<List<u64>>, Ty), List<Lexeme>)>), read_type(fuel_cap.clone(), tab_cap.clone(), tl(after.clone()))),
                                    Option::Some ((_, _)) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                                    _ => panic!("non-exhaustive match")
                                }
                            },
                            Ty::TySlice (_) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyArray (_, _) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyVar (_) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TySelf => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyInfer => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            Ty::TyContainer (_, _, _) => Option::<((Option<List<u64>>, Ty), List<Lexeme>)>::None,
                            _ => panic!("non-exhaustive match")
                        }
                    } else {
                        Option::Some (((Option::<List<u64>>::None, t.clone()), after.clone()))
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((Ty, List<Lexeme>)) -> Option<((Option<List<u64>>, Ty), List<Lexeme>)>>)
    )
}

pub fn read_use_tree
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<(UseTree, List<Lexeme>)> {
    if fuel.clone() == BigInt::ZERO {
        Option::<(UseTree, List<Lexeme>)>::None
    } else {
        match crate::Bytes::uncons(ts.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => Option::<(UseTree, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Atom (LexKind::NameTok, s), ys)) => if ty_ident(s.clone()) {
                bind(
                    symbol(tab.clone(), s.clone()),
                    (({
                        let tab_cap = tab.clone();
                        let fuel_cap = fuel.clone();
                        let ys_cap = ys.clone();
                        Rc::new(move |n: u64| -> Option<(UseTree, List<Lexeme>)> {
                            if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), ys_cap.clone()) {
                                map_option((({
                                    let n_cap = n.clone();
                                    Rc::new(move |a: (UseTree, List<Lexeme>)| -> (UseTree, List<Lexeme>) {
                                        apfst((({
    let n_capa = n_cap.clone();
    Rc::new(move |aa: UseTree| -> UseTree {
        UseTree::UPath (n_capa.clone(), Box::new(aa.clone()))
    })
}) as Rc<dyn Fn(UseTree) -> UseTree>), a.clone())
                                    })
                                }) as Rc<dyn Fn((UseTree, List<Lexeme>)) -> (UseTree, List<Lexeme>)>), read_use_tree((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), tl(ys_cap.clone())))
                            } else {
                                if ty_starts(token_name(identity::<List<u8>>(List::literal(b"as"))), ys_cap.clone()) {
                                    map_option((({
                                        let n_cap = n.clone();
Rc::new(move |a: (u64, List<Lexeme>)| -> (UseTree, List<Lexeme>) {
    apfst((({
        let n_capa = n_cap.clone();
        Rc::new(move |aa: u64| -> UseTree {
            UseTree::URename (n_capa.clone(), aa.clone())
        })
    }) as Rc<dyn Fn(u64) -> UseTree>), a.clone())
})
                                    }) as Rc<dyn Fn((u64, List<Lexeme>)) -> (UseTree, List<Lexeme>)>), take_name(tab_cap.clone(), tl(ys_cap.clone())))
                                } else {
                                    Option::Some ((UseTree::UName (n.clone()), ys_cap.clone()))
                                }
                            }
                        })
                    }) as Rc<dyn Fn(u64) -> Option<(UseTree, List<Lexeme>)>>)
                )
            } else {
                Option::<(UseTree, List<Lexeme>)>::None
            },
            Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<(UseTree, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Atom (LexKind::PunctTok, s), ys)) => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"*"))) {
                Option::Some ((UseTree::UGlob, ys.clone()))
            } else {
                if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"::"))) {
                    bind(
                        symbol(tab.clone(), identity::<List<u8>>(List::nil())),
                        (({
                            let ys_cap = ys.clone();
                            let tab_cap = tab.clone();
                            let fuel_cap = fuel.clone();
                            Rc::new(move |root: u64| -> Option<(UseTree, List<Lexeme>)> {
                                map_option((({
                                    let root_cap = root.clone();
                                    Rc::new(move |a: (UseTree, List<Lexeme>)| -> (UseTree, List<Lexeme>) {
                                        apfst((({
    let root_capa = root_cap.clone();
    Rc::new(move |aa: UseTree| -> UseTree {
        UseTree::UPath (root_capa.clone(), Box::new(aa.clone()))
    })
}) as Rc<dyn Fn(UseTree) -> UseTree>), a.clone())
                                    })
                                }) as Rc<dyn Fn((UseTree, List<Lexeme>)) -> (UseTree, List<Lexeme>)>), read_use_tree((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), ys_cap.clone()))
                            })
                        }) as Rc<dyn Fn(u64) -> Option<(UseTree, List<Lexeme>)>>)
                    )
                } else {
                    Option::<(UseTree, List<Lexeme>)>::None
                }
            },
            Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<(UseTree, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Group (Delim::Round, _), _)) => Option::<(UseTree, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Group (Delim::Square, _), _)) => Option::<(UseTree, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
                let body = *p0;
                map_option(
                    (({
                        let ys_cap = ys.clone();
                        Rc::new(move |trees: List<UseTree>| -> (UseTree, List<Lexeme>) {
                            (UseTree::UGroup (Box::new(trees.clone())), ys_cap.clone())
                        })
                    }) as Rc<dyn Fn(List<UseTree>) -> (UseTree, List<Lexeme>)>),
                    ty_map_options((({
                        let tab_cap = tab.clone();
                        let fuel_cap = fuel.clone();
                        Rc::new(move |a: List<Lexeme>| -> Option<UseTree> {
                            whole((({
                                let tab_capa = tab_cap.clone();
                                let fuel_capa = fuel_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(UseTree, List<Lexeme>)> {
                                    read_use_tree((match (fuel_capa.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(UseTree, List<Lexeme>)>>), a.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<UseTree>>), ty_csv(body.clone()))
                )
            },
            _ => panic!("non-exhaustive match")
        }
    }
}

pub fn tuple_field
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<(Vis, Ty)> {
    bind(
        read_vis(ts.clone()),
        (({
            let tab_cap = tab.clone();
            let fuel_cap = fuel.clone();
            Rc::new(move |a: (Vis, List<Lexeme>)| -> Option<(Vis, Ty)> {
                match a.clone() {
                    (visibility, rest) => map_option((({
                        let visibility_cap = visibility.clone();
                        Rc::new(move |aa: Ty| -> (Vis, Ty) {
                            (visibility_cap.clone(), aa.clone())
                        })
                    }) as Rc<dyn Fn(Ty) -> (Vis, Ty)>), whole((({
                        let tab_capa = tab_cap.clone();
                        let fuel_capa = fuel_cap.clone();
                        Rc::new(move |aa: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                            read_type(fuel_capa.clone(), tab_capa.clone(), aa.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), rest.clone())),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((Vis, List<Lexeme>)) -> Option<(Vis, Ty)>>)
    )
}

pub fn named_field
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<(Vis, (u64, Ty))> {
    bind(
        read_vis(ts.clone()),
        (({
            let fuel_cap = fuel.clone();
            let tab_cap = tab.clone();
            Rc::new(move |a: (Vis, List<Lexeme>)| -> Option<(Vis, (u64, Ty))> {
                match a.clone() {
                    (visibility, rest) => bind(
                        take_name(tab_cap.clone(), rest.clone()),
                        (({
                            let tab_capa = tab_cap.clone();
                            let fuel_capa = fuel_cap.clone();
                            let visibility_cap = visibility.clone();
                            Rc::new(move |aa: (u64, List<Lexeme>)| -> Option<(Vis, (u64, Ty))> {
                                match aa.clone() {
                                    (n, after) => bind(
                                        after_token(ty_sym(identity::<List<u8>>(List::literal(b":"))), after.clone()),
(({
    let tab_capb = tab_capa.clone();
    let fuel_capb = fuel_capa.clone();
    let n_cap = n.clone();
    let visibility_capa = visibility_cap.clone();
    Rc::new(move |body: List<Lexeme>| -> Option<(Vis, (u64, Ty))> {
        map_option(
            (({
                let n_capa = n_cap.clone();
                let visibility_capb = visibility_capa.clone();
                Rc::new(move |t: Ty| -> (Vis, (u64, Ty)) {
                    (visibility_capb.clone(), (n_capa.clone(), t.clone()))
                })
            }) as Rc<dyn Fn(Ty) -> (Vis, (u64, Ty))>),
            whole((({
                let tab_capc = tab_capb.clone();
                let fuel_capc = fuel_capb.clone();
                Rc::new(move |ab: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                    read_type(fuel_capc.clone(), tab_capc.clone(), ab.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), body.clone())
        )
    })
}) as Rc<dyn Fn(List<Lexeme>) -> Option<(Vis, (u64, Ty))>>)
                                    ),
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(Vis, (u64, Ty))>>)
                    ),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((Vis, List<Lexeme>)) -> Option<(Vis, (u64, Ty))>>)
    )
}

pub fn read_fields
    (x1fa: BigInt, x2fa: Symtab,
      xa: List<Lexeme>) -> Option<(Fields, List<Lexeme>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::Some ((Fields::FUnit, identity::<List<Lexeme>>(List::nil()))),
        Option::Some ((Lexeme::Atom (x5a, x4ca), ys)) => Option::Some ((Fields::FUnit, identity::<List<Lexeme>>(List::cons(Lexeme::Atom (x5a.clone(), x4ca.clone()),
                                  ys.clone())))),
        Option::Some ((Lexeme::Group (Delim::Round, p0), ys)) => {
            let x4a = *p0;
            map_option(
                (({
                    let ys_cap = ys.clone();
                    Rc::new(move |fs: List<(Vis, Ty)>| -> (Fields, List<Lexeme>) {
                        (Fields::FTuple (fs.clone()), ys_cap.clone())
                    })
                }) as Rc<dyn Fn(List<(Vis, Ty)>) -> (Fields, List<Lexeme>)>),
                ty_map_options((({
                    let x2fa_cap = x2fa.clone();
                    let x1fa_cap = x1fa.clone();
                    Rc::new(move |a: List<Lexeme>| -> Option<(Vis, Ty)> {
                        tuple_field(x1fa_cap.clone(), x2fa_cap.clone(), a.clone())
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Vis, Ty)>>), ty_csv(x4a.clone()))
            )
        },
        Option::Some ((Lexeme::Group (Delim::Square, p0), ys)) => {
            let x4a = *p0;
            Option::Some ((Fields::FUnit, identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(x4a.clone())),
                             ys.clone()))))
        },
        Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
            let x4a = *p0;
            map_option(
                (({
                    let ys_cap = ys.clone();
                    Rc::new(move |fs: List<(Vis, (u64, Ty))>| -> (Fields, List<Lexeme>) {
                        (Fields::FNamed (fs.clone()), ys_cap.clone())
                    })
                }) as Rc<dyn Fn(List<(Vis, (u64, Ty))>) -> (Fields, List<Lexeme>)>),
                ty_map_options((({
                    let x2fa_cap = x2fa.clone();
                    let x1fa_cap = x1fa.clone();
                    Rc::new(move |a: List<Lexeme>| -> Option<(Vis, (u64, Ty))> {
                        named_field(x1fa_cap.clone(), x2fa_cap.clone(), a.clone())
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Vis, (u64, Ty))>>), ty_csv(x4a.clone()))
            )
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_variant
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<(u64, Fields)> {
    bind(
        take_name(tab.clone(), ts.clone()),
        (({
            let tab_cap = tab.clone();
            let fuel_cap = fuel.clone();
            Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Fields)> {
                match a.clone() {
                    (n, rest) => map_option((({
                        let n_cap = n.clone();
                        Rc::new(move |aa: Fields| -> (u64, Fields) {
                            (n_cap.clone(), aa.clone())
                        })
                    }) as Rc<dyn Fn(Fields) -> (u64, Fields)>), whole((({
                        let tab_capa = tab_cap.clone();
                        let fuel_capa = fuel_cap.clone();
                        Rc::new(move |aa: List<Lexeme>| -> Option<(Fields, List<Lexeme>)> {
                            read_fields(fuel_capa.clone(), tab_capa.clone(), aa.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Fields, List<Lexeme>)>>), rest.clone())),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Fields)>>)
    )
}

pub fn read_fn_decl
    (fuel: BigInt, tab: Symtab, attrs: List<Attr>, v: Vis,
      ts: List<Lexeme>) -> Option<(FnDecl, List<Lexeme>)> {
    bind(
        read_fn_sig(fuel.clone(), tab.clone(), ts.clone()),
        (({
            let tab_cap = tab.clone();
            let v_cap = v.clone();
            let attrs_cap = attrs.clone();
            Rc::new(move |a: (FnSig, List<Lexeme>)| -> Option<(FnDecl, List<Lexeme>)> {
                match a.clone() {
                    (siga, tail) => bind(
                        take_block(tail.clone()),
                        (({
                            let tab_capa = tab_cap.clone();
                            let sig_cap = siga.clone();
                            let v_capa = v_cap.clone();
                            let attrs_capa = attrs_cap.clone();
                            Rc::new(move |aa: (List<Lexeme>, List<Lexeme>)| -> Option<(FnDecl, List<Lexeme>)> {
                                match aa.clone() {
                                    (body, rest) => map_option(
                                        (({
    let rest_cap = rest.clone();
    let sig_capa = sig_cap.clone();
    let v_capb = v_capa.clone();
    let attrs_capb = attrs_capa.clone();
    Rc::new(move |b: Blk| -> (FnDecl, List<Lexeme>) {
        (FnDecl::FnDecl (attrs_capb.clone(), v_capb.clone(), sig_capa.clone(), Box::new(b.clone())), rest_cap.clone())
    })
}) as Rc<dyn Fn(Blk) -> (FnDecl, List<Lexeme>)>),
read_rust_block(expression_fuel(body.clone()), tab_capa.clone(), body.clone())
                                    ),
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(FnDecl, List<Lexeme>)>>)
                    ),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((FnSig, List<Lexeme>)) -> Option<(FnDecl, List<Lexeme>)>>)
    )
}

pub fn struct_tail
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<((List<Wpred>, Fields), List<Lexeme>)> {
    match crate::Bytes::uncons(ts.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => bind(
            read_where(fuel.clone(), tab.clone(), ts.clone()),
            (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: (List<Wpred>, List<Lexeme>)| -> Option<((List<Wpred>, Fields), List<Lexeme>)> {
                    match a.clone() {
                        (ws, after) => match crate::Bytes::uncons(after.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Atom (_, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Round, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Square, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
                                let body = *p0;
                                map_option(
                                    (({
                                        let ys_cap = ys.clone();
let ws_cap = ws.clone();
Rc::new(move |fs: List<(Vis, (u64, Ty))>| -> ((List<Wpred>, Fields), List<Lexeme>) {
    ((ws_cap.clone(), Fields::FNamed (fs.clone())), ys_cap.clone())
})
                                    }) as Rc<dyn Fn(List<(Vis, (u64, Ty))>) -> ((List<Wpred>, Fields), List<Lexeme>)>),
                                    ty_map_options((({
                                        let tab_capa = tab_cap.clone();
let fuel_capa = fuel_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(Vis, (u64, Ty))> {
    named_field(fuel_capa.clone(), tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Vis, (u64, Ty))>>), ty_csv(body.clone()))
                                )
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Wpred>, List<Lexeme>)) -> Option<((List<Wpred>, Fields), List<Lexeme>)>>)
        ),
        Option::Some ((Lexeme::Atom (_, _), _)) => bind(
            read_where(fuel.clone(), tab.clone(), ts.clone()),
            (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: (List<Wpred>, List<Lexeme>)| -> Option<((List<Wpred>, Fields), List<Lexeme>)> {
                    match a.clone() {
                        (ws, after) => match crate::Bytes::uncons(after.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Atom (_, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Round, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Square, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
                                let body = *p0;
                                map_option(
                                    (({
                                        let ys_cap = ys.clone();
let ws_cap = ws.clone();
Rc::new(move |fs: List<(Vis, (u64, Ty))>| -> ((List<Wpred>, Fields), List<Lexeme>) {
    ((ws_cap.clone(), Fields::FNamed (fs.clone())), ys_cap.clone())
})
                                    }) as Rc<dyn Fn(List<(Vis, (u64, Ty))>) -> ((List<Wpred>, Fields), List<Lexeme>)>),
                                    ty_map_options((({
                                        let tab_capa = tab_cap.clone();
let fuel_capa = fuel_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(Vis, (u64, Ty))> {
    named_field(fuel_capa.clone(), tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Vis, (u64, Ty))>>), ty_csv(body.clone()))
                                )
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Wpred>, List<Lexeme>)) -> Option<((List<Wpred>, Fields), List<Lexeme>)>>)
        ),
        Option::Some ((Lexeme::Group (Delim::Round, p0), ys)) => {
            let args = *p0;
            bind(
                ty_map_options((({
                    let tab_cap = tab.clone();
                    let fuel_cap = fuel.clone();
                    Rc::new(move |a: List<Lexeme>| -> Option<(Vis, Ty)> {
                        tuple_field(fuel_cap.clone(), tab_cap.clone(), a.clone())
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Vis, Ty)>>), ty_csv(args.clone())),
                (({
                    let ys_cap = ys.clone();
                    let tab_cap = tab.clone();
                    let fuel_cap = fuel.clone();
                    Rc::new(move |fields: List<(Vis, Ty)>| -> Option<((List<Wpred>, Fields), List<Lexeme>)> {
                        bind(
                            read_where(fuel_cap.clone(), tab_cap.clone(), ys_cap.clone()),
                            (({
                                let fields_cap = fields.clone();
                                Rc::new(move |a: (List<Wpred>, List<Lexeme>)| -> Option<((List<Wpred>, Fields), List<Lexeme>)> {
                                    match a.clone() {
                                        (ws, after) => map_option((({
    let fields_capa = fields_cap.clone();
    let ws_cap = ws.clone();
    Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
        ((ws_cap.clone(), Fields::FTuple (fields_capa.clone())), aa.clone())
    })
}) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((List<Wpred>, List<Lexeme>)) -> Option<((List<Wpred>, Fields), List<Lexeme>)>>)
                        )
                    })
                }) as Rc<dyn Fn(List<(Vis, Ty)>) -> Option<((List<Wpred>, Fields), List<Lexeme>)>>)
            )
        },
        Option::Some ((Lexeme::Group (Delim::Square, _), _)) => bind(
            read_where(fuel.clone(), tab.clone(), ts.clone()),
            (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: (List<Wpred>, List<Lexeme>)| -> Option<((List<Wpred>, Fields), List<Lexeme>)> {
                    match a.clone() {
                        (ws, after) => match crate::Bytes::uncons(after.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Atom (_, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Round, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Square, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
                                let body = *p0;
                                map_option(
                                    (({
                                        let ys_cap = ys.clone();
let ws_cap = ws.clone();
Rc::new(move |fs: List<(Vis, (u64, Ty))>| -> ((List<Wpred>, Fields), List<Lexeme>) {
    ((ws_cap.clone(), Fields::FNamed (fs.clone())), ys_cap.clone())
})
                                    }) as Rc<dyn Fn(List<(Vis, (u64, Ty))>) -> ((List<Wpred>, Fields), List<Lexeme>)>),
                                    ty_map_options((({
                                        let tab_capa = tab_cap.clone();
let fuel_capa = fuel_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(Vis, (u64, Ty))> {
    named_field(fuel_capa.clone(), tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Vis, (u64, Ty))>>), ty_csv(body.clone()))
                                )
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Wpred>, List<Lexeme>)) -> Option<((List<Wpred>, Fields), List<Lexeme>)>>)
        ),
        Option::Some ((Lexeme::Group (Delim::Curly, _), _)) => bind(
            read_where(fuel.clone(), tab.clone(), ts.clone()),
            (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: (List<Wpred>, List<Lexeme>)| -> Option<((List<Wpred>, Fields), List<Lexeme>)> {
                    match a.clone() {
                        (ws, after) => match crate::Bytes::uncons(after.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Atom (_, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Round, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Square, _), _)) => map_option((({
                                let ws_cap = ws.clone();
                                Rc::new(move |aa: List<Lexeme>| -> ((List<Wpred>, Fields), List<Lexeme>) {
                                    ((ws_cap.clone(), Fields::FUnit), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> ((List<Wpred>, Fields), List<Lexeme>)>), after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), after.clone())),
                            Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
                                let body = *p0;
                                map_option(
                                    (({
                                        let ys_cap = ys.clone();
let ws_cap = ws.clone();
Rc::new(move |fs: List<(Vis, (u64, Ty))>| -> ((List<Wpred>, Fields), List<Lexeme>) {
    ((ws_cap.clone(), Fields::FNamed (fs.clone())), ys_cap.clone())
})
                                    }) as Rc<dyn Fn(List<(Vis, (u64, Ty))>) -> ((List<Wpred>, Fields), List<Lexeme>)>),
                                    ty_map_options((({
                                        let tab_capa = tab_cap.clone();
let fuel_capa = fuel_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(Vis, (u64, Ty))> {
    named_field(fuel_capa.clone(), tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Vis, (u64, Ty))>>), ty_csv(body.clone()))
                                )
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Wpred>, List<Lexeme>)) -> Option<((List<Wpred>, Fields), List<Lexeme>)>>)
        ),
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_attrs
    (x1ja: BigInt, xa: List<Lexeme>) -> Option<(List<Attr>, List<Lexeme>)> {
    if x1ja.clone() == BigInt::ZERO {
        Option::<(List<Attr>, List<Lexeme>)>::None
    } else {
        match crate::Bytes::uncons(xa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => Option::Some ((identity::<List<Attr>>(List::nil()), identity::<List<Lexeme>>(List::nil()))),
            Option::Some ((Lexeme::Atom (LexKind::NameTok, x4a), ys)) => Option::Some ((identity::<List<Attr>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::NameTok, x4a.clone()),
                                ys.clone())))),
            Option::Some ((Lexeme::Atom (LexKind::LiteralTok, x4a), ys)) => Option::Some ((identity::<List<Attr>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::LiteralTok, x4a.clone()),
                                   ys.clone())))),
            Option::Some ((Lexeme::Atom (LexKind::PunctTok, x4a), ys)) => match crate::Bytes::uncons(ys.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => Option::Some ((identity::<List<Attr>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                 identity::<List<Lexeme>>(List::nil()))))),
                Option::Some ((Lexeme::Atom (x4ca, x3fa), ysa)) => Option::Some ((identity::<List<Attr>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                          identity::<List<Lexeme>>(List::cons(Lexeme::Atom (x4ca.clone(), x3fa.clone()),
             ysa.clone())))))),
                Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
                    let x3a = *p0;
                    Option::Some ((identity::<List<Attr>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                   identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(x3a.clone())),
      ysa.clone()))))))
                },
                Option::Some ((Lexeme::Group (Delim::Square, p0), ysa)) => {
                    let x3a = *p0;
                    if crate::Bytes::text_equal(x4a.clone(), identity::<List<u8>>(List::literal(b"#"))) {
                        bind(
                            read_attr(x3a.clone()),
                            (({
                                let ys_cap = ysa.clone();
                                let x1ja_cap = x1ja.clone();
                                Rc::new(move |a: Attr| -> Option<(List<Attr>, List<Lexeme>)> {
                                    bind(
                                        read_attrs((match (x1ja_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), ys_cap.clone()),
(({
    let a_cap = a.clone();
    Rc::new(move |b: (List<Attr>, List<Lexeme>)| -> Option<(List<Attr>, List<Lexeme>)> {
        match b.clone() {
            (asa, rest) => Option::Some ((identity::<List<Attr>>(List::cons(a_cap.clone(),
                           asa.clone())), rest.clone())),
            _ => panic!("non-exhaustive match")
        }
    })
}) as Rc<dyn Fn((List<Attr>, List<Lexeme>)) -> Option<(List<Attr>, List<Lexeme>)>>)
                                    )
                                })
                            }) as Rc<dyn Fn(Attr) -> Option<(List<Attr>, List<Lexeme>)>>)
                        )
                    } else {
                        Option::Some ((identity::<List<Attr>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                       identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(x3a.clone())),
          ysa.clone()))))))
                    }
                },
                Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
                    let x3a = *p0;
                    Option::Some ((identity::<List<Attr>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a.clone()),
                   identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(x3a.clone())),
      ysa.clone()))))))
                },
                _ => panic!("non-exhaustive match")
            },
            Option::Some ((Lexeme::Atom (LexKind::CommentTok, x4a), ys)) => Option::Some ((identity::<List<Attr>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::CommentTok, x4a.clone()),
                                   ys.clone())))),
            Option::Some ((Lexeme::Group (x4ba, p0), ys)) => {
                let x3ea = *p0;
                Option::Some ((identity::<List<Attr>>(List::nil()), identity::<List<Lexeme>>(List::cons(Lexeme::Group (x4ba.clone(), Box::new(x3ea.clone())),
               ys.clone()))))
            },
            _ => panic!("non-exhaustive match")
        }
    }
}

pub fn read_method
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<(FnDecl, List<Lexeme>)> {
    bind(
        read_attrs(fuel.clone(), ts.clone()),
        (({
            let tab_cap = tab.clone();
            let fuel_cap = fuel.clone();
            Rc::new(move |a: (List<Attr>, List<Lexeme>)| -> Option<(FnDecl, List<Lexeme>)> {
                match a.clone() {
                    (attrs, rest) => bind(
                        read_vis(rest.clone()),
                        (({
                            let attrs_cap = attrs.clone();
                            let tab_capa = tab_cap.clone();
                            let fuel_capa = fuel_cap.clone();
                            Rc::new(move |aa: (Vis, List<Lexeme>)| -> Option<(FnDecl, List<Lexeme>)> {
                                match aa.clone() {
                                    (v, tail) => bind(after_token(token_name(identity::<List<u8>>(List::literal(b"fn"))), tail.clone()), (({
                                        let v_cap = v.clone();
let attrs_capa = attrs_cap.clone();
let tab_capb = tab_capa.clone();
let fuel_capb = fuel_capa.clone();
Rc::new(move |ab: List<Lexeme>| -> Option<(FnDecl, List<Lexeme>)> {
    read_fn_decl(fuel_capb.clone(), tab_capb.clone(), attrs_capa.clone(), v_cap.clone(), ab.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(FnDecl, List<Lexeme>)>>)),
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((Vis, List<Lexeme>)) -> Option<(FnDecl, List<Lexeme>)>>)
                    ),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Attr>, List<Lexeme>)) -> Option<(FnDecl, List<Lexeme>)>>)
    )
}

pub fn read_item
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<(Item, List<Lexeme>)> {
    if fuel.clone() == BigInt::ZERO {
        Option::<(Item, List<Lexeme>)>::None
    } else {
        bind(
            read_attrs(suc((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } })), ts.clone()),
            (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: (List<Attr>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                    match a.clone() {
                        (attrs, rest) => bind(
                            read_vis(rest.clone()),
                            (({
                                let attrs_cap = attrs.clone();
                                let tab_capa = tab_cap.clone();
                                let fuel_capa = fuel_cap.clone();
                                Rc::new(move |aa: (Vis, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                                    match aa.clone() {
                                        (v, xs) => match crate::Bytes::uncons(xs.clone()) {
    Option::<(Lexeme, List<Lexeme>)>::None => Option::<(Item, List<Lexeme>)>::None,
    Option::Some ((Lexeme::Atom (LexKind::NameTok, tag), ys)) => {
        let ty = (({
            let tab_capb = tab_capa.clone();
            let fuel_capb = fuel_capa.clone();
            Rc::new(move |ab: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                read_type((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capb.clone(), ab.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>);
        let name = (({
            let tab_capb = tab_capa.clone();
            Rc::new(move |ab: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                take_name(tab_capb.clone(), ab.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>);
        let generic = (({
            let tab_capb = tab_capa.clone();
            let fuel_capb = fuel_capa.clone();
            Rc::new(move |ab: List<Lexeme>| -> Option<(List<Gparam>, List<Lexeme>)> {
                read_generics((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capb.clone(), ab.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(List<Gparam>, List<Lexeme>)>>);
        let predicates = (({
            let tab_capb = tab_capa.clone();
            let fuel_capb = fuel_capa.clone();
            Rc::new(move |ab: List<Lexeme>| -> Option<(List<Wpred>, List<Lexeme>)> {
                read_where((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capb.clone(), ab.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(List<Wpred>, List<Lexeme>)>>);
        let semicolon = ((Rc::new(move |ab: List<Lexeme>| -> Option<List<Lexeme>> {
            after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), ab.clone())
        })) as Rc<dyn Fn(List<Lexeme>) -> Option<List<Lexeme>>>);
        if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"fn"))) {
            map_option(((Rc::new(move |ab: (FnDecl, List<Lexeme>)| -> (Item, List<Lexeme>) {
                apfst(((Rc::new(move |ac: FnDecl| -> Item {
                    Item::IFn (ac.clone())
                })) as Rc<dyn Fn(FnDecl) -> Item>), ab.clone())
            })) as Rc<dyn Fn((FnDecl, List<Lexeme>)) -> (Item, List<Lexeme>)>), read_fn_decl((match (fuel_capa.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capa.clone(), attrs_cap.clone(), v.clone(), ys.clone()))
        } else {
            if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"struct"))) {
                bind(
                    (*name)(ys.clone()),
                    (({
                        let v_cap = v.clone();
                        let attrs_capa = attrs_cap.clone();
                        let tab_capb = tab_capa.clone();
                        let fuel_capb = fuel_capa.clone();
                        let generic_cap = generic.clone();
                        Rc::new(move |ab: (u64, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                            match ab.clone() {
                                (n, r) => bind(
                                    (*generic_cap)(r.clone()),
                                    (({
                                        let n_cap = n.clone();
let v_capa = v_cap.clone();
let attrs_capb = attrs_capa.clone();
let tab_capc = tab_capb.clone();
let fuel_capc = fuel_capb.clone();
Rc::new(move |ac: (List<Gparam>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
    match ac.clone() {
        (gs, ra) => bind(
            struct_tail((match (fuel_capc.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capc.clone(), ra.clone()),
            (({
                let gs_cap = gs.clone();
                let n_capa = n_cap.clone();
                let v_capb = v_capa.clone();
                let attrs_capc = attrs_capb.clone();
                Rc::new(move |ad: ((List<Wpred>, Fields), List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                    match ad.clone() {
                        (ae, b) => (*(match ae.clone() {
                            (ws, fs) => (({
                                let fs_cap = fs.clone();
                                let ws_cap = ws.clone();
                                let gs_capa = gs_cap.clone();
                                let n_capb = n_capa.clone();
                                let v_capc = v_capb.clone();
                                let attrs_capd = attrs_capc.clone();
                                Rc::new(move |more: List<Lexeme>| -> Option<(Item, List<Lexeme>)> {
                                    Option::Some ((Item::IStruct (attrs_capd.clone(), v_capc.clone(), n_capb.clone(), gs_capa.clone(), ws_cap.clone(), fs_cap.clone()), more.clone()))
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Item, List<Lexeme>)>>),
                            _ => panic!("non-exhaustive match")
                        }))(b.clone()),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn(((List<Wpred>, Fields), List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
        ),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((List<Gparam>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                                ),
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                )
            } else {
                if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"enum"))) {
                    bind(
                        (*name)(ys.clone()),
                        (({
                            let v_cap = v.clone();
                            let attrs_capa = attrs_cap.clone();
                            let tab_capb = tab_capa.clone();
                            let fuel_capb = fuel_capa.clone();
                            let predicates_cap = predicates.clone();
                            let generic_cap = generic.clone();
                            Rc::new(move |ab: (u64, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                                match ab.clone() {
                                    (n, r) => bind(
                                        (*generic_cap)(r.clone()),
(({
    let n_cap = n.clone();
    let v_capa = v_cap.clone();
    let attrs_capb = attrs_capa.clone();
    let tab_capc = tab_capb.clone();
    let fuel_capc = fuel_capb.clone();
    let predicates_capa = predicates_cap.clone();
    Rc::new(move |ac: (List<Gparam>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
        match ac.clone() {
            (gs, ra) => bind(
                (*predicates_capa)(ra.clone()),
                (({
                    let gs_cap = gs.clone();
                    let n_capa = n_cap.clone();
                    let v_capb = v_capa.clone();
                    let attrs_capc = attrs_capb.clone();
                    let tab_capd = tab_capc.clone();
                    let fuel_capd = fuel_capc.clone();
                    Rc::new(move |ad: (List<Wpred>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                        match ad.clone() {
                            (ws, rb) => bind(
                                take_block(rb.clone()),
                                (({
                                    let ws_cap = ws.clone();
                                    let gs_capa = gs_cap.clone();
                                    let n_capb = n_capa.clone();
                                    let v_capc = v_capb.clone();
                                    let attrs_capd = attrs_capc.clone();
                                    let tab_cape = tab_capd.clone();
                                    let fuel_cape = fuel_capd.clone();
                                    Rc::new(move |ae: (List<Lexeme>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                                        match ae.clone() {
    (body, more) => bind(
        ty_map_options((({
            let tab_capf = tab_cape.clone();
            let fuel_capf = fuel_cape.clone();
            Rc::new(move |af: List<Lexeme>| -> Option<(u64, Fields)> {
                read_variant((match (fuel_capf.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capf.clone(), af.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Fields)>>), ty_csv(body.clone())),
        (({
            let more_cap = more.clone();
            let ws_capa = ws_cap.clone();
            let gs_capb = gs_capa.clone();
            let n_capc = n_capb.clone();
            let v_capd = v_capc.clone();
            let attrs_cape = attrs_capd.clone();
            Rc::new(move |variants: List<(u64, Fields)>| -> Option<(Item, List<Lexeme>)> {
                Option::Some ((Item::IEnum (attrs_cape.clone(), v_capd.clone(), n_capc.clone(), gs_capb.clone(), ws_capa.clone(), variants.clone()), more_cap.clone()))
            })
        }) as Rc<dyn Fn(List<(u64, Fields)>) -> Option<(Item, List<Lexeme>)>>)
    ),
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                            ),
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Wpred>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    })
}) as Rc<dyn Fn((List<Gparam>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                                    ),
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                    )
                } else {
                    if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"use"))) &&
                    list_all(((Rc::new(move |ab: Attr| -> bool {
                        is_allow(ab.clone())
                    })) as Rc<dyn Fn(Attr) -> bool>), attrs_cap.clone()) {
                        bind(
                            read_use_tree((match (fuel_capa.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capa.clone(), ys.clone()),
                            (({
                                let semicolon_cap = semicolon.clone();
                                let v_cap = v.clone();
                                let attrs_capa = attrs_cap.clone();
                                Rc::new(move |ab: (UseTree, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                                    match ab.clone() {
                                        (tree, r) => map_option((({
    let tree_cap = tree.clone();
    let v_capa = v_cap.clone();
    let attrs_capb = attrs_capa.clone();
    Rc::new(move |ac: List<Lexeme>| -> (Item, List<Lexeme>) {
        (attributed_item(attrs_capb.clone(), Item::IUse (v_capa.clone(), tree_cap.clone())), ac.clone())
    })
}) as Rc<dyn Fn(List<Lexeme>) -> (Item, List<Lexeme>)>), (*semicolon_cap)(r.clone())),
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((UseTree, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                        )
                    } else {
                        if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"mod"))) &&
                        list_all(((Rc::new(move |ab: Attr| -> bool {
                            is_allow(ab.clone())
                        })) as Rc<dyn Fn(Attr) -> bool>), attrs_cap.clone()) {
                            bind(
                                (*name)(ys.clone()),
                                (({
                                    let tab_capb = tab_capa.clone();
                                    let fuel_capb = fuel_capa.clone();
                                    let semicolon_cap = semicolon.clone();
                                    let v_cap = v.clone();
                                    let attrs_capa = attrs_cap.clone();
                                    Rc::new(move |ab: (u64, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                                        match ab.clone() {
    (n, r) => match crate::Bytes::uncons(r.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
            let n_cap = n.clone();
            let v_capa = v_cap.clone();
            let attrs_capb = attrs_capa.clone();
            Rc::new(move |ac: List<Lexeme>| -> (Item, List<Lexeme>) {
                (attributed_item(attrs_capb.clone(), Item::IMod (v_capa.clone(), n_cap.clone(), Box::new(Option::<List<Item>>::None))), ac.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> (Item, List<Lexeme>)>), (*semicolon_cap)(r.clone())),
        Option::Some ((Lexeme::Atom (_, _), _)) => map_option((({
            let n_cap = n.clone();
            let v_capa = v_cap.clone();
            let attrs_capb = attrs_capa.clone();
            Rc::new(move |ac: List<Lexeme>| -> (Item, List<Lexeme>) {
                (attributed_item(attrs_capb.clone(), Item::IMod (v_capa.clone(), n_cap.clone(), Box::new(Option::<List<Item>>::None))), ac.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> (Item, List<Lexeme>)>), (*semicolon_cap)(r.clone())),
        Option::Some ((Lexeme::Group (Delim::Round, _), _)) => map_option((({
            let n_cap = n.clone();
            let v_capa = v_cap.clone();
            let attrs_capb = attrs_capa.clone();
            Rc::new(move |ac: List<Lexeme>| -> (Item, List<Lexeme>) {
                (attributed_item(attrs_capb.clone(), Item::IMod (v_capa.clone(), n_cap.clone(), Box::new(Option::<List<Item>>::None))), ac.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> (Item, List<Lexeme>)>), (*semicolon_cap)(r.clone())),
        Option::Some ((Lexeme::Group (Delim::Square, _), _)) => map_option((({
            let n_cap = n.clone();
            let v_capa = v_cap.clone();
            let attrs_capb = attrs_capa.clone();
            Rc::new(move |ac: List<Lexeme>| -> (Item, List<Lexeme>) {
                (attributed_item(attrs_capb.clone(), Item::IMod (v_capa.clone(), n_cap.clone(), Box::new(Option::<List<Item>>::None))), ac.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> (Item, List<Lexeme>)>), (*semicolon_cap)(r.clone())),
        Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
            let body = *p0;
            map_option(
                (({
                    let ys_cap = ysa.clone();
                    let n_cap = n.clone();
                    let v_capa = v_cap.clone();
                    let attrs_capb = attrs_capa.clone();
                    Rc::new(move |xsa: List<Item>| -> (Item, List<Lexeme>) {
                        (attributed_item(attrs_capb.clone(), Item::IMod (v_capa.clone(), n_cap.clone(), Box::new(Option::Some (xsa.clone())))), ys_cap.clone())
                    })
                }) as Rc<dyn Fn(List<Item>) -> (Item, List<Lexeme>)>),
                read_module_items((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), (({
                    let tab_capc = tab_capb.clone();
                    let fuel_capc = fuel_capb.clone();
                    Rc::new(move |ac: List<Lexeme>| -> Option<(Item, List<Lexeme>)> {
                        read_item((match (fuel_capc.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capc.clone(), ac.clone())
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Item, List<Lexeme>)>>), body.clone())
            )
        },
        _ => panic!("non-exhaustive match")
    },
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                            )
                        } else {
                            if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"impl"))) &&
                                 equal_vis(v.clone(), Vis::Priv) {
                                bind(
                                    (*generic)(ys.clone()),
                                    (({
                                        let attrs_capa = attrs_cap.clone();
let predicates_cap = predicates.clone();
let tab_capb = tab_capa.clone();
let fuel_capb = fuel_capa.clone();
Rc::new(move |ab: (List<Gparam>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
    match ab.clone() {
        (gs, r) => bind(
            read_impl_head((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capb.clone(), r.clone()),
            (({
                let gs_cap = gs.clone();
                let attrs_capb = attrs_capa.clone();
                let tab_capc = tab_capb.clone();
                let fuel_capc = fuel_capb.clone();
                let predicates_capa = predicates_cap.clone();
                Rc::new(move |ac: ((Option<List<u64>>, Ty), List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                    match ac.clone() {
                        (ad, b) => (*(match ad.clone() {
                            (tr, t) => (({
                                let t_cap = t.clone();
                                let tr_cap = tr.clone();
                                let gs_capa = gs_cap.clone();
                                let attrs_capc = attrs_capb.clone();
                                let tab_capd = tab_capc.clone();
                                let fuel_capd = fuel_capc.clone();
                                let predicates_capb = predicates_capa.clone();
                                Rc::new(move |ra: List<Lexeme>| -> Option<(Item, List<Lexeme>)> {
                                    bind(
                                        (*predicates_capb)(ra.clone()),
(({
    let t_capa = t_cap.clone();
    let tr_capa = tr_cap.clone();
    let gs_capb = gs_capa.clone();
    let attrs_capd = attrs_capc.clone();
    let tab_cape = tab_capd.clone();
    let fuel_cape = fuel_capd.clone();
    Rc::new(move |ae: (List<Wpred>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
        match ae.clone() {
            (ws, rb) => bind(
                take_block(rb.clone()),
                (({
                    let ws_cap = ws.clone();
                    let t_capb = t_capa.clone();
                    let tr_capb = tr_capa.clone();
                    let gs_capc = gs_capb.clone();
                    let attrs_cape = attrs_capd.clone();
                    let tab_capf = tab_cape.clone();
                    let fuel_capf = fuel_cape.clone();
                    Rc::new(move |af: (List<Lexeme>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                        match af.clone() {
                            (body, more) => bind(
                                read_many((match (fuel_capf.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), (({
                                    let tab_capg = tab_capf.clone();
                                    let fuel_capg = fuel_capf.clone();
                                    Rc::new(move |ag: List<Lexeme>| -> Option<(FnDecl, List<Lexeme>)> {
                                        read_method((match (fuel_capg.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capg.clone(), ag.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(FnDecl, List<Lexeme>)>>), body.clone()),
                                (({
                                    let more_cap = more.clone();
                                    let ws_capa = ws_cap.clone();
                                    let t_capc = t_capb.clone();
                                    let tr_capc = tr_capb.clone();
                                    let gs_capd = gs_capc.clone();
                                    let attrs_capf = attrs_cape.clone();
                                    Rc::new(move |fns: List<FnDecl>| -> Option<(Item, List<Lexeme>)> {
                                        Option::Some ((Item::IImpl (attrs_capf.clone(), gs_capd.clone(), tr_capc.clone(), t_capc.clone(), ws_capa.clone(), fns.clone()), more_cap.clone()))
                                    })
                                }) as Rc<dyn Fn(List<FnDecl>) -> Option<(Item, List<Lexeme>)>>)
                            ),
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    })
}) as Rc<dyn Fn((List<Wpred>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                                    )
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Item, List<Lexeme>)>>),
                            _ => panic!("non-exhaustive match")
                        }))(b.clone()),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn(((Option<List<u64>>, Ty), List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
        ),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((List<Gparam>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                                )
                            } else {
                                if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"trait"))) {
                                    bind(
                                        read_path(tab_capa.clone(), ys.clone()),
(({
    let v_cap = v.clone();
    let attrs_capa = attrs_cap.clone();
    let predicates_cap = predicates.clone();
    let tab_capb = tab_capa.clone();
    let fuel_capb = fuel_capa.clone();
    let generic_cap = generic.clone();
    Rc::new(move |ab: (List<u64>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
        match ab.clone() {
            (tr, r) => bind(
                (*generic_cap)(r.clone()),
                (({
                    let tr_cap = tr.clone();
                    let v_capa = v_cap.clone();
                    let attrs_capb = attrs_capa.clone();
                    let predicates_capa = predicates_cap.clone();
                    let tab_capc = tab_capb.clone();
                    let fuel_capc = fuel_capb.clone();
                    Rc::new(move |ac: (List<Gparam>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                        match ac.clone() {
                            (gs, ra) => bind(
                                if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), ra.clone()) {
                                    match split_plain(token_name(identity::<List<u8>>(List::literal(b"where"))), tl(ra.clone())) {
                                        (bs, suffix) => match (take_while(((Rc::new(move |ad: Lexeme| -> bool {
    (*comp(((Rc::new(move |ae: bool| -> bool {
        ! ae.clone()
    })) as Rc<dyn Fn(bool) -> bool>), ((Rc::new(move |ae: Lexeme| -> bool {
        header_end(ae.clone())
    })) as Rc<dyn Fn(Lexeme) -> bool>)))(ad.clone())
})) as Rc<dyn Fn(Lexeme) -> bool>), bs.clone()), drop_while(((Rc::new(move |ad: Lexeme| -> bool {
    (*comp(((Rc::new(move |ae: bool| -> bool {
        ! ae.clone()
    })) as Rc<dyn Fn(bool) -> bool>), ((Rc::new(move |ae: Lexeme| -> bool {
        header_end(ae.clone())
    })) as Rc<dyn Fn(Lexeme) -> bool>)))(ad.clone())
})) as Rc<dyn Fn(Lexeme) -> bool>), bs.clone())) {
    (bsa, suite) => map_option(
        (({
            let suffix_cap = suffix.clone();
            let suite_cap = suite.clone();
            Rc::new(move |xsa: List<Bound>| -> (List<Bound>, List<Lexeme>) {
                (xsa.clone(), append(suite_cap.clone(), suffix_cap.clone()))
            })
        }) as Rc<dyn Fn(List<Bound>) -> (List<Bound>, List<Lexeme>)>),
        read_bounds((match (fuel_capc.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capc.clone(), bsa.clone())
    ),
    _ => panic!("non-exhaustive match")
},
_ => panic!("non-exhaustive match")
                                    }
                                } else {
                                    Option::Some ((identity::<List<Bound>>(List::nil()), ra.clone()))
                                },
                                (({
                                    let gs_cap = gs.clone();
                                    let tr_capa = tr_cap.clone();
                                    let v_capb = v_capa.clone();
                                    let attrs_capc = attrs_capb.clone();
                                    let tab_capd = tab_capc.clone();
                                    let fuel_capd = fuel_capc.clone();
                                    let predicates_capb = predicates_capa.clone();
                                    Rc::new(move |ad: (List<Bound>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                                        match ad.clone() {
    (bounds, rb) => bind(
        (*predicates_capb)(rb.clone()),
        (({
            let bounds_cap = bounds.clone();
            let gs_capa = gs_cap.clone();
            let tr_capb = tr_capa.clone();
            let v_capc = v_capb.clone();
            let attrs_capd = attrs_capc.clone();
            let tab_cape = tab_capd.clone();
            let fuel_cape = fuel_capd.clone();
            Rc::new(move |ae: (List<Wpred>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                match ae.clone() {
                    (ws, rc) => bind(
                        take_block(rc.clone()),
                        (({
                            let ws_cap = ws.clone();
                            let bounds_capa = bounds_cap.clone();
                            let gs_capb = gs_capa.clone();
                            let tr_capc = tr_capb.clone();
                            let v_capd = v_capc.clone();
                            let attrs_cape = attrs_capd.clone();
                            let tab_capf = tab_cape.clone();
                            let fuel_capf = fuel_cape.clone();
                            Rc::new(move |af: (List<Lexeme>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                                match af.clone() {
                                    (body, more) => bind(
                                        read_many((match (fuel_capf.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), (({
    let tab_capg = tab_capf.clone();
    let fuel_capg = fuel_capf.clone();
    Rc::new(move |ag: List<Lexeme>| -> Option<(FnSig, List<Lexeme>)> {
        read_trait_method((match (fuel_capg.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capg.clone(), ag.clone())
    })
}) as Rc<dyn Fn(List<Lexeme>) -> Option<(FnSig, List<Lexeme>)>>), body.clone()),
(({
    let more_cap = more.clone();
    let ws_capa = ws_cap.clone();
    let bounds_capb = bounds_capa.clone();
    let gs_capc = gs_capb.clone();
    let tr_capd = tr_capc.clone();
    let v_cape = v_capd.clone();
    let attrs_capf = attrs_cape.clone();
    Rc::new(move |sigs: List<FnSig>| -> Option<(Item, List<Lexeme>)> {
        Option::Some ((Item::ITrait (attrs_capf.clone(), v_cape.clone(), tr_capd.clone(), gs_capc.clone(), bounds_capb.clone(), ws_capa.clone(), sigs.clone()), more_cap.clone()))
    })
}) as Rc<dyn Fn(List<FnSig>) -> Option<(Item, List<Lexeme>)>>)
                                    ),
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                    ),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Wpred>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
    ),
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((List<Bound>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                            ),
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Gparam>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    })
}) as Rc<dyn Fn((List<u64>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                                    )
                                } else {
                                    if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"type"))) &&
                                    list_all(((Rc::new(move |ab: Attr| -> bool {
                                        is_allow(ab.clone())
                                    })) as Rc<dyn Fn(Attr) -> bool>), attrs_cap.clone()) {
                                        bind(
    (*name)(ys.clone()),
    (({
        let semicolon_cap = semicolon.clone();
        let v_cap = v.clone();
        let attrs_capa = attrs_cap.clone();
        let ty_cap = ty.clone();
        let predicates_cap = predicates.clone();
        let generic_cap = generic.clone();
        Rc::new(move |ab: (u64, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
            match ab.clone() {
                (n, r) => bind(
                    (*generic_cap)(r.clone()),
                    (({
                        let semicolon_capa = semicolon_cap.clone();
                        let n_cap = n.clone();
                        let v_capa = v_cap.clone();
                        let attrs_capb = attrs_capa.clone();
                        let ty_capa = ty_cap.clone();
                        let predicates_capa = predicates_cap.clone();
                        Rc::new(move |ac: (List<Gparam>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                            match ac.clone() {
                                (gs, ra) => bind(
                                    (*predicates_capa)(ra.clone()),
                                    (({
                                        let semicolon_capb = semicolon_capa.clone();
let gs_cap = gs.clone();
let n_capa = n_cap.clone();
let v_capb = v_capa.clone();
let attrs_capc = attrs_capb.clone();
let ty_capb = ty_capa.clone();
Rc::new(move |ad: (List<Wpred>, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
    match ad.clone() {
        (ws, rb) => bind(
            after_token(ty_sym(identity::<List<u8>>(List::literal(b"="))), rb.clone()),
            (({
                let semicolon_capc = semicolon_capb.clone();
                let ws_cap = ws.clone();
                let gs_capa = gs_cap.clone();
                let n_capb = n_capa.clone();
                let v_capc = v_capb.clone();
                let attrs_capd = attrs_capc.clone();
                let ty_capc = ty_capb.clone();
                Rc::new(move |rhs: List<Lexeme>| -> Option<(Item, List<Lexeme>)> {
                    bind(
                        (*ty_capc)(rhs.clone()),
                        (({
                            let semicolon_capd = semicolon_capc.clone();
                            let ws_capa = ws_cap.clone();
                            let gs_capb = gs_capa.clone();
                            let n_capc = n_capb.clone();
                            let v_capd = v_capc.clone();
                            let attrs_cape = attrs_capd.clone();
                            Rc::new(move |ae: (Ty, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                                match ae.clone() {
                                    (t, rc) => map_option((({
                                        let t_cap = t.clone();
let ws_capb = ws_capa.clone();
let gs_capc = gs_capb.clone();
let n_capd = n_capc.clone();
let v_cape = v_capd.clone();
let attrs_capf = attrs_cape.clone();
Rc::new(move |af: List<Lexeme>| -> (Item, List<Lexeme>) {
    (attributed_item(attrs_capf.clone(), Item::IAlias (v_cape.clone(), n_capd.clone(), gs_capc.clone(), ws_capb.clone(), t_cap.clone())), af.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> (Item, List<Lexeme>)>), (*semicolon_capd)(rc.clone())),
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((Ty, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                    )
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Item, List<Lexeme>)>>)
        ),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((List<Wpred>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                                ),
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((List<Gparam>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        })
    }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
)
                                    } else {
                                        if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"const"))) &&
list_all(((Rc::new(move |ab: Attr| -> bool {
    is_allow(ab.clone())
})) as Rc<dyn Fn(Attr) -> bool>), attrs_cap.clone()) {
    bind(
        (*name)(ys.clone()),
        (({
            let semicolon_cap = semicolon.clone();
            let v_cap = v.clone();
            let attrs_capa = attrs_cap.clone();
            let tab_capb = tab_capa.clone();
            let ty_cap = ty.clone();
            Rc::new(move |ab: (u64, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                match ab.clone() {
                    (n, r) => bind(
                        after_token(ty_sym(identity::<List<u8>>(List::literal(b":"))), r.clone()),
                        (({
                            let semicolon_capa = semicolon_cap.clone();
                            let n_cap = n.clone();
                            let v_capa = v_cap.clone();
                            let attrs_capb = attrs_capa.clone();
                            let tab_capc = tab_capb.clone();
                            let ty_capa = ty_cap.clone();
                            Rc::new(move |tsa: List<Lexeme>| -> Option<(Item, List<Lexeme>)> {
                                bind(
                                    (*ty_capa)(tsa.clone()),
                                    (({
                                        let semicolon_capb = semicolon_capa.clone();
let n_capa = n_cap.clone();
let v_capb = v_capa.clone();
let attrs_capc = attrs_capb.clone();
let tab_capd = tab_capc.clone();
Rc::new(move |ac: (Ty, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
    match ac.clone() {
        (t, ra) => bind(
            after_token(ty_sym(identity::<List<u8>>(List::literal(b"="))), ra.clone()),
            (({
                let semicolon_capc = semicolon_capb.clone();
                let t_cap = t.clone();
                let n_capb = n_capa.clone();
                let v_capc = v_capb.clone();
                let attrs_capd = attrs_capc.clone();
                let tab_cape = tab_capd.clone();
                Rc::new(move |rhs: List<Lexeme>| -> Option<(Item, List<Lexeme>)> {
                    bind(
                        read_expr(expression_fuel(rhs.clone()), tab_cape.clone(), true, BigInt::ZERO, rhs.clone()),
                        (({
                            let semicolon_capd = semicolon_capc.clone();
                            let t_capa = t_cap.clone();
                            let n_capc = n_capb.clone();
                            let v_capd = v_capc.clone();
                            let attrs_cape = attrs_capd.clone();
                            Rc::new(move |ad: (Expr, List<Lexeme>)| -> Option<(Item, List<Lexeme>)> {
                                match ad.clone() {
                                    (e, rb) => map_option((({
                                        let e_cap = e.clone();
let t_capb = t_capa.clone();
let n_capd = n_capc.clone();
let v_cape = v_capd.clone();
let attrs_capf = attrs_cape.clone();
Rc::new(move |ae: List<Lexeme>| -> (Item, List<Lexeme>) {
    (attributed_item(attrs_capf.clone(), Item::IConst (v_cape.clone(), n_capd.clone(), t_capb.clone(), e_cap.clone())), ae.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> (Item, List<Lexeme>)>), (*semicolon_capd)(rb.clone())),
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                    )
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Item, List<Lexeme>)>>)
        ),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((Ty, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                                )
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Item, List<Lexeme>)>>)
                    ),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
    )
} else {
    Option::<(Item, List<Lexeme>)>::None
}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    },
    Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<(Item, List<Lexeme>)>::None,
    Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => Option::<(Item, List<Lexeme>)>::None,
    Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<(Item, List<Lexeme>)>::None,
    Option::Some ((Lexeme::Group (_, _), _)) => Option::<(Item, List<Lexeme>)>::None,
    _ => panic!("non-exhaustive match")
},
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((Vis, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
                        ),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Attr>, List<Lexeme>)) -> Option<(Item, List<Lexeme>)>>)
        )
    }
}

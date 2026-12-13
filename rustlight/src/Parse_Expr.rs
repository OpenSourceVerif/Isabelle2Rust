use num_bigint::*;
use num_traits::sign::Signed as _;

use ::std::convert::identity;
use crate::Arith::Num;
use crate::Arith::One;
use crate::Arith::nat;
use crate::Arith::suc;
use crate::Bytes::List;
use crate::Expr_Precedence::block_expression;
use crate::Expr_Precedence::cast_precedence;
use crate::Expr_Precedence::postfix_precedence;
use crate::Expr_Precedence::read_operator;
use crate::Expr_Precedence::unary_precedence;
use crate::Expr_Precedence::write_operator;
use crate::Fun::comp;
use crate::HOL::Equal;
use crate::Lexer::Delim;
use crate::Lexer::LexKind;
use crate::Lexer::Lexeme;
use crate::Lexer::source_bytes;
use crate::List::butlast;
use crate::List::last;
use crate::List::list_ex;
use crate::List::member;
use crate::List::null;
use crate::List::size_list;
use crate::List::tl;
use crate::Map::map_of;
use crate::Option::bind;
use crate::Option::is_none;
use crate::Option::map_option;
use crate::Parse_Types::after_token;
use crate::Parse_Types::decl_name;
use crate::Parse_Types::decode_integer;
use crate::Parse_Types::generic_args;
use crate::Parse_Types::path_names;
use crate::Parse_Types::read_fn_sig;
use crate::Parse_Types::read_lit;
use crate::Parse_Types::read_literal_text;
use crate::Parse_Types::read_param;
use crate::Parse_Types::read_path;
use crate::Parse_Types::read_pattern;
use crate::Parse_Types::read_type;
use crate::Parse_Types::split_plain;
use crate::Parse_Types::symbol;
use crate::Parse_Types::take_mut;
use crate::Parse_Types::take_name;
use crate::Parse_Types::token_name;
use crate::Parse_Types::ty_csv;
use crate::Parse_Types::ty_fuel;
use crate::Parse_Types::ty_map_options;
use crate::Parse_Types::ty_open_angles;
use crate::Parse_Types::ty_parts;
use crate::Parse_Types::ty_starts;
use crate::Parse_Types::ty_sym;
use crate::Parse_Types::whole;
use crate::Product_Type::apfst;
use crate::Product_Type::apsnd;
use crate::Product_Type::snd;
use crate::RL_Ident::Attr;
use crate::RL_Ident::Ident;
use crate::RL_Ident::Member;
use crate::RL_Ident::Mut;
use crate::RL_Ident::PathRef;
use crate::RL_Ident::Symtab;
use crate::RL_Ident::Vis;
use crate::RL_Ident::written_path;
use crate::RL_Ops::Bop;
use crate::RL_Ops::Lit;
use crate::RL_Ops::Uop;
use crate::RL_Syntax::Arm;
use crate::RL_Syntax::Blk;
use crate::RL_Syntax::Ekind;
use crate::RL_Syntax::Expr;
use crate::RL_Syntax::FnDecl;
use crate::RL_Syntax::FnSig;
use crate::RL_Syntax::MacroStringLiteral;
use crate::RL_Syntax::Pat;
use crate::RL_Syntax::Stmt;
use crate::RL_Types::IntTy;
use crate::RL_Types::Ty;
use crate::RustLight::Option;

use std::rc::Rc;

pub fn call_node (tab: Symtab, e: Expr, args: List<Expr>) -> Ekind {
    match (e.clone(), args.clone()) {
        (p0, b) => match p0 {
            Expr::Expr (p1, _) => match *p1 {
                Ekind::ELit (_) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EVar (_) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EPath (refa, ts) => match crate::Bytes::uncons(b.clone()) {
                    Option::<(Expr, List<Expr>)>::None => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                    Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
                        Option::<(Expr, List<Expr>)>::None => {
                            let name = path_names(tab.clone(), written_path(refa.clone()));
                            if member(identity::<List<List<List<u8>>>>(List::cons(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"std")),
                               identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"convert")),
                    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"identity")),
         identity::<List<List<u8>>>(List::nil()))))))),
                                 identity::<List<List<List<u8>>>>(List::cons(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::nil()),
                          identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"std")),
               identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"convert")),
    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"identity")),
                                 identity::<List<List<u8>>>(List::nil()))))))))),
                            identity::<List<List<List<u8>>>>(List::nil()))))), name.clone()) {
                                Ekind::EIdentity (written_path(refa.clone()), ts.clone(), Box::new(y.clone()))
                            } else {
                                if ! null(ts.clone()) {
                                    Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone()))
                                } else {
                                    if member(identity::<List<List<List<u8>>>>(List::cons(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Box")),
                                       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"new")),
                            identity::<List<List<u8>>>(List::nil()))))),
 identity::<List<List<List<u8>>>>(List::cons(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"std")),
                                  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"boxed")),
                       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Box")),
            identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"new")),
 identity::<List<List<u8>>>(List::nil()))))))))),
                                    identity::<List<List<List<u8>>>>(List::cons(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::nil()),
                             identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"std")),
                  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"boxed")),
       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Box")),
                                    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"new")),
                         identity::<List<List<u8>>>(List::nil()))))))))))),
                               identity::<List<List<List<u8>>>>(List::nil()))))))), name.clone()) {
                                        Ekind::EBoxNew (Option::Some (written_path(refa.clone())), Box::new(y.clone()))
                                    } else {
                                        if member(identity::<List<List<List<u8>>>>(List::cons(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Rc")),
   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"new")),
                                identity::<List<List<u8>>>(List::nil()))))),
     identity::<List<List<List<u8>>>>(List::cons(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"std")),
                                      identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"rc")),
                           identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Rc")),
                identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"new")),
     identity::<List<List<u8>>>(List::nil()))))))))),
identity::<List<List<List<u8>>>>(List::cons(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::nil()),
                                 identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"std")),
                      identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"rc")),
           identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Rc")),
identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"new")),
                             identity::<List<List<u8>>>(List::nil()))))))))))),
                                   identity::<List<List<List<u8>>>>(List::nil()))))))), name.clone()) {
    Ekind::ERcNew (Option::Some (written_path(refa.clone())), Box::new(y.clone()))
} else {
    Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone()))
}
                                    }
                                }
                            }
                        },
                        Option::Some ((_, _)) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                        _ => panic!("non-exhaustive match")
                    },
                    _ => panic!("non-exhaustive match")
                },
                Ekind::EAssocPath (_, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::ETuple (_) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EArray (_) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::ECtor (_, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EStruct (_, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EField (_, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EIndex (_, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EUnOp (_, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EBinOp (_, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::ECast (_, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EBorrow (_, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::ECall (_, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EMethod (_, _, _, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::ETraitCall (_, _, _, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EIdentity (_, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EBoxNew (_, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::ERcNew (_, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EPanic (_) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EClosure (_, _, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EBlock (_) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EIf (_, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EIfLet (_, _, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EIfLetChain (_, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EMatch (_, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::ELoop (_) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EWhile (_, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EAssign (_, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                Ekind::EAssignOp (_, _, _) => Ekind::ECall (Box::new(e.clone()), identity::<List<Ty>>(List::nil()), Box::new(args.clone())),
                _ => panic!("non-exhaustive match")
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn expr_node (k: Ekind) -> Expr {
    Expr::Expr (Box::new(k.clone()), Option::<Ty>::None)
}

pub fn member_of (tab: Symtab, x1: Lexeme) -> Option<Member> {
    match (tab, x1) {
        (tab, Lexeme::Atom (LexKind::NameTok, n)) => if decl_name(n.clone()) {
            map_option(((Rc::new(move |a: u64| -> Member {
                Member::NamedField (a.clone())
            })) as Rc<dyn Fn(u64) -> Member>), symbol(tab.clone(), n.clone()))
        } else {
            Option::<Member>::None
        },
        (_, Lexeme::Atom (LexKind::LiteralTok, n)) => match decode_integer(n.clone()) {
            Option::<(BigInt, Option<IntTy>)>::None => Option::<Member>::None,
            Option::Some ((i, Option::<IntTy>::None)) => map_option(((Rc::new(move |a: u64| -> Member {
                Member::TupleIdx (a.clone())
            })) as Rc<dyn Fn(u64) -> Member>), crate::RustLight_Index::checked(nat(i.clone()))),
            Option::Some ((_, Option::Some (_))) => Option::<Member>::None,
            _ => panic!("non-exhaustive match")
        },
        (_, Lexeme::Atom (LexKind::PunctTok, _)) => Option::<Member>::None,
        (_, Lexeme::Atom (LexKind::CommentTok, _)) => Option::<Member>::None,
        (_, Lexeme::Group (_, _)) => Option::<Member>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn starts_block_expression (xa: List<Lexeme>) -> bool {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => false,
        Option::Some ((Lexeme::Atom (LexKind::NameTok, x2ba), _)) => member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"if")),
                         identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"match")),
              identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"loop")),
   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"while")),
                                identity::<List<List<u8>>>(List::nil()))))))))), x2ba.clone()),
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => false,
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => false,
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => false,
        Option::Some ((Lexeme::Group (Delim::Round, _), _)) => false,
        Option::Some ((Lexeme::Group (Delim::Square, _), _)) => false,
        Option::Some ((Lexeme::Group (Delim::Curly, _), _)) => true,
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_statement_expr
    (prefix: Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>,
      suffix: Rc<dyn Fn(Expr, List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<(Expr, List<Lexeme>)> {
    bind(
        (*prefix)(ts.clone()),
        (({
            let suffix_cap = suffix.clone();
            let ts_cap = ts.clone();
            Rc::new(move |a: (Expr, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                match a.clone() {
                    (e, rest) => if starts_block_expression(ts_cap.clone()) &&
                                      ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"."))), rest.clone()) {
                        Option::Some ((e.clone(), rest.clone()))
                    } else {
                        (*suffix_cap)(e.clone(), rest.clone())
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
    )
}

pub fn tuple_index_receiver (x0: Expr) -> bool {
    match x0 {
        Expr::Expr (p0, _) => match *p0 {
            Ekind::ELit (p0a) => match p0a {
                Lit::LInt (_, _) => false,
                Lit::LUnit => true,
                Lit::LBool (_) => true,
                Lit::LChar (_) => true,
                Lit::LByte (_) => true,
                Lit::LStr (_) => true,
                Lit::LByteStr (_) => true,
                _ => panic!("non-exhaustive match")
            },
            Ekind::EVar (_) => true,
            Ekind::EPath (_, _) => true,
            Ekind::EAssocPath (_, _, _) => true,
            Ekind::ETuple (_) => true,
            Ekind::EArray (_) => true,
            Ekind::ECtor (_, _, _) => true,
            Ekind::EStruct (_, _, _) => true,
            Ekind::EField (_, _) => true,
            Ekind::EIndex (_, _) => true,
            Ekind::EUnOp (_, _) => true,
            Ekind::EBinOp (_, _, _) => true,
            Ekind::ECast (_, _) => true,
            Ekind::EBorrow (_, _) => true,
            Ekind::ECall (_, _, _) => true,
            Ekind::EMethod (_, _, _, _, _) => true,
            Ekind::ETraitCall (_, _, _, _, _) => true,
            Ekind::EIdentity (_, _, _) => true,
            Ekind::EBoxNew (_, _) => true,
            Ekind::ERcNew (_, _) => true,
            Ekind::EPanic (_) => true,
            Ekind::EClosure (_, _, _, _) => true,
            Ekind::EBlock (_) => true,
            Ekind::EIf (_, _, _) => true,
            Ekind::EIfLet (_, _, _, _) => true,
            Ekind::EIfLetChain (_, _, _) => true,
            Ekind::EMatch (_, _) => true,
            Ekind::ELoop (_) => true,
            Ekind::EWhile (_, _) => true,
            Ekind::EAssign (_, _) => true,
            Ekind::EAssignOp (_, _, _) => true,
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn delimited_list <A>
    (k: BigInt, reader: Rc<dyn Fn(List<Lexeme>) -> Option<(A, List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<(List<A>, List<Lexeme>)>
where
    A : Clone + 'static
{
    if k.clone() == BigInt::ZERO {
        if null(ts.clone()) {
            Option::Some ((identity::<List<A>>(List::nil()), identity::<List<Lexeme>>(List::nil())))
        } else {
            Option::<(List<A>, List<Lexeme>)>::None
        }
    } else {
        if null(ts.clone()) {
            Option::Some ((identity::<List<A>>(List::nil()), identity::<List<Lexeme>>(List::nil())))
        } else {
            bind(
                (*reader)(ts.clone()),
                (({
                    let reader_cap = reader.clone();
                    let k_cap = k.clone();
                    Rc::new(move |a: (A, List<Lexeme>)| -> Option<(List<A>, List<Lexeme>)> {
                        match a.clone() {
                            (item, rest) => if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b","))), rest.clone()) {
                                map_option((({
                                    let item_cap = item.clone();
                                    Rc::new(move |aa: (List<A>, List<Lexeme>)| -> (List<A>, List<Lexeme>) {
                                        apfst((({
    let item_capa = item_cap.clone();
    Rc::new(move |ab: List<A>| -> List<A> {
        identity::<List<A>>(List::cons(item_capa.clone(), ab.clone()))
    })
}) as Rc<dyn Fn(List<A>) -> List<A>>), aa.clone())
                                    })
                                }) as Rc<dyn Fn((List<A>, List<Lexeme>)) -> (List<A>, List<Lexeme>)>), delimited_list((match (k_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), reader_cap.clone(), tl(rest.clone())))
                            } else {
                                Option::Some ((identity::<List<A>>(List::cons(item.clone(),
                             identity::<List<A>>(List::nil()))), rest.clone()))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((A, List<Lexeme>)) -> Option<(List<A>, List<Lexeme>)>>)
            )
        }
    }
}

pub fn read_if_let
    (fuel: BigInt, tab: Symtab,
      rhs: Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<((Pat, Expr), List<Lexeme>)> {
    match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"="))), ts.clone()) {
        (lhs, tail) => bind(
            read_pattern(fuel.clone(), tab.clone(), lhs.clone()),
            (({
                let rhs_cap = rhs.clone();
                let tail_cap = tail.clone();
                Rc::new(move |p: Pat| -> Option<((Pat, Expr), List<Lexeme>)> {
                    bind(
                        after_token(ty_sym(identity::<List<u8>>(List::literal(b"="))), tail_cap.clone()),
                        (({
                            let rhs_capa = rhs_cap.clone();
                            let p_cap = p.clone();
                            Rc::new(move |value: List<Lexeme>| -> Option<((Pat, Expr), List<Lexeme>)> {
                                map_option(
                                    (({
                                        let p_capa = p_cap.clone();
Rc::new(move |a: (Expr, List<Lexeme>)| -> ((Pat, Expr), List<Lexeme>) {
    match a.clone() {
        (e, aa) => ((p_capa.clone(), e.clone()), aa.clone()),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> ((Pat, Expr), List<Lexeme>)>),
                                    (*rhs_capa)(value.clone())
                                )
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<((Pat, Expr), List<Lexeme>)>>)
                    )
                })
            }) as Rc<dyn Fn(Pat) -> Option<((Pat, Expr), List<Lexeme>)>>)
        ),
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_if_clause
    (fuel: BigInt, tab: Symtab,
      rhs: Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<((Option<Pat>, Expr), List<Lexeme>)> {
    if ty_starts(token_name(identity::<List<u8>>(List::literal(b"let"))), ts.clone()) {
        map_option(((Rc::new(move |a: ((Pat, Expr), List<Lexeme>)| -> ((Option<Pat>, Expr), List<Lexeme>) {
            apfst(((Rc::new(move |aa: (Pat, Expr)| -> (Option<Pat>, Expr) {
                apfst(((Rc::new(move |ab: Pat| -> Option<Pat> {
                    Option::Some (ab.clone())
                })) as Rc<dyn Fn(Pat) -> Option<Pat>>), aa.clone())
            })) as Rc<dyn Fn((Pat, Expr)) -> (Option<Pat>, Expr)>), a.clone())
        })) as Rc<dyn Fn(((Pat, Expr), List<Lexeme>)) -> ((Option<Pat>, Expr), List<Lexeme>)>), read_if_let(fuel.clone(), tab.clone(), rhs.clone(), tl(ts.clone())))
    } else {
        map_option(((Rc::new(move |a: (Expr, List<Lexeme>)| -> ((Option<Pat>, Expr), List<Lexeme>) {
            apfst(((Rc::new(move |aa: Expr| -> (Option<Pat>, Expr) {
                (Option::<Pat>::None, aa.clone())
            })) as Rc<dyn Fn(Expr) -> (Option<Pat>, Expr)>), a.clone())
        })) as Rc<dyn Fn((Expr, List<Lexeme>)) -> ((Option<Pat>, Expr), List<Lexeme>)>), (*rhs)(ts.clone()))
    }
}

pub fn read_if_chain
    (k: BigInt,
      clause: Rc<dyn Fn(List<Lexeme>) -> Option<((Option<Pat>, Expr), List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<(List<(Option<Pat>, Expr)>, List<Lexeme>)> {
    if k.clone() == BigInt::ZERO {
        Option::<(List<(Option<Pat>, Expr)>, List<Lexeme>)>::None
    } else {
        bind(
            (*clause)(ts.clone()),
            (({
                let clause_cap = clause.clone();
                let k_cap = k.clone();
                Rc::new(move |a: ((Option<Pat>, Expr), List<Lexeme>)| -> Option<(List<(Option<Pat>, Expr)>, List<Lexeme>)> {
                    match a.clone() {
                        (c, rest) => if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"&&"))), rest.clone()) {
                            map_option((({
                                let c_cap = c.clone();
                                Rc::new(move |aa: (List<(Option<Pat>, Expr)>, List<Lexeme>)| -> (List<(Option<Pat>, Expr)>, List<Lexeme>) {
                                    apfst((({
                                        let c_capa = c_cap.clone();
Rc::new(move |ab: List<(Option<Pat>, Expr)>| -> List<(Option<Pat>, Expr)> {
    identity::<List<(Option<Pat>, Expr)>>(List::cons(c_capa.clone(),
    ab.clone()))
})
                                    }) as Rc<dyn Fn(List<(Option<Pat>, Expr)>) -> List<(Option<Pat>, Expr)>>), aa.clone())
                                })
                            }) as Rc<dyn Fn((List<(Option<Pat>, Expr)>, List<Lexeme>)) -> (List<(Option<Pat>, Expr)>, List<Lexeme>)>), read_if_chain((match (k_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), clause_cap.clone(), tl(rest.clone())))
                        } else {
                            Option::Some ((identity::<List<(Option<Pat>, Expr)>>(List::cons(c.clone(),
   identity::<List<(Option<Pat>, Expr)>>(List::nil()))), rest.clone()))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn(((Option<Pat>, Expr), List<Lexeme>)) -> Option<(List<(Option<Pat>, Expr)>, List<Lexeme>)>>)
        )
    }
}

pub fn read_if_condition
    (fuel: BigInt, tab: Symtab,
      condition: Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>,
      clause_value: Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<(Rc<dyn Fn(Blk,
      Option<Expr>) -> Ekind>, List<Lexeme>)> {
    let single = if ty_starts(token_name(identity::<List<u8>>(List::literal(b"let"))), ts.clone()) {
        map_option(
            ((Rc::new(move |a: ((Pat, Expr), List<Lexeme>)| -> (Rc<dyn Fn(Blk,
                                   Option<Expr>) -> Ekind>, List<Lexeme>) {
                match a.clone() {
                    (aa, b) => (*(match aa.clone() {
                        (p, e) => (({
                            let e_cap = e.clone();
                            let p_cap = p.clone();
                            Rc::new(move |ab: List<Lexeme>| -> (Rc<dyn Fn(Blk,
                                   Option<Expr>) -> Ekind>, List<Lexeme>) {
                                ((({
                                    let e_capa = e_cap.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |ac: Blk, ba: Option<Expr>| -> Ekind {
                                        Ekind::EIfLet (p_capa.clone(), Box::new(e_capa.clone()), Box::new(ac.clone()), Box::new(ba.clone()))
                                    })
                                }) as Rc<dyn Fn(Blk,
         Option<Expr>) -> Ekind>), ab.clone())
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> (Rc<dyn Fn(Blk,
                             Option<Expr>) -> Ekind>, List<Lexeme>)>),
                        _ => panic!("non-exhaustive match")
                    }))(b.clone()),
                    _ => panic!("non-exhaustive match")
                }
            })) as Rc<dyn Fn(((Pat, Expr), List<Lexeme>)) -> (Rc<dyn Fn(Blk,
                                 Option<Expr>) -> Ekind>, List<Lexeme>)>),
            read_if_let(fuel.clone(), tab.clone(), condition.clone(), tl(ts.clone()))
        )
    } else {
        map_option(((Rc::new(move |a: (Expr, List<Lexeme>)| -> (Rc<dyn Fn(Blk,
                                   Option<Expr>) -> Ekind>, List<Lexeme>) {
            apfst(((Rc::new(move |boundary_arg: Expr| {
                (({
                    let boundary_arg_cap = boundary_arg.clone();
                    Rc::new(move |boundary_arh: Blk, boundary_ari: Option<Expr>| -> Ekind {
                        Ekind::EIf (Box::new(boundary_arg_cap.clone()), Box::new(boundary_arh.clone()), Box::new(boundary_ari.clone()))
                    })
                }) as Rc<dyn Fn(Blk, Option<Expr>) -> Ekind>)
            })) as Rc<dyn Fn(Expr) -> Rc<dyn Fn(Blk,
         Option<Expr>) -> Ekind>>), a.clone())
        })) as Rc<dyn Fn((Expr, List<Lexeme>)) -> (Rc<dyn Fn(Blk,
                      Option<Expr>) -> Ekind>, List<Lexeme>)>), (*condition)(ts.clone()))
    };
    if list_ex(((Rc::new(move |a: Lexeme| -> bool {
        <Lexeme as Equal>::equal(token_name(identity::<List<u8>>(List::literal(b"let"))), a.clone())
    })) as Rc<dyn Fn(Lexeme) -> bool>), ts.clone()) {
        match read_if_chain(suc(size_list(ts.clone())), (({
            let clause_value_cap = clause_value.clone();
            let tab_cap = tab.clone();
            let fuel_cap = fuel.clone();
            Rc::new(move |a: List<Lexeme>| -> Option<((Option<Pat>, Expr), List<Lexeme>)> {
                read_if_clause(fuel_cap.clone(), tab_cap.clone(), clause_value_cap.clone(), a.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<((Option<Pat>, Expr), List<Lexeme>)>>), ts.clone()) {
            Option::<(List<(Option<Pat>, Expr)>, List<Lexeme>)>::None => single.clone(),
            Option::Some ((cs, rest)) => if <BigInt as One>::one() <
      size_list(cs.clone()) &&
            list_ex(
                ((Rc::new(move |a: (Option<Pat>, Expr)| -> bool {
                    match a.clone() {
                        (p, _) => ! is_none(p.clone()),
                        _ => panic!("non-exhaustive match")
                    }
                })) as Rc<dyn Fn((Option<Pat>, Expr)) -> bool>),
                cs.clone()
            ) {
                Option::Some (((({
                    let cs_cap = cs.clone();
                    Rc::new(move |a: Blk, b: Option<Expr>| -> Ekind {
                        Ekind::EIfLetChain (Box::new(cs_cap.clone()), Box::new(a.clone()), Box::new(b.clone()))
                    })
                }) as Rc<dyn Fn(Blk, Option<Expr>) -> Ekind>), rest.clone()))
            } else {
                single.clone()
            },
            _ => panic!("non-exhaustive match")
        }
    } else {
        single.clone()
    }
}

pub fn read_trait_call
    (fuel: BigInt, tab: Symtab,
      args: Rc<dyn Fn(List<Lexeme>) -> Option<(List<Expr>, List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<(Expr, List<Lexeme>)> {
    bind(
        ty_open_angles(ts.clone()),
        (({
            let args_cap = args.clone();
            let tab_cap = tab.clone();
            let fuel_cap = fuel.clone();
            Rc::new(move |a: (List<Lexeme>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                match a.clone() {
                    (head, after) => match crate::Bytes::uncons(ty_parts(token_name(identity::<List<u8>>(List::literal(b"as"))), head.clone())) {
                        Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => Option::<(Expr, List<Lexeme>)>::None,
                        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
                            Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => Option::<(Expr, List<Lexeme>)>::None,
                            Option::Some ((ya, ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                                Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => bind(
                                    whole((({
                                        let tab_capa = tab_cap.clone();
let fuel_capa = fuel_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
    read_type(fuel_capa.clone(), tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), y.clone()),
                                    (({
                                        let args_capa = args_cap.clone();
let fuel_capa = fuel_cap.clone();
let after_cap = after.clone();
let ya_cap = ya.clone();
let tab_capa = tab_cap.clone();
Rc::new(move |target: Ty| -> Option<(Expr, List<Lexeme>)> {
    bind(
        whole((({
            let tab_capb = tab_capa.clone();
            Rc::new(move |aa: List<Lexeme>| -> Option<(List<u64>, List<Lexeme>)> {
                read_path(tab_capb.clone(), aa.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(List<u64>, List<Lexeme>)>>), ya_cap.clone()),
        (({
            let args_capb = args_capa.clone();
            let target_cap = target.clone();
            let fuel_capb = fuel_capa.clone();
            let tab_capb = tab_capa.clone();
            let after_capa = after_cap.clone();
            Rc::new(move |traita: List<u64>| -> Option<(Expr, List<Lexeme>)> {
                bind(
                    after_token(ty_sym(identity::<List<u8>>(List::literal(b"::"))), after_capa.clone()),
                    (({
                        let args_capc = args_capb.clone();
                        let target_capa = target_cap.clone();
                        let trait_cap = traita.clone();
                        let fuel_capc = fuel_capb.clone();
                        let tab_capc = tab_capb.clone();
                        Rc::new(move |tail: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                            bind(
                                take_name(tab_capc.clone(), tail.clone()),
                                (({
                                    let args_capd = args_capc.clone();
                                    let target_capb = target_capa.clone();
                                    let trait_capa = trait_cap.clone();
                                    let tab_capd = tab_capc.clone();
                                    let fuel_capd = fuel_capc.clone();
                                    Rc::new(move |aa: (u64, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                                        match aa.clone() {
    (name, rest) => bind(
        generic_args(fuel_capd.clone(), tab_capd.clone(), rest.clone()),
        (({
            let args_cape = args_capd.clone();
            let name_cap = name.clone();
            let target_capc = target_capb.clone();
            let trait_capb = trait_capa.clone();
            Rc::new(move |ab: (List<Ty>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                match ab.clone() {
                    (tys, xs) => match crate::Bytes::uncons(xs.clone()) {
                        Option::<(Lexeme, List<Lexeme>)>::None => Option::<(Expr, List<Lexeme>)>::None,
                        Option::Some ((Lexeme::Atom (_, _), _)) => Option::<(Expr, List<Lexeme>)>::None,
                        Option::Some ((Lexeme::Group (Delim::Round, p0), ysb)) => {
                            let body = *p0;
                            map_option(
                                (({
                                    let ys_cap = ysb.clone();
                                    let tys_cap = tys.clone();
                                    let name_capa = name_cap.clone();
                                    let target_capd = target_capc.clone();
                                    let trait_capc = trait_capb.clone();
                                    Rc::new(move |xsa: List<Expr>| -> (Expr, List<Lexeme>) {
                                        (expr_node(Ekind::ETraitCall (trait_capc.clone(), target_capd.clone(), name_capa.clone(), tys_cap.clone(), Box::new(xsa.clone()))), ys_cap.clone())
                                    })
                                }) as Rc<dyn Fn(List<Expr>) -> (Expr, List<Lexeme>)>),
                                whole(args_cape.clone(), body.clone())
                            )
                        },
                        Option::Some ((Lexeme::Group (Delim::Square, _), _)) => Option::<(Expr, List<Lexeme>)>::None,
                        Option::Some ((Lexeme::Group (Delim::Curly, _), _)) => Option::<(Expr, List<Lexeme>)>::None,
                        _ => panic!("non-exhaustive match")
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
    ),
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                            )
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>)
                )
            })
        }) as Rc<dyn Fn(List<u64>) -> Option<(Expr, List<Lexeme>)>>)
    )
})
                                    }) as Rc<dyn Fn(Ty) -> Option<(Expr, List<Lexeme>)>>)
                                ),
                                Option::Some ((_, _)) => Option::<(Expr, List<Lexeme>)>::None,
                                _ => panic!("non-exhaustive match")
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        _ => panic!("non-exhaustive match")
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
    )
}

pub fn take_block (ts: List<Lexeme>) -> Option<(List<Lexeme>, List<Lexeme>)> {
    match crate::Bytes::uncons(ts.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::<(List<Lexeme>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Atom (_, _), _)) => Option::<(List<Lexeme>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Group (Delim::Round, _), _)) => Option::<(List<Lexeme>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Group (Delim::Square, _), _)) => Option::<(List<Lexeme>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
            let body = *p0;
            Option::Some ((body.clone(), ys.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn make_path_expr (x0: Symtab, p: List<u64>, tys: List<Ty>) -> Expr {
    match (p.clone(), tys.clone()) {
        (a, b) => match crate::Bytes::uncons(a.clone()) {
            Option::<(u64, List<u64>)>::None => expr_node(Ekind::EPath (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), tys.clone())),
            Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
                Option::<(u64, List<u64>)>::None => match crate::Bytes::uncons(b.clone()) {
                    Option::<(Ty, List<Ty>)>::None => expr_node(Ekind::EVar (Ident::Raw (y.clone()))),
                    Option::Some ((_, _)) => expr_node(Ekind::EPath (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), tys.clone())),
                    _ => panic!("non-exhaustive match")
                },
                Option::Some ((_, _)) => expr_node(Ekind::EPath (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), tys.clone())),
                _ => panic!("non-exhaustive match")
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_closure_param
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<(Pat, Option<Ty>)> {
    match crate::Bytes::uncons(ty_parts(ty_sym(identity::<List<u8>>(List::literal(b":"))), ts.clone())) {
        Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => Option::<(Pat, Option<Ty>)>::None,
        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => map_option(
                ((Rc::new(move |pat: Pat| -> (Pat, Option<Ty>) {
                    (pat.clone(), Option::<Ty>::None)
                })) as Rc<dyn Fn(Pat) -> (Pat, Option<Ty>)>),
                read_pattern(fuel.clone(), tab.clone(), y.clone())
            ),
            Option::Some ((_, ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => map_option(((Rc::new(move |a: (Pat, Ty)| -> (Pat, Option<Ty>) {
                    apsnd(((Rc::new(move |aa: Ty| -> Option<Ty> {
                        Option::Some (aa.clone())
                    })) as Rc<dyn Fn(Ty) -> Option<Ty>>), a.clone())
                })) as Rc<dyn Fn((Pat, Ty)) -> (Pat, Option<Ty>)>), read_param(fuel.clone(), tab.clone(), ts.clone())),
                Option::Some ((_, _)) => Option::<(Pat, Option<Ty>)>::None,
                _ => panic!("non-exhaustive match")
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_closure_body
    (parse: Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>,
      ret: Option<Ty>, ts: List<Lexeme>) -> Option<(Expr, List<Lexeme>)> {
    match ret.clone() {
        Option::<Ty>::None => (*parse)(ts.clone()),
        Option::Some (_) => match crate::Bytes::uncons(ts.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => Option::<(Expr, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Atom (_, _), _)) => Option::<(Expr, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Group (Delim::Round, _), _)) => Option::<(Expr, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Group (Delim::Square, _), _)) => Option::<(Expr, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
                let inner = *p0;
                map_option(
                    (({
                        let ys_cap = ys.clone();
                        Rc::new(move |e: Expr| -> (Expr, List<Lexeme>) {
                            (e.clone(), ys_cap.clone())
                        })
                    }) as Rc<dyn Fn(Expr) -> (Expr, List<Lexeme>)>),
                    whole(parse.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(inner.clone())),
                            identity::<List<Lexeme>>(List::nil()))))
                )
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_closure
    (fuel: BigInt, tab: Symtab,
      parse: Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>,
      moved: bool, ts: List<Lexeme>) -> Option<(Expr, List<Lexeme>)> {
    bind(
        if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"||"))), ts.clone()) {
            Option::Some ((identity::<List<Lexeme>>(List::nil()), tl(ts.clone())))
        } else {
            if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"|"))), ts.clone()) {
                match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"|"))), tl(ts.clone())) {
                    (p, xs) => match crate::Bytes::uncons(xs.clone()) {
                        Option::<(Lexeme, List<Lexeme>)>::None => Option::<(List<Lexeme>, List<Lexeme>)>::None,
                        Option::Some ((_, ys)) => Option::Some ((p.clone(), ys.clone())),
                        _ => panic!("non-exhaustive match")
                    },
                    _ => panic!("non-exhaustive match")
                }
            } else {
                Option::<(List<Lexeme>, List<Lexeme>)>::None
            }
        },
        (({
            let moved_cap = moved.clone();
            let parse_cap = parse.clone();
            let tab_cap = tab.clone();
            let fuel_cap = fuel.clone();
            Rc::new(move |a: (List<Lexeme>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                match a.clone() {
                    (raw, tail) => bind(
                        ty_map_options((({
                            let tab_capa = tab_cap.clone();
                            let fuel_capa = fuel_cap.clone();
                            Rc::new(move |aa: List<Lexeme>| -> Option<(Pat, Option<Ty>)> {
                                read_closure_param(fuel_capa.clone(), tab_capa.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Pat, Option<Ty>)>>), ty_csv(raw.clone())),
                        (({
                            let moved_capa = moved_cap.clone();
                            let parse_capa = parse_cap.clone();
                            let tab_capa = tab_cap.clone();
                            let fuel_capa = fuel_cap.clone();
                            let tail_cap = tail.clone();
                            Rc::new(move |args: List<(Pat, Option<Ty>)>| -> Option<(Expr, List<Lexeme>)> {
                                bind(
                                    if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"->"))), tail_cap.clone()) {
                                        map_option(((Rc::new(move |aa: (Ty, List<Lexeme>)| -> (Option<Ty>, List<Lexeme>) {
    apfst(((Rc::new(move |ab: Ty| -> Option<Ty> {
        Option::Some (ab.clone())
    })) as Rc<dyn Fn(Ty) -> Option<Ty>>), aa.clone())
})) as Rc<dyn Fn((Ty, List<Lexeme>)) -> (Option<Ty>, List<Lexeme>)>), read_type(fuel_capa.clone(), tab_capa.clone(), tl(tail_cap.clone())))
                                    } else {
                                        Option::Some ((Option::<Ty>::None, tail_cap.clone()))
                                    },
                                    (({
                                        let args_cap = args.clone();
let moved_capb = moved_capa.clone();
let parse_capb = parse_capa.clone();
Rc::new(move |aa: (Option<Ty>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
    match aa.clone() {
        (ret, more) => bind(
            read_closure_body(parse_capb.clone(), ret.clone(), more.clone()),
            (({
                let ret_cap = ret.clone();
                let args_capa = args_cap.clone();
                let moved_capc = moved_capb.clone();
                Rc::new(move |ab: (Expr, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                    match ab.clone() {
                        (body, rest) => Option::Some ((expr_node(Ekind::EClosure (moved_capc.clone(), args_capa.clone(), ret_cap.clone(), Box::new(body.clone()))), rest.clone())),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
        ),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((Option<Ty>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                                )
                            })
                        }) as Rc<dyn Fn(List<(Pat, Option<Ty>)>) -> Option<(Expr, List<Lexeme>)>>)
                    ),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
    )
}

pub fn parse_panic (args: List<Lexeme>) -> Option<Ekind> {
    match crate::Bytes::uncons(args.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Ekind::EPanic (Option::<MacroStringLiteral>::None)),
        Option::Some ((Lexeme::Atom (LexKind::NameTok, _), _)) => Option::<Ekind>::None,
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, word), ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => match read_literal_text(word.clone()) {
                Option::<Lit>::None => Option::<Ekind>::None,
                Option::Some (Lit::LUnit) => Option::<Ekind>::None,
                Option::Some (Lit::LBool (_)) => Option::<Ekind>::None,
                Option::Some (Lit::LInt (_, _)) => Option::<Ekind>::None,
                Option::Some (Lit::LChar (_)) => Option::<Ekind>::None,
                Option::Some (Lit::LByte (_)) => Option::<Ekind>::None,
                Option::Some (Lit::LStr (bytes)) => Option::Some (Ekind::EPanic (Option::Some (MacroStringLiteral::MacroStringLiteral (source_bytes(word.clone()), bytes.clone())))),
                Option::Some (Lit::LByteStr (_)) => Option::<Ekind>::None,
                _ => panic!("non-exhaustive match")
            },
            Option::Some ((_, _)) => Option::<Ekind>::None,
            _ => panic!("non-exhaustive match")
        },
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => Option::<Ekind>::None,
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<Ekind>::None,
        Option::Some ((Lexeme::Group (_, _), _)) => Option::<Ekind>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn field_expr
    (tab: Symtab,
      parser: Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<((u64, Expr), List<Lexeme>)> {
    bind(
        take_name(tab.clone(), ts.clone()),
        (({
            let parser_cap = parser.clone();
            Rc::new(move |a: (u64, List<Lexeme>)| -> Option<((u64, Expr), List<Lexeme>)> {
                match a.clone() {
                    (name, rest) => if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), rest.clone()) {
                        map_option((({
                            let name_cap = name.clone();
                            Rc::new(move |aa: (Expr, List<Lexeme>)| -> ((u64, Expr), List<Lexeme>) {
                                apfst((({
                                    let name_capa = name_cap.clone();
                                    Rc::new(move |ab: Expr| -> (u64, Expr) {
                                        (name_capa.clone(), ab.clone())
                                    })
                                }) as Rc<dyn Fn(Expr) -> (u64, Expr)>), aa.clone())
                            })
                        }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> ((u64, Expr), List<Lexeme>)>), (*parser_cap)(tl(rest.clone())))
                    } else {
                        Option::Some (((name.clone(), expr_node(Ekind::EVar (Ident::Raw (name.clone())))), rest.clone()))
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<((u64, Expr), List<Lexeme>)>>)
    )
}

pub fn read_arms
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<List<Arm>> {
    if fuel.clone() == BigInt::ZERO {
        if null(ts.clone()) {
            Option::Some (identity::<List<Arm>>(List::nil()))
        } else {
            Option::<List<Arm>>::None
        }
    } else {
        if null(ts.clone()) {
            Option::Some (identity::<List<Arm>>(List::nil()))
        } else {
            match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"=>"))), ts.clone()) {
                (head, after) => bind(
                    after_token(ty_sym(identity::<List<u8>>(List::literal(b"=>"))), after.clone()),
                    (({
                        let fuel_cap = fuel.clone();
                        let tab_cap = tab.clone();
                        let ts_cap = ts.clone();
                        let head_cap = head.clone();
                        Rc::new(move |rhs: List<Lexeme>| -> Option<List<Arm>> {
                            match split_plain(token_name(identity::<List<u8>>(List::literal(b"if"))), head_cap.clone()) {
                                (lhs, guard) => bind(
                                    read_pattern(
                                        ty_fuel(ts_cap.clone()),
tab_cap.clone(),
if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"|"))), lhs.clone()) {
    tl(lhs.clone())
} else {
    lhs.clone()
}
                                    ),
                                    (({
                                        let rhs_cap = rhs.clone();
let tab_capa = tab_cap.clone();
let fuel_capa = fuel_cap.clone();
let guard_cap = guard.clone();
Rc::new(move |p: Pat| -> Option<List<Arm>> {
    bind(
        if null(guard_cap.clone()) {
            Option::Some (Option::<Expr>::None)
        } else {
            map_option(((Rc::new(move |a: Expr| -> Option<Expr> {
                Option::Some (a.clone())
            })) as Rc<dyn Fn(Expr) -> Option<Expr>>), whole((({
                let tab_capb = tab_capa.clone();
                let fuel_capb = fuel_capa.clone();
                Rc::new(move |a: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                    read_expr((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capb.clone(), true, BigInt::ZERO, a.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>), tl(guard_cap.clone())))
        },
        (({
            let p_cap = p.clone();
            let rhs_capa = rhs_cap.clone();
            let tab_capb = tab_capa.clone();
            let fuel_capb = fuel_capa.clone();
            Rc::new(move |g: Option<Expr>| -> Option<List<Arm>> {
                bind(
                    read_statement_expr((({
                        let tab_capc = tab_capb.clone();
                        let fuel_capc = fuel_capb.clone();
                        Rc::new(move |a: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                            read_prefix((match (fuel_capc.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capc.clone(), true, a.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>), (({
                        let tab_capc = tab_capb.clone();
                        let fuel_capc = fuel_capb.clone();
                        Rc::new(move |a: Expr, b: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                            read_suffix((match (fuel_capc.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capc.clone(), true, BigInt::ZERO, a.clone(), b.clone())
                        })
                    }) as Rc<dyn Fn(Expr,
                                     List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>), rhs_capa.clone()),
                    (({
                        let tab_capc = tab_capb.clone();
                        let fuel_capc = fuel_capb.clone();
                        let g_cap = g.clone();
                        let p_capa = p_cap.clone();
                        Rc::new(move |a: (Expr, List<Lexeme>)| -> Option<List<Arm>> {
                            match a.clone() {
                                (e, tail) => bind(
                                    if null(tail.clone()) {
                                        Option::Some (identity::<List<Lexeme>>(List::nil()))
                                    } else {
                                        if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b","))), tail.clone()) {
    Option::Some (tl(tail.clone()))
} else {
    if block_expression(e.clone()) {
        Option::Some (tail.clone())
    } else {
        Option::<List<Lexeme>>::None
    }
}
                                    },
                                    (({
                                        let tab_capd = tab_capc.clone();
let fuel_capd = fuel_capc.clone();
let e_cap = e.clone();
let g_capa = g_cap.clone();
let p_capb = p_capa.clone();
Rc::new(move |more: List<Lexeme>| -> Option<List<Arm>> {
    map_option((({
        let e_capa = e_cap.clone();
        let g_capb = g_capa.clone();
        let p_capc = p_capb.clone();
        Rc::new(move |aa: List<Arm>| -> List<Arm> {
            identity::<List<Arm>>(List::cons(Arm::Arm (p_capc.clone(), Box::new(g_capb.clone()), Box::new(e_capa.clone())),
                                    aa.clone()))
        })
    }) as Rc<dyn Fn(List<Arm>) -> List<Arm>>), read_arms((match (fuel_capd.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capd.clone(), more.clone()))
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<List<Arm>>>)
                                ),
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> Option<List<Arm>>>)
                )
            })
        }) as Rc<dyn Fn(Option<Expr>) -> Option<List<Arm>>>)
    )
})
                                    }) as Rc<dyn Fn(Pat) -> Option<List<Arm>>>)
                                ),
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<List<Arm>>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        }
    }
}

pub fn read_prefix
    (fuel: BigInt, tab: Symtab, records: bool,
      ts: List<Lexeme>) -> Option<(Expr, List<Lexeme>)> {
    if fuel.clone() == BigInt::ZERO {
        Option::<(Expr, List<Lexeme>)>::None
    } else {
        {
            let expression = (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                    read_expr((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), true, BigInt::ZERO, a.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>);
            let condition = (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                    read_expr((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), false, BigInt::ZERO, a.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>);
            let args = (({
                let expression_cap = expression.clone();
                Rc::new(move |body: List<Lexeme>| -> Option<List<Expr>> {
                    whole((({
                        let expression_capa = expression_cap.clone();
                        let body_cap = body.clone();
                        Rc::new(move |a: List<Lexeme>| -> Option<(List<Expr>, List<Lexeme>)> {
                            delimited_list(suc(size_list(body_cap.clone())), expression_capa.clone(), a.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(List<Expr>, List<Lexeme>)>>), body.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<List<Expr>>>);
            let block = (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: List<Lexeme>| -> Option<Blk> {
                    read_rust_block((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<Blk>>);
            let path_value = (({
                let expression_cap = expression.clone();
                let records_cap = records.clone();
                let ts_cap = ts.clone();
                let tab_cap = tab.clone();
                Rc::new(move |tokens: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                    bind(
                        read_path(tab_cap.clone(), tokens.clone()),
                        (({
                            let expression_capa = expression_cap.clone();
                            let records_capa = records_cap.clone();
                            let tab_capa = tab_cap.clone();
                            let ts_capa = ts_cap.clone();
                            Rc::new(move |a: (List<u64>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                                match a.clone() {
                                    (p, more) => bind(
                                        generic_args(ty_fuel(ts_capa.clone()), tab_capa.clone(), more.clone()),
(({
    let expression_capb = expression_capa.clone();
    let records_capb = records_capa.clone();
    let tab_capb = tab_capa.clone();
    let p_cap = p.clone();
    Rc::new(move |aa: (List<Ty>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
        match aa.clone() {
            (tys, rest) => if ! null(tys.clone()) &&
                                ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), rest.clone()) {
                map_option(
                    (({
                        let tys_cap = tys.clone();
                        let p_capa = p_cap.clone();
                        Rc::new(move |ab: (u64, List<Lexeme>)| -> (Expr, List<Lexeme>) {
                            match ab.clone() {
                                (n, ac) => (expr_node(Ekind::EAssocPath (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), tys_cap.clone(), n.clone())), ac.clone()),
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((u64, List<Lexeme>)) -> (Expr, List<Lexeme>)>),
                    take_name(tab_capb.clone(), tl(rest.clone()))
                )
            } else {
                match crate::Bytes::uncons(rest.clone()) {
                    Option::<(Lexeme, List<Lexeme>)>::None => Option::Some ((make_path_expr(tab_capb.clone(), p_cap.clone(), tys.clone()), rest.clone())),
                    Option::Some ((Lexeme::Atom (_, _), _)) => Option::Some ((make_path_expr(tab_capb.clone(), p_cap.clone(), tys.clone()), rest.clone())),
                    Option::Some ((Lexeme::Group (Delim::Round, _), _)) => Option::Some ((make_path_expr(tab_capb.clone(), p_cap.clone(), tys.clone()), rest.clone())),
                    Option::Some ((Lexeme::Group (Delim::Square, _), _)) => Option::Some ((make_path_expr(tab_capb.clone(), p_cap.clone(), tys.clone()), rest.clone())),
                    Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
                        let fields = *p0;
                        if records_capb.clone() {
                            map_option(
                                (({
                                    let ys_cap = ys.clone();
                                    let tys_cap = tys.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |fs: List<(u64, Expr)>| -> (Expr, List<Lexeme>) {
                                        (expr_node(Ekind::EStruct (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), tys_cap.clone(), Box::new(fs.clone()))), ys_cap.clone())
                                    })
                                }) as Rc<dyn Fn(List<(u64, Expr)>) -> (Expr, List<Lexeme>)>),
                                whole((({
                                    let expression_capc = expression_capb.clone();
                                    let tab_capc = tab_capb.clone();
                                    let fields_cap = fields.clone();
                                    Rc::new(move |ab: List<Lexeme>| -> Option<(List<(u64, Expr)>, List<Lexeme>)> {
                                        delimited_list(suc(size_list(fields_cap.clone())), (({
    let expression_capd = expression_capc.clone();
    let tab_capd = tab_capc.clone();
    Rc::new(move |ac: List<Lexeme>| -> Option<((u64, Expr), List<Lexeme>)> {
        field_expr(tab_capd.clone(), expression_capd.clone(), ac.clone())
    })
}) as Rc<dyn Fn(List<Lexeme>) -> Option<((u64, Expr), List<Lexeme>)>>), ab.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(List<(u64, Expr)>, List<Lexeme>)>>), fields.clone())
                            )
                        } else {
                            Option::Some ((make_path_expr(tab_capb.clone(), p_cap.clone(), tys.clone()), rest.clone()))
                        }
                    },
                    _ => panic!("non-exhaustive match")
                }
            },
            _ => panic!("non-exhaustive match")
        }
    })
}) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                                    ),
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((List<u64>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                    )
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>);
            match crate::Bytes::uncons(ts.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => Option::<(Expr, List<Lexeme>)>::None,
                Option::Some ((y, ys)) => match read_lit(y.clone()) {
                    Option::<Lit>::None => match y.clone() {
                        Lexeme::Atom (LexKind::NameTok, s) => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"if"))) {
                            bind(
                                read_if_condition(ty_fuel(ts.clone()), tab.clone(), condition.clone(), (({
                                    let tab_cap = tab.clone();
                                    let fuel_cap = fuel.clone();
                                    Rc::new(move |a: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                                        read_expr((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), false, suc(snd(write_operator(Bop::OpAnd))), a.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>), ys.clone()),
                                (({
                                    let tab_cap = tab.clone();
                                    let fuel_cap = fuel.clone();
                                    let block_cap = block.clone();
                                    Rc::new(move |a: (Rc<dyn Fn(Blk,
                         Option<Expr>) -> Ekind>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                                        match a.clone() {
    (branch, more) => bind(
        take_block(more.clone()),
        (({
            let branch_cap = branch.clone();
            let tab_capa = tab_cap.clone();
            let fuel_capa = fuel_cap.clone();
            let block_capa = block_cap.clone();
            Rc::new(move |aa: (List<Lexeme>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                match aa.clone() {
                    (body, after) => bind(
                        (*block_capa)(body.clone()),
                        (({
                            let branch_capa = branch_cap.clone();
                            let after_cap = after.clone();
                            let tab_capb = tab_capa.clone();
                            let fuel_capb = fuel_capa.clone();
                            Rc::new(move |yes: Blk| -> Option<(Expr, List<Lexeme>)> {
                                bind(
                                    read_if_else((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capb.clone(), after_cap.clone()),
                                    (({
                                        let yes_cap = yes.clone();
let branch_capb = branch_capa.clone();
Rc::new(move |ab: (Option<Expr>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
    match ab.clone() {
        (alt, enda) => Option::Some ((expr_node((*branch_capb)(yes_cap.clone(), alt.clone())), enda.clone())),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((Option<Expr>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                                )
                            })
                        }) as Rc<dyn Fn(Blk) -> Option<(Expr, List<Lexeme>)>>)
                    ),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
    ),
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((Rc<dyn Fn(Blk,
                    Option<Expr>) -> Ekind>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                            )
                        } else {
                            if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"match"))) {
                                bind(
                                    (*condition)(ys.clone()),
                                    (({
                                        let tab_cap = tab.clone();
let fuel_cap = fuel.clone();
Rc::new(move |a: (Expr, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
    match a.clone() {
        (e, more) => bind(
            take_block(more.clone()),
            (({
                let e_cap = e.clone();
                let tab_capa = tab_cap.clone();
                let fuel_capa = fuel_cap.clone();
                Rc::new(move |aa: (List<Lexeme>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                    match aa.clone() {
                        (body, after) => bind(
                            read_arms((match (fuel_capa.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capa.clone(), body.clone()),
                            (({
                                let after_cap = after.clone();
                                let e_capa = e_cap.clone();
                                Rc::new(move |arms: List<Arm>| -> Option<(Expr, List<Lexeme>)> {
                                    Option::Some ((expr_node(Ekind::EMatch (Box::new(e_capa.clone()), Box::new(arms.clone()))), after_cap.clone()))
                                })
                            }) as Rc<dyn Fn(List<Arm>) -> Option<(Expr, List<Lexeme>)>>)
                        ),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
        ),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                                )
                            } else {
                                if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"while"))) {
                                    bind(
                                        (*condition)(ys.clone()),
(({
    let block_cap = block.clone();
    Rc::new(move |a: (Expr, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
        match a.clone() {
            (c, more) => bind(
                take_block(more.clone()),
                (({
                    let c_cap = c.clone();
                    let block_capa = block_cap.clone();
                    Rc::new(move |aa: (List<Lexeme>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                        match aa.clone() {
                            (body, after) => bind(
                                (*block_capa)(body.clone()),
                                (({
                                    let after_cap = after.clone();
                                    let c_capa = c_cap.clone();
                                    Rc::new(move |b: Blk| -> Option<(Expr, List<Lexeme>)> {
                                        Option::Some ((expr_node(Ekind::EWhile (Box::new(c_capa.clone()), Box::new(b.clone()))), after_cap.clone()))
                                    })
                                }) as Rc<dyn Fn(Blk) -> Option<(Expr, List<Lexeme>)>>)
                            ),
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    })
}) as Rc<dyn Fn((Expr, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                                    )
                                } else {
                                    if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"loop"))) {
                                        bind(
    take_block(ys.clone()),
    (({
        let block_cap = block.clone();
        Rc::new(move |a: (List<Lexeme>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
            match a.clone() {
                (body, after) => bind(
                    (*block_cap)(body.clone()),
                    (({
                        let after_cap = after.clone();
                        Rc::new(move |b: Blk| -> Option<(Expr, List<Lexeme>)> {
                            Option::Some ((expr_node(Ekind::ELoop (Box::new(b.clone()))), after_cap.clone()))
                        })
                    }) as Rc<dyn Fn(Blk) -> Option<(Expr, List<Lexeme>)>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        })
    }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
)
                                    } else {
                                        if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"move"))) {
    read_closure(ty_fuel(ts.clone()), tab.clone(), expression.clone(), true, ys.clone())
} else {
    if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"panic"))) &&
         ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"!"))), ys.clone()) {
        match crate::Bytes::uncons(tl(ys.clone())) {
            Option::<(Lexeme, List<Lexeme>)>::None => Option::<(Expr, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Atom (_, _), _)) => Option::<(Expr, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
                let inner = *p0;
                map_option(
                    (({
                        let ys_cap = ysa.clone();
                        Rc::new(move |k: Ekind| -> (Expr, List<Lexeme>) {
                            (expr_node(k.clone()), ys_cap.clone())
                        })
                    }) as Rc<dyn Fn(Ekind) -> (Expr, List<Lexeme>)>),
                    parse_panic(inner.clone())
                )
            },
            Option::Some ((Lexeme::Group (Delim::Square, _), _)) => Option::<(Expr, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Group (Delim::Curly, _), _)) => Option::<(Expr, List<Lexeme>)>::None,
            _ => panic!("non-exhaustive match")
        }
    } else {
        (*path_value)(ts.clone())
    }
}
                                    }
                                }
                            }
                        },
                        Lexeme::Atom (LexKind::LiteralTok, _) => Option::<(Expr, List<Lexeme>)>::None,
                        Lexeme::Atom (LexKind::PunctTok, s) => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"|"))) ||
                            crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"||"))) {
                            read_closure(ty_fuel(ts.clone()), tab.clone(), expression.clone(), false, ts.clone())
                        } else {
                            if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"<"))) ||
                                 crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"<<"))) {
                                read_trait_call(ty_fuel(ts.clone()), tab.clone(), (({
                                    let expression_cap = expression.clone();
                                    let ts_cap = ts.clone();
                                    Rc::new(move |a: List<Lexeme>| -> Option<(List<Expr>, List<Lexeme>)> {
                                        delimited_list(ty_fuel(ts_cap.clone()), expression_cap.clone(), a.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(List<Expr>, List<Lexeme>)>>), ts.clone())
                            } else {
                                match map_of(identity::<List<(List<u8>, Uop)>>(List::cons((identity::<List<u8>>(List::literal(b"-")), Uop::OpNeg),
 identity::<List<(List<u8>, Uop)>>(List::cons((identity::<List<u8>>(List::literal(b"!")), Uop::OpNot),
                                     identity::<List<(List<u8>, Uop)>>(List::cons((identity::<List<u8>>(List::literal(b"*")), Uop::OpDeref),
                                 identity::<List<(List<u8>, Uop)>>(List::nil()))))))), s.clone()) {
                                    Option::<Uop>::None => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"&"))) {
                                        match take_mut(ys.clone()) {
    (m, more) => map_option((({
        let m_cap = m.clone();
        Rc::new(move |a: (Expr, List<Lexeme>)| -> (Expr, List<Lexeme>) {
            apfst((({
                let m_capa = m_cap.clone();
                Rc::new(move |aa: Expr| -> Expr {
                    (*comp(((Rc::new(move |ab: Ekind| -> Expr {
                        expr_node(ab.clone())
                    })) as Rc<dyn Fn(Ekind) -> Expr>), (({
                        let m_capb = m_capa.clone();
                        Rc::new(move |ab: Expr| -> Ekind {
                            Ekind::EBorrow (m_capb.clone(), Box::new(ab.clone()))
                        })
                    }) as Rc<dyn Fn(Expr) -> Ekind>)))(aa.clone())
                })
            }) as Rc<dyn Fn(Expr) -> Expr>), a.clone())
        })
    }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> (Expr, List<Lexeme>)>), read_expr((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), records.clone(), unary_precedence(), more.clone())),
    _ => panic!("non-exhaustive match")
}
                                    } else {
                                        if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"::"))) {
    (*path_value)(ts.clone())
} else {
    Option::<(Expr, List<Lexeme>)>::None
}
                                    },
                                    Option::Some (u) => map_option((({
                                        let u_cap = u.clone();
Rc::new(move |a: (Expr, List<Lexeme>)| -> (Expr, List<Lexeme>) {
    apfst((({
        let u_capa = u_cap.clone();
        Rc::new(move |aa: Expr| -> Expr {
            (*comp(((Rc::new(move |ab: Ekind| -> Expr {
                expr_node(ab.clone())
            })) as Rc<dyn Fn(Ekind) -> Expr>), (({
                let u_capb = u_capa.clone();
                Rc::new(move |ab: Expr| -> Ekind {
                    Ekind::EUnOp (u_capb.clone(), Box::new(ab.clone()))
                })
            }) as Rc<dyn Fn(Expr) -> Ekind>)))(aa.clone())
        })
    }) as Rc<dyn Fn(Expr) -> Expr>), a.clone())
})
                                    }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> (Expr, List<Lexeme>)>), read_expr((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), records.clone(), unary_precedence(), ys.clone())),
                                    _ => panic!("non-exhaustive match")
                                }
                            }
                        },
                        Lexeme::Atom (LexKind::CommentTok, _) => Option::<(Expr, List<Lexeme>)>::None,
                        Lexeme::Group (Delim::Round, p0) => {
                            let inner = *p0;
                            bind(
                                (*args)(inner.clone()),
                                (({
                                    let ys_cap = ys.clone();
                                    let inner_cap = inner.clone();
                                    Rc::new(move |es: List<Expr>| -> Option<(Expr, List<Lexeme>)> {
                                        {
    let tuple = ! null(inner_cap.clone()) &&
                  <Lexeme as Equal>::equal(last(inner_cap.clone()), ty_sym(identity::<List<u8>>(List::literal(b","))));
    match crate::Bytes::uncons(es.clone()) {
        Option::<(Expr, List<Expr>)>::None => Option::Some ((expr_node(Ekind::ETuple (Box::new(es.clone()))), ys_cap.clone())),
        Option::Some ((ya, ysa)) => match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Expr, List<Expr>)>::None => Option::Some ((
                if tuple.clone() {
                    expr_node(Ekind::ETuple (Box::new(identity::<List<Expr>>(List::cons(ya.clone(),
                                       identity::<List<Expr>>(List::nil()))))))
                } else {
                    ya.clone()
                },
                ys_cap.clone()
            )),
            Option::Some ((_, _)) => Option::Some ((expr_node(Ekind::ETuple (Box::new(es.clone()))), ys_cap.clone())),
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}
                                    })
                                }) as Rc<dyn Fn(List<Expr>) -> Option<(Expr, List<Lexeme>)>>)
                            )
                        },
                        Lexeme::Group (Delim::Square, p0) => {
                            let inner = *p0;
                            map_option(
                                (({
                                    let ys_cap = ys.clone();
                                    Rc::new(move |es: List<Expr>| -> (Expr, List<Lexeme>) {
                                        (expr_node(Ekind::EArray (Box::new(es.clone()))), ys_cap.clone())
                                    })
                                }) as Rc<dyn Fn(List<Expr>) -> (Expr, List<Lexeme>)>),
                                (*args)(inner.clone())
                            )
                        },
                        Lexeme::Group (Delim::Curly, p0) => {
                            let inner = *p0;
                            map_option(
                                (({
                                    let ys_cap = ys.clone();
                                    Rc::new(move |b: Blk| -> (Expr, List<Lexeme>) {
                                        (expr_node(Ekind::EBlock (Box::new(b.clone()))), ys_cap.clone())
                                    })
                                }) as Rc<dyn Fn(Blk) -> (Expr, List<Lexeme>)>),
                                (*block)(inner.clone())
                            )
                        },
                        _ => panic!("non-exhaustive match")
                    },
                    Option::Some (l) => Option::Some ((expr_node(Ekind::ELit (l.clone())), ys.clone())),
                    _ => panic!("non-exhaustive match")
                },
                _ => panic!("non-exhaustive match")
            }
        }
    }
}

pub fn read_expr
    (fuel: BigInt, tab: Symtab, records: bool, context_prec: BigInt,
      ts: List<Lexeme>) -> Option<(Expr, List<Lexeme>)> {
    if fuel.clone() == BigInt::ZERO {
        Option::<(Expr, List<Lexeme>)>::None
    } else {
        bind(
            read_prefix((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), records.clone(), ts.clone()),
            (({
                let context_prec_cap = context_prec.clone();
                let records_cap = records.clone();
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: (Expr, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                    match a.clone() {
                        (aa, b) => read_suffix((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), records_cap.clone(), context_prec_cap.clone(), aa.clone(), b.clone()),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
        )
    }
}

pub fn read_suffix
    (fuel: BigInt, tab: Symtab, records: bool, context_prec: BigInt, lhs: Expr,
      ts: List<Lexeme>) -> Option<(Expr, List<Lexeme>)> {
    if fuel.clone() == BigInt::ZERO {
        Option::Some ((lhs.clone(), ts.clone()))
    } else {
        {
            let next = (({
                let context_prec_cap = context_prec.clone();
                let records_cap = records.clone();
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: Expr, b: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                    read_suffix((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), records_cap.clone(), context_prec_cap.clone(), a.clone(), b.clone())
                })
            }) as Rc<dyn Fn(Expr,
                             List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>);
            let args = (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |body: List<Lexeme>| -> Option<List<Expr>> {
                    whole((({
                        let tab_capa = tab_cap.clone();
                        let fuel_capa = fuel_cap.clone();
                        let body_cap = body.clone();
                        Rc::new(move |a: List<Lexeme>| -> Option<(List<Expr>, List<Lexeme>)> {
                            delimited_list(suc(size_list(body_cap.clone())), (({
                                let tab_capb = tab_capa.clone();
                                let fuel_capb = fuel_capa.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                                    read_expr((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capb.clone(), true, BigInt::ZERO, aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>), a.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(List<Expr>, List<Lexeme>)>>), body.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<List<Expr>>>);
            match crate::Bytes::uncons(ts.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => Option::Some ((lhs.clone(), ts.clone())),
                Option::Some ((Lexeme::Atom (LexKind::NameTok, s), ys)) => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"as"))) &&
context_prec.clone() <= cast_precedence() {
                    bind(
                        read_type(ty_fuel(ts.clone()), tab.clone(), ys.clone()),
                        (({
                            let lhs_cap = lhs.clone();
                            let next_cap = next.clone();
                            Rc::new(move |a: (Ty, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                                match a.clone() {
                                    (t, aa) => (*next_cap)(expr_node(Ekind::ECast (Box::new(lhs_cap.clone()), t.clone())), aa.clone()),
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((Ty, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                    )
                } else {
                    Option::Some ((lhs.clone(), ts.clone()))
                },
                Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::Some ((lhs.clone(), ts.clone())),
                Option::Some ((Lexeme::Atom (LexKind::PunctTok, s), ys)) => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"."))) &&
 context_prec.clone() <= postfix_precedence() {
                    match crate::Bytes::uncons(ys.clone()) {
                        Option::<(Lexeme, List<Lexeme>)>::None => Option::<(Expr, List<Lexeme>)>::None,
                        Option::Some ((y, ysa)) => match member_of(tab.clone(), y.clone()) {
                            Option::<Member>::None => Option::<(Expr, List<Lexeme>)>::None,
                            Option::Some (Member::NamedField (m)) => bind(
                                generic_args(ty_fuel(ts.clone()), tab.clone(), ysa.clone()),
                                (({
                                    let args_cap = args.clone();
                                    let m_cap = m.clone();
                                    let lhs_cap = lhs.clone();
                                    let next_cap = next.clone();
                                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                                        match a.clone() {
    (tys, after) => match crate::Bytes::uncons(after.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => if null(tys.clone()) {
            (*next_cap)(expr_node(Ekind::EField (Box::new(lhs_cap.clone()), Member::NamedField (m_cap.clone()))), after.clone())
        } else {
            Option::<(Expr, List<Lexeme>)>::None
        },
        Option::Some ((Lexeme::Atom (_, _), _)) => if null(tys.clone()) {
            (*next_cap)(expr_node(Ekind::EField (Box::new(lhs_cap.clone()), Member::NamedField (m_cap.clone()))), after.clone())
        } else {
            Option::<(Expr, List<Lexeme>)>::None
        },
        Option::Some ((Lexeme::Group (Delim::Round, p0), ysb)) => {
            let body = *p0;
            bind(
                (*args_cap)(body.clone()),
                (({
                    let ys_cap = ysb.clone();
                    let tys_cap = tys.clone();
                    let m_capa = m_cap.clone();
                    let lhs_capa = lhs_cap.clone();
                    let next_capa = next_cap.clone();
                    Rc::new(move |values: List<Expr>| -> Option<(Expr, List<Lexeme>)> {
                        (*next_capa)(expr_node(Ekind::EMethod (Box::new(lhs_capa.clone()), m_capa.clone(), tys_cap.clone(), Box::new(values.clone()), Option::<List<u64>>::None)), ys_cap.clone())
                    })
                }) as Rc<dyn Fn(List<Expr>) -> Option<(Expr, List<Lexeme>)>>)
            )
        },
        Option::Some ((Lexeme::Group (Delim::Square, _), _)) => if null(tys.clone()) {
            (*next_cap)(expr_node(Ekind::EField (Box::new(lhs_cap.clone()), Member::NamedField (m_cap.clone()))), after.clone())
        } else {
            Option::<(Expr, List<Lexeme>)>::None
        },
        Option::Some ((Lexeme::Group (Delim::Curly, _), _)) => if null(tys.clone()) {
            (*next_cap)(expr_node(Ekind::EField (Box::new(lhs_cap.clone()), Member::NamedField (m_cap.clone()))), after.clone())
        } else {
            Option::<(Expr, List<Lexeme>)>::None
        },
        _ => panic!("non-exhaustive match")
    },
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                            ),
                            Option::Some (Member::TupleIdx (idx)) => if tuple_index_receiver(lhs.clone()) {
                                (*next)(expr_node(Ekind::EField (Box::new(lhs.clone()), Member::TupleIdx (idx.clone()))), ysa.clone())
                            } else {
                                Option::<(Expr, List<Lexeme>)>::None
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        _ => panic!("non-exhaustive match")
                    }
                } else {
                    if context_prec.clone() <= <BigInt as One>::one() &&
                         member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"=")),
                     identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"+=")),
          identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"-=")),
                                       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"*=")),
                            identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"/=")),
                 identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"%=")),
      identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"&=")),
                                   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"|=")),
                        identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"^=")),
             identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"<<=")),
  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b">>=")),
                               identity::<List<List<u8>>>(List::nil()))))))))))))))))))))))), s.clone()) {
                        bind(
                            read_expr((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), records.clone(), <BigInt as One>::one(), ys.clone()),
                            (({
                                let lhs_cap = lhs.clone();
                                let next_cap = next.clone();
                                let s_cap = s.clone();
                                Rc::new(move |a: (Expr, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
                                    match a.clone() {
                                        (rhs, after) => if crate::Bytes::text_equal(s_cap.clone(), identity::<List<u8>>(List::literal(b"="))) {
    (*next_cap)(expr_node(Ekind::EAssign (Box::new(lhs_cap.clone()), Box::new(rhs.clone()))), after.clone())
} else {
    match read_operator(butlast(s_cap.clone())) {
        Option::<(Bop, BigInt)>::None => Option::<(Expr, List<Lexeme>)>::None,
        Option::Some ((b, _)) => (*next_cap)(expr_node(Ekind::EAssignOp (b.clone(), Box::new(lhs_cap.clone()), Box::new(rhs.clone()))), after.clone()),
        _ => panic!("non-exhaustive match")
    }
},
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                        )
                    } else {
                        match read_operator(s.clone()) {
                            Option::<(Bop, BigInt)>::None => Option::Some ((lhs.clone(), ts.clone())),
                            Option::Some ((b, p)) => if context_prec.clone() <=
                  p.clone() {
                                bind(
                                    read_expr((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), records.clone(), suc(p.clone()), ys.clone()),
                                    (({
                                        let lhs_cap = lhs.clone();
let b_cap = b.clone();
let next_cap = next.clone();
Rc::new(move |a: (Expr, List<Lexeme>)| -> Option<(Expr, List<Lexeme>)> {
    match a.clone() {
        (rhs, aa) => (*next_cap)(expr_node(Ekind::EBinOp (b_cap.clone(), Box::new(lhs_cap.clone()), Box::new(rhs.clone()))), aa.clone()),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((Expr, List<Lexeme>)) -> Option<(Expr, List<Lexeme>)>>)
                                )
                            } else {
                                Option::Some ((lhs.clone(), ts.clone()))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    }
                },
                Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::Some ((lhs.clone(), ts.clone())),
                Option::Some ((Lexeme::Group (Delim::Round, p0), ys)) => {
                    let body = *p0;
                    if context_prec.clone() <= postfix_precedence() {
                        bind(
                            (*args)(body.clone()),
                            (({
                                let ys_cap = ys.clone();
                                let lhs_cap = lhs.clone();
                                let tab_cap = tab.clone();
                                let next_cap = next.clone();
                                Rc::new(move |values: List<Expr>| -> Option<(Expr, List<Lexeme>)> {
                                    (*next_cap)(expr_node(call_node(tab_cap.clone(), lhs_cap.clone(), values.clone())), ys_cap.clone())
                                })
                            }) as Rc<dyn Fn(List<Expr>) -> Option<(Expr, List<Lexeme>)>>)
                        )
                    } else {
                        Option::Some ((lhs.clone(), ts.clone()))
                    }
                },
                Option::Some ((Lexeme::Group (Delim::Square, p0), ys)) => {
                    let body = *p0;
                    if context_prec.clone() <= postfix_precedence() {
                        bind(
                            whole((({
                                let tab_cap = tab.clone();
                                let fuel_cap = fuel.clone();
                                Rc::new(move |a: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                                    read_expr((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), true, BigInt::ZERO, a.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>), body.clone()),
                            (({
                                let ys_cap = ys.clone();
                                let lhs_cap = lhs.clone();
                                let next_cap = next.clone();
                                Rc::new(move |e: Expr| -> Option<(Expr, List<Lexeme>)> {
                                    (*next_cap)(expr_node(Ekind::EIndex (Box::new(lhs_cap.clone()), Box::new(e.clone()))), ys_cap.clone())
                                })
                            }) as Rc<dyn Fn(Expr) -> Option<(Expr, List<Lexeme>)>>)
                        )
                    } else {
                        Option::Some ((lhs.clone(), ts.clone()))
                    }
                },
                Option::Some ((Lexeme::Group (Delim::Curly, _), _)) => Option::Some ((lhs.clone(), ts.clone())),
                _ => panic!("non-exhaustive match")
            }
        }
    }
}

pub fn read_rust_block
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<Blk> {
    if fuel.clone() == BigInt::ZERO {
        if null(ts.clone()) {
            Option::Some (Blk::Body (Box::new(identity::<List<Stmt>>(List::nil())), Box::new(Option::<Expr>::None)))
        } else {
            Option::<Blk>::None
        }
    } else {
        {
            let add = ((Rc::new(move |s: Stmt, eta_arg: Option<Blk>| -> Option<Blk> {
                map_option(
                    (({
                        let s_cap = s.clone();
                        Rc::new(move |a: Blk| -> Blk {
                            match a.clone() {
                                Blk::Body (p0, p1) => {
                                    let ss = *p0;
                                    let aa = *p1;
                                    Blk::Body (Box::new(identity::<List<Stmt>>(List::cons(s_cap.clone(),
 ss.clone()))), Box::new(aa.clone()))
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn(Blk) -> Blk>),
                    eta_arg.clone()
                )
            })) as Rc<dyn Fn(Stmt, Option<Blk>) -> Option<Blk>>);
            let parse = (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
                    read_expr((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), true, BigInt::ZERO, a.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>);
            let statement_end = ((Rc::new(move |a: List<Lexeme>| -> (List<Lexeme>, List<Lexeme>) {
                split_plain(ty_sym(identity::<List<u8>>(List::literal(b";"))), a.clone())
            })) as Rc<dyn Fn(List<Lexeme>) -> (List<Lexeme>, List<Lexeme>)>);
            match crate::Bytes::uncons(ts.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Blk::Body (Box::new(identity::<List<Stmt>>(List::nil())), Box::new(Option::<Expr>::None))),
                Option::Some ((y, ys)) => if <Lexeme as Equal>::equal(y.clone(), ty_sym(identity::<List<u8>>(List::literal(b";")))) {
                    read_rust_block((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), ys.clone())
                } else {
                    if <Lexeme as Equal>::equal(y.clone(), token_name(identity::<List<u8>>(List::literal(b"let")))) {
                        match (*statement_end)(ys.clone()) {
                            (binding_tokens, tail) => bind(
                                after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), tail.clone()),
                                (({
                                    let fuel_cap = fuel.clone();
                                    let add_cap = add.clone();
                                    let parse_cap = parse.clone();
                                    let tab_cap = tab.clone();
                                    let ts_cap = ts.clone();
                                    let binding_tokens_cap = binding_tokens.clone();
                                    Rc::new(move |more: List<Lexeme>| -> Option<Blk> {
                                        match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"="))), binding_tokens_cap.clone()) {
    (left, rhs) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b":"))), left.clone()) {
        (p, annotation) => bind(
            read_pattern(ty_fuel(ts_cap.clone()), tab_cap.clone(), p.clone()),
            (({
                let more_cap = more.clone();
                let fuel_capa = fuel_cap.clone();
                let add_capa = add_cap.clone();
                let parse_capa = parse_cap.clone();
                let rhs_cap = rhs.clone();
                let tab_capa = tab_cap.clone();
                let ts_capa = ts_cap.clone();
                let annotation_cap = annotation.clone();
                Rc::new(move |pat: Pat| -> Option<Blk> {
                    bind(
                        if null(annotation_cap.clone()) {
                            Option::Some (Option::<Ty>::None)
                        } else {
                            map_option(((Rc::new(move |a: Ty| -> Option<Ty> {
                                Option::Some (a.clone())
                            })) as Rc<dyn Fn(Ty) -> Option<Ty>>), whole((({
                                let tab_capb = tab_capa.clone();
                                let ts_capb = ts_capa.clone();
                                Rc::new(move |a: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                                    read_type(ty_fuel(ts_capb.clone()), tab_capb.clone(), a.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), tl(annotation_cap.clone())))
                        },
                        (({
                            let more_capa = more_cap.clone();
                            let tab_capb = tab_capa.clone();
                            let fuel_capb = fuel_capa.clone();
                            let pat_cap = pat.clone();
                            let add_capb = add_capa.clone();
                            let parse_capb = parse_capa.clone();
                            let rhs_capa = rhs_cap.clone();
                            Rc::new(move |ty: Option<Ty>| -> Option<Blk> {
                                bind(
                                    if null(rhs_capa.clone()) {
                                        Option::Some (Option::<Expr>::None)
                                    } else {
                                        map_option(((Rc::new(move |a: Expr| -> Option<Expr> {
    Option::Some (a.clone())
})) as Rc<dyn Fn(Expr) -> Option<Expr>>), whole(parse_capb.clone(), tl(rhs_capa.clone())))
                                    },
                                    (({
                                        let more_capb = more_capa.clone();
let tab_capc = tab_capb.clone();
let fuel_capc = fuel_capb.clone();
let ty_cap = ty.clone();
let pat_capa = pat_cap.clone();
let add_capc = add_capb.clone();
Rc::new(move |init: Option<Expr>| -> Option<Blk> {
    (*add_capc)(Stmt::SLet (pat_capa.clone(), ty_cap.clone(), Box::new(init.clone())), read_rust_block((match (fuel_capc.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capc.clone(), more_capb.clone()))
})
                                    }) as Rc<dyn Fn(Option<Expr>) -> Option<Blk>>)
                                )
                            })
                        }) as Rc<dyn Fn(Option<Ty>) -> Option<Blk>>)
                    )
                })
            }) as Rc<dyn Fn(Pat) -> Option<Blk>>)
        ),
        _ => panic!("non-exhaustive match")
    },
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<Blk>>)
                            ),
                            _ => panic!("non-exhaustive match")
                        }
                    } else {
                        if <Lexeme as Equal>::equal(y.clone(), token_name(identity::<List<u8>>(List::literal(b"return")))) {
                            match (*statement_end)(ys.clone()) {
                                (value, tail) => bind(
                                    if null(value.clone()) {
                                        Option::Some (Option::<Expr>::None)
                                    } else {
                                        map_option(((Rc::new(move |a: Expr| -> Option<Expr> {
    Option::Some (a.clone())
})) as Rc<dyn Fn(Expr) -> Option<Expr>>), whole(parse.clone(), value.clone()))
                                    },
                                    (({
                                        let tail_cap = tail.clone();
let tab_cap = tab.clone();
let fuel_cap = fuel.clone();
let add_cap = add.clone();
Rc::new(move |e: Option<Expr>| -> Option<Blk> {
    (*add_cap)(Stmt::SReturn (Box::new(e.clone())), read_rust_block(
        (match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }),
        tab_cap.clone(),
        if null(tail_cap.clone()) {
            identity::<List<Lexeme>>(List::nil())
        } else {
            tl(tail_cap.clone())
        }
    ))
})
                                    }) as Rc<dyn Fn(Option<Expr>) -> Option<Blk>>)
                                ),
                                _ => panic!("non-exhaustive match")
                            }
                        } else {
                            if <Lexeme as Equal>::equal(y.clone(), token_name(identity::<List<u8>>(List::literal(b"break")))) ||
                                 <Lexeme as Equal>::equal(y.clone(), token_name(identity::<List<u8>>(List::literal(b"continue")))) {
                                bind(
                                    if null(ys.clone()) {
                                        Option::Some (identity::<List<Lexeme>>(List::nil()))
                                    } else {
                                        after_token(ty_sym(identity::<List<u8>>(List::literal(b";"))), ys.clone())
                                    },
                                    (({
                                        let tab_cap = tab.clone();
let fuel_cap = fuel.clone();
let y_cap = y.clone();
let add_cap = add.clone();
Rc::new(move |more: List<Lexeme>| -> Option<Blk> {
    (*add_cap)(if <Lexeme as Equal>::equal(y_cap.clone(), token_name(identity::<List<u8>>(List::literal(b"break")))) {
        Stmt::SBreak
    } else {
        Stmt::SContinue
    }, read_rust_block((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), more.clone()))
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<Blk>>)
                                )
                            } else {
                                if <Lexeme as Equal>::equal(y.clone(), token_name(identity::<List<u8>>(List::literal(b"fn")))) {
                                    bind(
                                        read_fn_sig(ty_fuel(ts.clone()), tab.clone(), ys.clone()),
(({
    let add_cap = add.clone();
    let tab_cap = tab.clone();
    let fuel_cap = fuel.clone();
    Rc::new(move |a: (FnSig, List<Lexeme>)| -> Option<Blk> {
        match a.clone() {
            (siga, tail) => bind(
                take_block(tail.clone()),
                (({
                    let sig_cap = siga.clone();
                    let add_capa = add_cap.clone();
                    let tab_capa = tab_cap.clone();
                    let fuel_capa = fuel_cap.clone();
                    Rc::new(move |aa: (List<Lexeme>, List<Lexeme>)| -> Option<Blk> {
                        match aa.clone() {
                            (body, more) => bind(
                                read_rust_block((match (fuel_capa.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capa.clone(), body.clone()),
                                (({
                                    let more_cap = more.clone();
                                    let tab_capb = tab_capa.clone();
                                    let fuel_capb = fuel_capa.clone();
                                    let sig_capa = sig_cap.clone();
                                    let add_capb = add_capa.clone();
                                    Rc::new(move |b: Blk| -> Option<Blk> {
                                        (*add_capb)(Stmt::SLocalFn (Box::new(FnDecl::FnDecl (identity::<List<Attr>>(List::nil()), Vis::Priv, sig_capa.clone(), Box::new(b.clone())))), read_rust_block((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capb.clone(), more_cap.clone()))
                                    })
                                }) as Rc<dyn Fn(Blk) -> Option<Blk>>)
                            ),
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<Blk>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    })
}) as Rc<dyn Fn((FnSig, List<Lexeme>)) -> Option<Blk>>)
                                    )
                                } else {
                                    bind(
                                        read_statement_expr((({
    let tab_cap = tab.clone();
    let fuel_cap = fuel.clone();
    Rc::new(move |a: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
        read_prefix((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), true, a.clone())
    })
}) as Rc<dyn Fn(List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>), (({
    let tab_cap = tab.clone();
    let fuel_cap = fuel.clone();
    Rc::new(move |a: Expr, b: List<Lexeme>| -> Option<(Expr, List<Lexeme>)> {
        read_suffix((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), true, BigInt::ZERO, a.clone(), b.clone())
    })
}) as Rc<dyn Fn(Expr,
                 List<Lexeme>) -> Option<(Expr, List<Lexeme>)>>), ts.clone()),
(({
    let tab_cap = tab.clone();
    let fuel_cap = fuel.clone();
    let add_cap = add.clone();
    Rc::new(move |a: (Expr, List<Lexeme>)| -> Option<Blk> {
        match a.clone() {
            (e, tail) => if null(tail.clone()) {
                Option::Some (Blk::Body (Box::new(identity::<List<Stmt>>(List::nil())), Box::new(Option::Some (e.clone()))))
            } else {
                if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b";"))), tail.clone()) {
                    (*add_cap)(Stmt::SExpr (Box::new(e.clone()), true), read_rust_block((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), tl(tail.clone())))
                } else {
                    if block_expression(e.clone()) {
                        (*add_cap)(Stmt::SExpr (Box::new(e.clone()), false), read_rust_block((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), tail.clone()))
                    } else {
                        Option::<Blk>::None
                    }
                }
            },
            _ => panic!("non-exhaustive match")
        }
    })
}) as Rc<dyn Fn((Expr, List<Lexeme>)) -> Option<Blk>>)
                                    )
                                }
                            }
                        }
                    }
                },
                _ => panic!("non-exhaustive match")
            }
        }
    }
}

pub fn read_if_else
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<(Option<Expr>, List<Lexeme>)> {
    if fuel.clone() == BigInt::ZERO {
        Option::<(Option<Expr>, List<Lexeme>)>::None
    } else {
        if ty_starts(token_name(identity::<List<u8>>(List::literal(b"else"))), ts.clone()) {
            match crate::Bytes::uncons(tl(ts.clone())) {
                Option::<(Lexeme, List<Lexeme>)>::None => if ty_starts(token_name(identity::<List<u8>>(List::literal(b"if"))), identity::<List<Lexeme>>(List::nil())) {
                    map_option(((Rc::new(move |a: (Expr, List<Lexeme>)| -> (Option<Expr>, List<Lexeme>) {
                        apfst(((Rc::new(move |aa: Expr| -> Option<Expr> {
                            Option::Some (aa.clone())
                        })) as Rc<dyn Fn(Expr) -> Option<Expr>>), a.clone())
                    })) as Rc<dyn Fn((Expr, List<Lexeme>)) -> (Option<Expr>, List<Lexeme>)>), read_prefix((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), true, identity::<List<Lexeme>>(List::nil())))
                } else {
                    Option::<(Option<Expr>, List<Lexeme>)>::None
                },
                Option::Some ((Lexeme::Atom (lex_kind, listb), ys)) => if ty_starts(token_name(identity::<List<u8>>(List::literal(b"if"))), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
       ys.clone()))) {
                    map_option(((Rc::new(move |a: (Expr, List<Lexeme>)| -> (Option<Expr>, List<Lexeme>) {
                        apfst(((Rc::new(move |aa: Expr| -> Option<Expr> {
                            Option::Some (aa.clone())
                        })) as Rc<dyn Fn(Expr) -> Option<Expr>>), a.clone())
                    })) as Rc<dyn Fn((Expr, List<Lexeme>)) -> (Option<Expr>, List<Lexeme>)>), read_prefix((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), true, identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                                ys.clone()))))
                } else {
                    Option::<(Option<Expr>, List<Lexeme>)>::None
                },
                Option::Some ((Lexeme::Group (Delim::Round, p0), ys)) => {
                    let body = *p0;
                    if ty_starts(token_name(identity::<List<u8>>(List::literal(b"if"))), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(body.clone())),
                                    ys.clone()))) {
                        map_option(((Rc::new(move |a: (Expr, List<Lexeme>)| -> (Option<Expr>, List<Lexeme>) {
                            apfst(((Rc::new(move |aa: Expr| -> Option<Expr> {
                                Option::Some (aa.clone())
                            })) as Rc<dyn Fn(Expr) -> Option<Expr>>), a.clone())
                        })) as Rc<dyn Fn((Expr, List<Lexeme>)) -> (Option<Expr>, List<Lexeme>)>), read_prefix((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), true, identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(body.clone())),
                                    ys.clone()))))
                    } else {
                        Option::<(Option<Expr>, List<Lexeme>)>::None
                    }
                },
                Option::Some ((Lexeme::Group (Delim::Square, p0), ys)) => {
                    let body = *p0;
                    if ty_starts(token_name(identity::<List<u8>>(List::literal(b"if"))), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(body.clone())),
                                    ys.clone()))) {
                        map_option(((Rc::new(move |a: (Expr, List<Lexeme>)| -> (Option<Expr>, List<Lexeme>) {
                            apfst(((Rc::new(move |aa: Expr| -> Option<Expr> {
                                Option::Some (aa.clone())
                            })) as Rc<dyn Fn(Expr) -> Option<Expr>>), a.clone())
                        })) as Rc<dyn Fn((Expr, List<Lexeme>)) -> (Option<Expr>, List<Lexeme>)>), read_prefix((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), true, identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(body.clone())),
                                    ys.clone()))))
                    } else {
                        Option::<(Option<Expr>, List<Lexeme>)>::None
                    }
                },
                Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
                    let body = *p0;
                    map_option(
                        (({
                            let ys_cap = ys.clone();
                            Rc::new(move |b: Blk| -> (Option<Expr>, List<Lexeme>) {
                                (Option::Some (expr_node(Ekind::EBlock (Box::new(b.clone())))), ys_cap.clone())
                            })
                        }) as Rc<dyn Fn(Blk) -> (Option<Expr>, List<Lexeme>)>),
                        read_rust_block((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), body.clone())
                    )
                },
                _ => panic!("non-exhaustive match")
            }
        } else {
            Option::Some ((Option::<Expr>::None, ts.clone()))
        }
    }
}

pub fn expression_fuel (ts: List<Lexeme>) -> BigInt {
    (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) *
      ty_fuel(ts.clone())
}

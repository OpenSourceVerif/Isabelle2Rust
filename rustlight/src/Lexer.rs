use num_bigint::*;
use num_traits::sign::Signed as _;

use ::std::convert::identity;
use crate::Arith::Num;
use crate::Arith::One;
use crate::Arith::suc;
use crate::Bytes::List;
use crate::HOL::Equal;
use crate::HOL::eq;
use crate::List::append;
use crate::List::butlast;
use crate::List::filter;
use crate::List::fold;
use crate::List::foldl;
use crate::List::hd;
use crate::List::list_all;
use crate::List::list_ex;
use crate::List::maps;
use crate::List::member;
use crate::List::null;
use crate::List::rev;
use crate::List::take_while;
use crate::List::tl;
use crate::Option::bind;
use crate::Option::is_none;
use crate::Option::map_option;
use crate::Product_Type::fst;
use crate::Product_Type::snd;
use crate::RL_Ident::Symtab;
use crate::RL_Ident::intern;
use crate::RustLight::Option;

use std::rc::Rc;

#[derive(Clone)]
pub enum LexKind {
    NameTok,
    LiteralTok,
    PunctTok,
    CommentTok
}

pub fn equal_lex_kind (x0: LexKind, x1: LexKind) -> bool {
    match (x0, x1) {
        (LexKind::PunctTok, LexKind::CommentTok) => false,
        (LexKind::CommentTok, LexKind::PunctTok) => false,
        (LexKind::LiteralTok, LexKind::CommentTok) => false,
        (LexKind::CommentTok, LexKind::LiteralTok) => false,
        (LexKind::LiteralTok, LexKind::PunctTok) => false,
        (LexKind::PunctTok, LexKind::LiteralTok) => false,
        (LexKind::NameTok, LexKind::CommentTok) => false,
        (LexKind::CommentTok, LexKind::NameTok) => false,
        (LexKind::NameTok, LexKind::PunctTok) => false,
        (LexKind::PunctTok, LexKind::NameTok) => false,
        (LexKind::NameTok, LexKind::LiteralTok) => false,
        (LexKind::LiteralTok, LexKind::NameTok) => false,
        (LexKind::CommentTok, LexKind::CommentTok) => true,
        (LexKind::PunctTok, LexKind::PunctTok) => true,
        (LexKind::LiteralTok, LexKind::LiteralTok) => true,
        (LexKind::NameTok, LexKind::NameTok) => true,
        _ => panic!("non-exhaustive match")
    }
}

#[derive(Clone)]
pub enum Delim {
    Round,
    Square,
    Curly
}

pub fn equal_delim (x0: Delim, x1: Delim) -> bool {
    match (x0, x1) {
        (Delim::Square, Delim::Curly) => false,
        (Delim::Curly, Delim::Square) => false,
        (Delim::Round, Delim::Curly) => false,
        (Delim::Curly, Delim::Round) => false,
        (Delim::Round, Delim::Square) => false,
        (Delim::Square, Delim::Round) => false,
        (Delim::Curly, Delim::Curly) => true,
        (Delim::Square, Delim::Square) => true,
        (Delim::Round, Delim::Round) => true,
        _ => panic!("non-exhaustive match")
    }
}

#[derive(Clone)]
pub enum Lexeme {
    Atom (LexKind, List<u8>),
    Group (Delim, Box<List<Lexeme>>)
}

impl Equal for Lexeme {
    fn equal (x0: Lexeme, x1: Lexeme) -> bool {
        match (x0, x1) {
            (Lexeme::Atom (_, _), Lexeme::Group (_, _)) => false,
            (Lexeme::Group (_, _), Lexeme::Atom (_, _)) => false,
            (Lexeme::Group (x21, p0), Lexeme::Group (y21, p1)) => {
                let x22 = *p0;
                let y22 = *p1;
                equal_delim(x21.clone(), y21.clone()) &&
                  <List<Lexeme> as Equal>::equal(x22.clone(), y22.clone())
            },
            (Lexeme::Atom (x11, x12), Lexeme::Atom (y11, y12)) => equal_lex_kind(x11.clone(), y11.clone()) &&
                            crate::Bytes::text_equal(x12.clone(), y12.clone()),
            _ => panic!("non-exhaustive match")
        }
    }
}

pub fn lx_name_start (c: u8) -> bool {
    member(identity::<List<u8>>(List::literal(b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_")), c.clone())
}

pub fn lx_starts <A> (x1ba: Rc<dyn Fn(A) -> bool>, xa: List<A>) -> bool
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(A, List<A>)>::None => false,
        Option::Some ((y, _)) => (*x1ba)(y.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_no_suffix
    (part: (List<u8>, List<u8>)) -> Option<(List<u8>, List<u8>)> {
    if lx_starts(((Rc::new(move |a: u8| -> bool {
        lx_name_start(a.clone())
    })) as Rc<dyn Fn(u8) -> bool>), snd(part.clone())) {
        Option::<(List<u8>, List<u8>)>::None
    } else {
        Option::Some (part.clone())
    }
}

pub fn lx_hex_value (c: u8) -> BigInt {
    if member(identity::<List<u8>>(List::literal(b"ABCDEF")), c.clone()) {
        (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[10]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) +
        crate::Bytes::text_length(take_while(
            (({
                let c_cap = c.clone();
                Rc::new(move |y: u8| -> bool {
                    ! (c_cap.clone() == y.clone())
                })
            }) as Rc<dyn Fn(u8) -> bool>),
            identity::<List<u8>>(List::literal(b"ABCDEF"))
        ))
    } else {
        crate::Bytes::text_length(take_while(
            (({
                let c_cap = c.clone();
                Rc::new(move |y: u8| -> bool {
                    ! (c_cap.clone() == y.clone())
                })
            }) as Rc<dyn Fn(u8) -> bool>),
            identity::<List<u8>>(List::literal(b"0123456789abcdef"))
        ))
    }
}

pub fn lx_digit (c: u8) -> bool {
    member(identity::<List<u8>>(List::literal(b"0123456789")), c.clone())
}

pub fn lx_hex (c: u8) -> bool {
    lx_digit(c.clone()) ||
      member(identity::<List<u8>>(List::literal(b"abcdefABCDEF")), c.clone())
}

pub fn lx_scalar_escape (ds: List<u8>) -> bool {
    let n = foldl(
        ((Rc::new(move |v: BigInt, c: u8| -> BigInt {
            v.clone() *
              (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[16]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) +
              lx_hex_value(c.clone())
        })) as Rc<dyn Fn(BigInt, u8) -> BigInt>),
        BigInt::ZERO,
        filter(((Rc::new(move |a: u8| -> bool {
            lx_hex(a.clone())
        })) as Rc<dyn Fn(u8) -> bool>), ds.clone())
    );
    n.clone() <
      (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[17, 0, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) &&
      (n.clone() <
         (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[216, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) ||
        (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[223, 255]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) <
          n.clone())
}

pub fn lx_escape
    (bytes: bool, quote: u8, cs: List<u8>) -> Option<(List<u8>, List<u8>)> {
    match crate::Bytes::uncons(cs.clone()) {
        Option::<(u8, List<u8>)>::None => Option::<(List<u8>, List<u8>)>::None,
        Option::Some ((y, ys)) => if member(identity::<List<u8>>(List::literal(b"'\"\\nrt0")), y.clone()) ||
                                       quote.clone() == b'"' &&
 y.clone() == b'\n' {
            Option::Some ((identity::<List<u8>>(List::cons(y.clone(), identity::<List<u8>>(List::nil()))), ys.clone()))
        } else {
            if quote.clone() == b'"' &&
            (y.clone() == b'\r' &&
            lx_starts(((Rc::new(move |a: u8| -> bool {
                b'\n' == a.clone()
            })) as Rc<dyn Fn(u8) -> bool>), ys.clone())) {
                Option::Some ((identity::<List<u8>>(List::cons(y.clone(), identity::<List<u8>>(List::literal(b"\n")))), tl(ys.clone())))
            } else {
                if y.clone() == b'x' {
                    {
                        let ds = fst(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), ys.clone())));
                        if crate::Bytes::text_length(ds.clone()) ==
                             (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) &&
                        (list_all(((Rc::new(move |a: u8| -> bool {
                            lx_hex(a.clone())
                        })) as Rc<dyn Fn(u8) -> bool>), ds.clone()) &&
                        (bytes.clone() ||
                          member(identity::<List<u8>>(List::literal(b"01234567")), hd(ds.clone())))) {
                            Option::Some ((identity::<List<u8>>(List::cons(y.clone(), ds.clone())), snd(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), ys.clone())))))
                        } else {
                            Option::<(List<u8>, List<u8>)>::None
                        }
                    }
                } else {
                    if ! bytes.clone() &&
                    (y.clone() == b'u' &&
                    lx_starts(((Rc::new(move |a: u8| -> bool {
                        b'{' == a.clone()
                    })) as Rc<dyn Fn(u8) -> bool>), ys.clone())) {
                        match identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(
                            ((Rc::new(move |d: u8| -> bool {
                                lx_hex(d.clone()) || d.clone() == b'_'
                            })) as Rc<dyn Fn(u8) -> bool>),
                            tl(ys.clone())
                        )) {
                            (ds, tail) => if lx_starts(((Rc::new(move |a: u8| -> bool {
                                lx_hex(a.clone())
                            })) as Rc<dyn Fn(u8) -> bool>), ds.clone()) &&
                            (crate::Bytes::text_length(filter(((Rc::new(move |a: u8| -> bool {
                                lx_hex(a.clone())
                            })) as Rc<dyn Fn(u8) -> bool>), ds.clone())) <=
                            (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[6]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) &&
                            (lx_scalar_escape(ds.clone()) &&
                            lx_starts(((Rc::new(move |a: u8| -> bool {
                                b'}' == a.clone()
                            })) as Rc<dyn Fn(u8) -> bool>), tail.clone()))) {
                                Option::Some ((append(identity::<List<u8>>(List::literal(b"u{")), append(ds.clone(), identity::<List<u8>>(List::literal(b"}")))), tl(tail.clone())))
                            } else {
                                Option::<(List<u8>, List<u8>)>::None
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    } else {
                        Option::<(List<u8>, List<u8>)>::None
                    }
                }
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_char_body (bytes: bool, s: List<u8>) -> bool {
    match crate::Bytes::uncons(s.clone()) {
        Option::<(u8, List<u8>)>::None => false,
        Option::Some ((y, ys)) => if y.clone() == b'\\' {
            match lx_escape(bytes.clone(), b'\'', ys.clone()) {
                Option::<(List<u8>, List<u8>)>::None => false,
                Option::Some ((_, xs)) => match crate::Bytes::uncons(xs.clone()) {
                    Option::<(u8, List<u8>)>::None => true,
                    Option::Some ((_, _)) => false,
                    _ => panic!("non-exhaustive match")
                },
                _ => panic!("non-exhaustive match")
            }
        } else {
            if ((y.clone() & 128u8) != 0) {
                ! bytes.clone() &&
                (crate::Bytes::text_length(ys.clone()) <=
                   (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[3]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) &&
                list_all(
                    ((Rc::new(move |d: u8| -> bool {
                        ((d.clone() & 128u8) != 0) &&
                          ! ((d.clone() & 64u8) != 0)
                    })) as Rc<dyn Fn(u8) -> bool>),
                    ys.clone()
                ))
            } else {
                crate::Bytes::text_equal(ys.clone(), identity::<List<u8>>(List::nil())) &&
                  ! member(identity::<List<u8>>(List::literal(b"\n\r\t'")), y.clone())
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_prepend
    (prefix: List<u8>, chunk: (List<u8>, List<u8>)) -> (List<u8>, List<u8>) {
    (append(prefix.clone(), fst(chunk.clone())), snd(chunk.clone()))
}

pub fn lx_quoted
    (x1ca: bool, x2ca: u8, xa: List<u8>) -> Option<(List<u8>, List<u8>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(u8, List<u8>)>::None => Option::<(List<u8>, List<u8>)>::None,
        Option::Some ((y, ys)) => if y.clone() == x2ca.clone() {
            Option::Some ((identity::<List<u8>>(List::cons(y.clone(), identity::<List<u8>>(List::nil()))), ys.clone()))
        } else {
            if y.clone() == b'\\' {
                match crate::Bytes::uncons(ys.clone()) {
                    Option::<(u8, List<u8>)>::None => Option::<(List<u8>, List<u8>)>::None,
                    Option::Some ((ya, ysa)) => if is_none(lx_escape(x1ca.clone(), x2ca.clone(), ys.clone())) {
                        Option::<(List<u8>, List<u8>)>::None
                    } else {
                        map_option((({
                            let ya_cap = ya.clone();
                            let y_cap = y.clone();
                            Rc::new(move |a: (List<u8>, List<u8>)| -> (List<u8>, List<u8>) {
                                lx_prepend(identity::<List<u8>>(List::cons(y_cap.clone(), identity::<List<u8>>(List::cons(ya_cap.clone(), identity::<List<u8>>(List::nil()))))), a.clone())
                            })
                        }) as Rc<dyn Fn((List<u8>, List<u8>)) -> (List<u8>, List<u8>)>), lx_quoted(x1ca.clone(), x2ca.clone(), ysa.clone()))
                    },
                    _ => panic!("non-exhaustive match")
                }
            } else {
                if x1ca.clone() && ((y.clone() & 128u8) != 0) {
                    Option::<(List<u8>, List<u8>)>::None
                } else {
                    map_option((({
                        let y_cap = y.clone();
                        Rc::new(move |a: (List<u8>, List<u8>)| -> (List<u8>, List<u8>) {
                            lx_prepend(identity::<List<u8>>(List::cons(y_cap.clone(), identity::<List<u8>>(List::nil()))), a.clone())
                        })
                    }) as Rc<dyn Fn((List<u8>, List<u8>)) -> (List<u8>, List<u8>)>), lx_quoted(x1ca.clone(), x2ca.clone(), ys.clone()))
                }
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_char_literal
    (bytes: bool, cs: List<u8>) -> Option<(List<u8>, List<u8>)> {
    match lx_quoted(bytes.clone(), b'\'', cs.clone()) {
        Option::<(List<u8>, List<u8>)>::None => Option::<(List<u8>, List<u8>)>::None,
        Option::Some ((body, rest)) => if lx_char_body(bytes.clone(), butlast(body.clone())) {
            lx_no_suffix((identity::<List<u8>>(List::cons(b'\'', body.clone())), rest.clone()))
        } else {
            Option::<(List<u8>, List<u8>)>::None
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_name_char (c: u8) -> bool {
    lx_name_start(c.clone()) || lx_digit(c.clone())
}

pub fn lx_apo (cs: List<u8>) -> Option<(LexKind, (List<u8>, List<u8>))> {
    if lx_starts(((Rc::new(move |a: u8| -> bool {
        lx_name_start(a.clone())
    })) as Rc<dyn Fn(u8) -> bool>), cs.clone()) {
        match identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |a: u8| -> bool {
            lx_name_char(a.clone())
        })) as Rc<dyn Fn(u8) -> bool>), cs.clone())) {
            (w, rest) => if lx_starts(((Rc::new(move |a: u8| -> bool {
                b'\'' == a.clone()
            })) as Rc<dyn Fn(u8) -> bool>), rest.clone()) {
                if lx_char_body(false, w.clone()) {
                    map_option(((Rc::new(move |a: (List<u8>, List<u8>)| -> (LexKind, (List<u8>, List<u8>)) {
                        (LexKind::LiteralTok, a.clone())
                    })) as Rc<dyn Fn((List<u8>, List<u8>)) -> (LexKind, (List<u8>, List<u8>))>), lx_no_suffix((identity::<List<u8>>(List::cons(b'\'', append(w.clone(), identity::<List<u8>>(List::literal(b"'"))))), tl(rest.clone()))))
                } else {
                    Option::<(LexKind, (List<u8>, List<u8>))>::None
                }
            } else {
                if crate::Bytes::text_equal(w.clone(), identity::<List<u8>>(List::literal(b"r"))) &&
                (lx_starts(((Rc::new(move |a: u8| -> bool {
                    b'#' == a.clone()
                })) as Rc<dyn Fn(u8) -> bool>), rest.clone()) &&
                lx_starts(((Rc::new(move |a: u8| -> bool {
                    lx_name_start(a.clone())
                })) as Rc<dyn Fn(u8) -> bool>), tl(rest.clone()))) {
                    Option::Some ((LexKind::NameTok, lx_prepend(identity::<List<u8>>(List::literal(b"'r#")), identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |a: u8| -> bool {
                        lx_name_char(a.clone())
                    })) as Rc<dyn Fn(u8) -> bool>), tl(rest.clone()))))))
                } else {
                    Option::Some ((LexKind::NameTok, (identity::<List<u8>>(List::cons(b'\'', w.clone())), rest.clone())))
                }
            },
            _ => panic!("non-exhaustive match")
        }
    } else {
        map_option(((Rc::new(move |a: (List<u8>, List<u8>)| -> (LexKind, (List<u8>, List<u8>)) {
            (LexKind::LiteralTok, a.clone())
        })) as Rc<dyn Fn((List<u8>, List<u8>)) -> (LexKind, (List<u8>, List<u8>))>), lx_char_literal(false, cs.clone()))
    }
}

pub fn lx_block_comment
    (x1ca: BigInt, xa: List<u8>) -> Option<(List<u8>, List<u8>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(u8, List<u8>)>::None => Option::<(List<u8>, List<u8>)>::None,
        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(u8, List<u8>)>::None => Option::<(List<u8>, List<u8>)>::None,
            Option::Some ((ya, ysa)) => if y.clone() == b'*' &&
     ya.clone() == b'/' {
                if x1ca.clone() == BigInt::ZERO {
                    Option::Some ((identity::<List<u8>>(List::cons(y.clone(), identity::<List<u8>>(List::cons(ya.clone(), identity::<List<u8>>(List::nil()))))), ysa.clone()))
                } else {
                    map_option((({
                        let ya_cap = ya.clone();
                        let y_cap = y.clone();
                        Rc::new(move |a: (List<u8>, List<u8>)| -> (List<u8>, List<u8>) {
                            lx_prepend(identity::<List<u8>>(List::cons(y_cap.clone(), identity::<List<u8>>(List::cons(ya_cap.clone(), identity::<List<u8>>(List::nil()))))), a.clone())
                        })
                    }) as Rc<dyn Fn((List<u8>, List<u8>)) -> (List<u8>, List<u8>)>), lx_block_comment((match (x1ca.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), ysa.clone()))
                }
            } else {
                if y.clone() == b'/' && ya.clone() == b'*' {
                    map_option((({
                        let ya_cap = ya.clone();
                        let y_cap = y.clone();
                        Rc::new(move |a: (List<u8>, List<u8>)| -> (List<u8>, List<u8>) {
                            lx_prepend(identity::<List<u8>>(List::cons(y_cap.clone(), identity::<List<u8>>(List::cons(ya_cap.clone(), identity::<List<u8>>(List::nil()))))), a.clone())
                        })
                    }) as Rc<dyn Fn((List<u8>, List<u8>)) -> (List<u8>, List<u8>)>), lx_block_comment(suc(x1ca.clone()), ysa.clone()))
                } else {
                    map_option((({
                        let y_cap = y.clone();
                        Rc::new(move |a: (List<u8>, List<u8>)| -> (List<u8>, List<u8>) {
                            lx_prepend(identity::<List<u8>>(List::cons(y_cap.clone(), identity::<List<u8>>(List::nil()))), a.clone())
                        })
                    }) as Rc<dyn Fn((List<u8>, List<u8>)) -> (List<u8>, List<u8>)>), lx_block_comment(x1ca.clone(), identity::<List<u8>>(List::cons(ya.clone(), ysa.clone()))))
                }
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_punctuation (cs: List<u8>) -> Option<(List<u8>, List<u8>)> {
    let triple = fst(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[3]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), cs.clone())));
    let pair = fst(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), cs.clone())));
    if member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b">>=")),
   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"<<=")),
                                identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"..=")),
                     identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"...")),
          identity::<List<List<u8>>>(List::nil()))))))))), triple.clone()) {
        Option::Some ((triple.clone(), snd(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[3]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), cs.clone())))))
    } else {
        if member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"::")),
       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"->")),
                                    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"=>")),
                         identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"==")),
              identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"!=")),
   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"<=")),
                                identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b">=")),
                     identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"&&")),
          identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"||")),
                                       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"<<")),
                            identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b">>")),
                 identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"+=")),
      identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"-=")),
                                   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"*=")),
                        identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"/=")),
             identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"%=")),
  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"&=")),
                               identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"|=")),
                    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"^=")),
         identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"..")),
                                      identity::<List<List<u8>>>(List::nil()))))))))))))))))))))))))))))))))))))))))), pair.clone()) {
            Option::Some ((pair.clone(), snd(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), cs.clone())))))
        } else {
            if lx_starts(((Rc::new(move |a: u8| -> bool {
                member(identity::<List<u8>>(List::literal(b"()[]{};,:.@#!$?=<>+-*/%&|^~")), a.clone())
            })) as Rc<dyn Fn(u8) -> bool>), cs.clone()) {
                Option::Some ((fst(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split(<BigInt as One>::one(), cs.clone()))), snd(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split(<BigInt as One>::one(), cs.clone())))))
            } else {
                Option::<(List<u8>, List<u8>)>::None
            }
        }
    }
}

pub fn lx_number_suffix
    (floating: bool,
      part: (List<u8>, List<u8>)) -> Option<(List<u8>, List<u8>)> {
    match part.clone() {
        (word, rest) => match identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |a: u8| -> bool {
            lx_name_char(a.clone())
        })) as Rc<dyn Fn(u8) -> bool>), rest.clone())) {
            (suffix, tail) => if member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::nil()),
                             identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"f32")),
                  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"f64")),
       identity::<List<List<u8>>>(List::nil()))))))), suffix.clone()) ||
                                   ! floating.clone() &&
                                     member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"u8")),
                                 identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"u16")),
                      identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"u32")),
           identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"u64")),
identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"u128")),
                             identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"usize")),
                  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"i8")),
       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"i16")),
                                    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"i32")),
                         identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"i64")),
              identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"i128")),
   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"isize")),
                                identity::<List<List<u8>>>(List::nil()))))))))))))))))))))))))), suffix.clone()) {
                Option::Some ((append(word.clone(), suffix.clone()), tail.clone()))
            } else {
                Option::<(List<u8>, List<u8>)>::None
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_num_char (c: u8) -> bool {
    lx_digit(c.clone()) || c.clone() == b'_'
}

pub fn lx_decimal (cs: List<u8>) -> Option<(List<u8>, List<u8>)> {
    lx_number_suffix(false, identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |a: u8| -> bool {
        lx_num_char(a.clone())
    })) as Rc<dyn Fn(u8) -> bool>), cs.clone())))
}

pub fn lx_numeric (cs: List<u8>) -> Option<(List<u8>, List<u8>)> {
    let tag = fst(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), cs.clone())));
    if member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"0b")),
   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"0o")),
                                identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"0x")),
                     identity::<List<List<u8>>>(List::nil()))))))), tag.clone()) {
        match if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"0b"))) {
            identity::<List<u8>>(List::literal(b"01"))
        } else {
            if crate::Bytes::text_equal(tag.clone(), identity::<List<u8>>(List::literal(b"0o"))) {
                identity::<List<u8>>(List::literal(b"01234567"))
            } else {
                identity::<List<u8>>(List::literal(b"0123456789abcdefABCDEF"))
            }
        } {
            allowed => match identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(
                (({
                    let allowed_cap = allowed.clone();
                    Rc::new(move |d: u8| -> bool {
                        d.clone() == b'_' ||
                          member(allowed_cap.clone(), d.clone())
                    })
                }) as Rc<dyn Fn(u8) -> bool>),
                snd(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), cs.clone())))
            )) {
                (ds, rest) => if list_ex((({
                    let allowed_cap = allowed.clone();
                    Rc::new(move |a: u8| -> bool {
                        member(allowed_cap.clone(), a.clone())
                    })
                }) as Rc<dyn Fn(u8) -> bool>), ds.clone()) &&
                ! lx_starts(((Rc::new(move |a: u8| -> bool {
                    lx_digit(a.clone())
                })) as Rc<dyn Fn(u8) -> bool>), rest.clone()) {
                    lx_number_suffix(false, (append(tag.clone(), ds.clone()), rest.clone()))
                } else {
                    Option::<(List<u8>, List<u8>)>::None
                },
                _ => panic!("non-exhaustive match")
            },
            _ => panic!("non-exhaustive match")
        }
    } else {
        lx_decimal(cs.clone())
    }
}

pub fn lx_strip <A> (x1a: List<A>, x2a: List<A>) -> Option<List<A>>
where
    A : Clone + Equal + 'static
{
    match crate::Bytes::uncons(x1a.clone()) {
        Option::<(A, List<A>)>::None => Option::Some (x2a.clone()),
        Option::Some ((y, ys)) => match crate::Bytes::uncons(x2a.clone()) {
            Option::<(A, List<A>)>::None => Option::<List<A>>::None,
            Option::Some ((ya, ysa)) => if eq(y.clone(), ya.clone()) {
                lx_strip(ys.clone(), ysa.clone())
            } else {
                Option::<List<A>>::None
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_raw_body
    (x1ba: List<u8>, xa: List<u8>) -> Option<(List<u8>, List<u8>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(u8, List<u8>)>::None => Option::<(List<u8>, List<u8>)>::None,
        Option::Some ((y, ys)) => if y.clone() == b'"' {
            match lx_strip(x1ba.clone(), ys.clone()) {
                Option::<List<u8>>::None => map_option((({
                    let y_cap = y.clone();
                    Rc::new(move |a: (List<u8>, List<u8>)| -> (List<u8>, List<u8>) {
                        lx_prepend(identity::<List<u8>>(List::cons(y_cap.clone(), identity::<List<u8>>(List::nil()))), a.clone())
                    })
                }) as Rc<dyn Fn((List<u8>, List<u8>)) -> (List<u8>, List<u8>)>), lx_raw_body(x1ba.clone(), ys.clone())),
                Option::Some (rest) => Option::Some ((identity::<List<u8>>(List::cons(y.clone(), x1ba.clone())), rest.clone())),
                _ => panic!("non-exhaustive match")
            }
        } else {
            map_option((({
                let y_cap = y.clone();
                Rc::new(move |a: (List<u8>, List<u8>)| -> (List<u8>, List<u8>) {
                    lx_prepend(identity::<List<u8>>(List::cons(y_cap.clone(), identity::<List<u8>>(List::nil()))), a.clone())
                })
            }) as Rc<dyn Fn((List<u8>, List<u8>)) -> (List<u8>, List<u8>)>), lx_raw_body(x1ba.clone(), ys.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_word (cs: List<u8>) -> Option<(LexKind, (List<u8>, List<u8>))> {
    match identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |a: u8| -> bool {
        lx_name_char(a.clone())
    })) as Rc<dyn Fn(u8) -> bool>), cs.clone())) {
        (w, rest) => if member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"r")),
                    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"br")),
         identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"cr")),
                                      identity::<List<List<u8>>>(List::nil()))))))), w.clone()) {
            match identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |a: u8| -> bool {
                b'#' == a.clone()
            })) as Rc<dyn Fn(u8) -> bool>), rest.clone())) {
                (hs, tail) => if lx_starts(((Rc::new(move |a: u8| -> bool {
                    b'"' == a.clone()
                })) as Rc<dyn Fn(u8) -> bool>), tail.clone()) {
                    if (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[255]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) <
                         crate::Bytes::text_length(hs.clone()) {
                        Option::<(LexKind, (List<u8>, List<u8>))>::None
                    } else {
                        bind(
                            lx_raw_body(hs.clone(), tl(tail.clone())),
                            (({
                                let hs_cap = hs.clone();
                                let w_cap = w.clone();
                                Rc::new(move |chunk: (List<u8>, List<u8>)| -> Option<(LexKind, (List<u8>, List<u8>))> {
                                    if crate::Bytes::text_equal(w_cap.clone(), identity::<List<u8>>(List::literal(b"br"))) &&
                                    list_ex(((Rc::new(move |a: u8| -> bool {
                                        ((a.clone() & 128u8) != 0)
                                    })) as Rc<dyn Fn(u8) -> bool>), fst(chunk.clone())) {
                                        Option::<(LexKind, (List<u8>, List<u8>))>::None
                                    } else {
                                        map_option(((Rc::new(move |a: (List<u8>, List<u8>)| -> (LexKind, (List<u8>, List<u8>)) {
    (LexKind::LiteralTok, a.clone())
})) as Rc<dyn Fn((List<u8>, List<u8>)) -> (LexKind, (List<u8>, List<u8>))>), lx_no_suffix(lx_prepend(append(w_cap.clone(), append(hs_cap.clone(), identity::<List<u8>>(List::literal(b"\"")))), chunk.clone())))
                                    }
                                })
                            }) as Rc<dyn Fn((List<u8>, List<u8>)) -> Option<(LexKind, (List<u8>, List<u8>))>>)
                        )
                    }
                } else {
                    if crate::Bytes::text_equal(w.clone(), identity::<List<u8>>(List::literal(b"r"))) &&
                    (crate::Bytes::text_equal(hs.clone(), identity::<List<u8>>(List::literal(b"#"))) &&
                    lx_starts(((Rc::new(move |a: u8| -> bool {
                        lx_name_start(a.clone())
                    })) as Rc<dyn Fn(u8) -> bool>), tail.clone())) {
                        Option::Some ((LexKind::NameTok, lx_prepend(identity::<List<u8>>(List::literal(b"r#")), identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |a: u8| -> bool {
                            lx_name_char(a.clone())
                        })) as Rc<dyn Fn(u8) -> bool>), tail.clone())))))
                    } else {
                        Option::Some ((LexKind::NameTok, (w.clone(), rest.clone())))
                    }
                },
                _ => panic!("non-exhaustive match")
            }
        } else {
            if member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"b")),
           identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"c")),
identity::<List<List<u8>>>(List::nil()))))), w.clone()) &&
            lx_starts(((Rc::new(move |a: u8| -> bool {
                b'"' == a.clone()
            })) as Rc<dyn Fn(u8) -> bool>), rest.clone()) {
                bind(
                    lx_quoted(crate::Bytes::text_equal(w.clone(), identity::<List<u8>>(List::literal(b"b"))), b'"', tl(rest.clone())),
                    (({
                        let w_cap = w.clone();
                        Rc::new(move |chunk: (List<u8>, List<u8>)| -> Option<(LexKind, (List<u8>, List<u8>))> {
                            map_option(((Rc::new(move |a: (List<u8>, List<u8>)| -> (LexKind, (List<u8>, List<u8>)) {
                                (LexKind::LiteralTok, a.clone())
                            })) as Rc<dyn Fn((List<u8>, List<u8>)) -> (LexKind, (List<u8>, List<u8>))>), lx_no_suffix(lx_prepend(append(w_cap.clone(), identity::<List<u8>>(List::literal(b"\""))), chunk.clone())))
                        })
                    }) as Rc<dyn Fn((List<u8>, List<u8>)) -> Option<(LexKind, (List<u8>, List<u8>))>>)
                )
            } else {
                if crate::Bytes::text_equal(w.clone(), identity::<List<u8>>(List::literal(b"b"))) &&
                lx_starts(((Rc::new(move |a: u8| -> bool {
                    b'\'' == a.clone()
                })) as Rc<dyn Fn(u8) -> bool>), rest.clone()) {
                    map_option(
                        (({
                            let w_cap = w.clone();
                            Rc::new(move |chunk: (List<u8>, List<u8>)| -> (LexKind, (List<u8>, List<u8>)) {
                                (LexKind::LiteralTok, lx_prepend(w_cap.clone(), chunk.clone()))
                            })
                        }) as Rc<dyn Fn((List<u8>, List<u8>)) -> (LexKind, (List<u8>, List<u8>))>),
                        lx_char_literal(true, tl(rest.clone()))
                    )
                } else {
                    Option::Some ((LexKind::NameTok, (w.clone(), rest.clone())))
                }
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_next (input: List<u8>) -> Option<(LexKind, (List<u8>, List<u8>))> {
    match crate::Bytes::uncons(input.clone()) {
        Option::<(u8, List<u8>)>::None => Option::<(LexKind, (List<u8>, List<u8>))>::None,
        Option::Some ((y, ys)) => if lx_name_start(y.clone()) {
            lx_word(input.clone())
        } else {
            if lx_digit(y.clone()) {
                map_option(((Rc::new(move |a: (List<u8>, List<u8>)| -> (LexKind, (List<u8>, List<u8>)) {
                    (LexKind::LiteralTok, a.clone())
                })) as Rc<dyn Fn((List<u8>, List<u8>)) -> (LexKind, (List<u8>, List<u8>))>), lx_numeric(input.clone()))
            } else {
                if y.clone() == b'"' {
                    bind(
                        lx_quoted(false, y.clone(), ys.clone()),
                        (({
                            let y_cap = y.clone();
                            Rc::new(move |chunk: (List<u8>, List<u8>)| -> Option<(LexKind, (List<u8>, List<u8>))> {
                                map_option(((Rc::new(move |a: (List<u8>, List<u8>)| -> (LexKind, (List<u8>, List<u8>)) {
                                    (LexKind::LiteralTok, a.clone())
                                })) as Rc<dyn Fn((List<u8>, List<u8>)) -> (LexKind, (List<u8>, List<u8>))>), lx_no_suffix(lx_prepend(identity::<List<u8>>(List::cons(y_cap.clone(), identity::<List<u8>>(List::nil()))), chunk.clone())))
                            })
                        }) as Rc<dyn Fn((List<u8>, List<u8>)) -> Option<(LexKind, (List<u8>, List<u8>))>>)
                    )
                } else {
                    if y.clone() == b'\'' {
                        lx_apo(ys.clone())
                    } else {
                        if y.clone() == b'/' &&
                        lx_starts((({
                            let y_cap = y.clone();
                            Rc::new(move |a: u8| -> bool {
                                y_cap.clone() == a.clone()
                            })
                        }) as Rc<dyn Fn(u8) -> bool>), ys.clone()) {
                            Option::Some ((LexKind::CommentTok, lx_prepend(identity::<List<u8>>(List::literal(b"//")), identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(
                                ((Rc::new(move |d: u8| -> bool {
                                    ! (d.clone() == b'\n')
                                })) as Rc<dyn Fn(u8) -> bool>),
                                tl(ys.clone())
                            )))))
                        } else {
                            if y.clone() == b'/' &&
                            lx_starts(((Rc::new(move |a: u8| -> bool {
                                b'*' == a.clone()
                            })) as Rc<dyn Fn(u8) -> bool>), ys.clone()) {
                                map_option(
                                    ((Rc::new(move |chunk: (List<u8>, List<u8>)| -> (LexKind, (List<u8>, List<u8>)) {
                                        (LexKind::CommentTok, lx_prepend(identity::<List<u8>>(List::literal(b"/*")), chunk.clone()))
                                    })) as Rc<dyn Fn((List<u8>, List<u8>)) -> (LexKind, (List<u8>, List<u8>))>),
                                    lx_block_comment(BigInt::ZERO, tl(ys.clone()))
                                )
                            } else {
                                map_option(((Rc::new(move |a: (List<u8>, List<u8>)| -> (LexKind, (List<u8>, List<u8>)) {
                                    (LexKind::PunctTok, a.clone())
                                })) as Rc<dyn Fn((List<u8>, List<u8>)) -> (LexKind, (List<u8>, List<u8>))>), lx_punctuation(input.clone()))
                            }
                        }
                    }
                }
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_space (c: u8) -> bool {
    member(identity::<List<u8>>(List::literal(b" \t\n\x0B\x0C\r")), c.clone())
}

pub fn lx_delim (s: List<u8>) -> Option<Delim> {
    if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"("))) {
        Option::Some (Delim::Round)
    } else {
        if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"["))) {
            Option::Some (Delim::Square)
        } else {
            if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"{"))) {
                Option::Some (Delim::Curly)
            } else {
                Option::<Delim>::None
            }
        }
    }
}

pub fn lx_close (x0: Delim) -> List<u8> {
    match x0 {
        Delim::Round => identity::<List<u8>>(List::literal(b")")),
        Delim::Square => identity::<List<u8>>(List::literal(b"]")),
        Delim::Curly => identity::<List<u8>>(List::literal(b"}")),
        _ => panic!("non-exhaustive match")
    }
}

pub fn lx_scan
    (fuel: BigInt, cs: List<u8>, acc: List<Lexeme>,
      stk: List<(Delim, List<Lexeme>)>) -> Option<List<Lexeme>> {
    match crate::Bytes::uncons(cs.clone()) {
        Option::<(u8, List<u8>)>::None => if null(stk.clone()) {
            Option::Some (rev(acc.clone()))
        } else {
            Option::<List<Lexeme>>::None
        },
        Option::Some ((y, ys)) => if fuel.clone() == BigInt::ZERO {
            Option::<List<Lexeme>>::None
        } else {
            if lx_space(y.clone()) {
                lx_scan((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), snd(identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |a: u8| -> bool {
                    lx_space(a.clone())
                })) as Rc<dyn Fn(u8) -> bool>), ys.clone()))), acc.clone(), stk.clone())
            } else {
                match lx_next(cs.clone()) {
                    Option::<(LexKind, (List<u8>, List<u8>))>::None => Option::<List<Lexeme>>::None,
                    Option::Some ((LexKind::NameTok, (s, tail))) => lx_scan((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tail.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::NameTok, identity::<List<u8>>(crate::Bytes::spelling_view(cs.clone(), s.clone()))),
                                     acc.clone())), stk.clone()),
                    Option::Some ((LexKind::LiteralTok, (s, tail))) => lx_scan((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tail.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::LiteralTok, identity::<List<u8>>(crate::Bytes::spelling_view(cs.clone(), s.clone()))),
acc.clone())), stk.clone()),
                    Option::Some ((LexKind::PunctTok, (s, tail))) => match lx_delim(s.clone()) {
                        Option::<Delim>::None => if member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b")")),
        identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"]")),
                                     identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"}")),
                          identity::<List<List<u8>>>(List::nil()))))))), s.clone()) {
                            match crate::Bytes::uncons(stk.clone()) {
                                Option::<((Delim, List<Lexeme>), List<(Delim, List<Lexeme>)>)>::None => Option::<List<Lexeme>>::None,
                                Option::Some (((d, outer), ysa)) => if crate::Bytes::text_equal(s.clone(), lx_close(d.clone())) {
                                    lx_scan((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tail.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (d.clone(), Box::new(rev(acc.clone()))),
     outer.clone())), ysa.clone())
                                } else {
                                    Option::<List<Lexeme>>::None
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        } else {
                            lx_scan((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tail.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, identity::<List<u8>>(crate::Bytes::spelling_view(cs.clone(), s.clone()))),
                                     acc.clone())), stk.clone())
                        },
                        Option::Some (d) => lx_scan((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tail.clone(), identity::<List<Lexeme>>(List::nil()), identity::<List<(Delim, List<Lexeme>)>>(List::cons((d.clone(), acc.clone()),
                           stk.clone()))),
                        _ => panic!("non-exhaustive match")
                    },
                    Option::Some ((LexKind::CommentTok, (_, tail))) => lx_scan((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tail.clone(), acc.clone(), stk.clone()),
                    _ => panic!("non-exhaustive match")
                }
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn lex_text (cs: List<u8>) -> Option<List<Lexeme>> {
    let src = match lx_strip(identity::<List<u8>>(List::literal(b"\xEF\xBB\xBF")), cs.clone()) {
        Option::<List<u8>>::None => cs.clone(),
        Option::Some (rest) => rest.clone(),
        _ => panic!("non-exhaustive match")
    };
    lx_scan(crate::Bytes::text_length(src.clone()), src.clone(), identity::<List<Lexeme>>(List::nil()), identity::<List<(Delim, List<Lexeme>)>>(List::nil()))
}

pub fn token_names (x0: Lexeme) -> List<List<u8>> {
    match x0 {
        Lexeme::Atom (LexKind::NameTok, s) => identity::<List<List<u8>>>(List::cons((if hd(s.clone()) ==
          b'\'' {
            tl(s.clone())
        } else {
            s.clone()
        }), identity::<List<List<u8>>>(List::nil()))),
        Lexeme::Atom (LexKind::LiteralTok, _) => identity::<List<List<u8>>>(List::nil()),
        Lexeme::Atom (LexKind::PunctTok, _) => identity::<List<List<u8>>>(List::nil()),
        Lexeme::Atom (LexKind::CommentTok, _) => identity::<List<List<u8>>>(List::nil()),
        Lexeme::Group (_, p0) => {
            let ts = *p0;
            maps(((Rc::new(move |a: Lexeme| -> List<List<u8>> {
                token_names(a.clone())
            })) as Rc<dyn Fn(Lexeme) -> List<List<u8>>>), ts.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn source_bytes (cs: List<u8>) -> List<u8> {
    identity::<List<u8>>(cs.clone())
}

pub fn source_chars (bs: List<u8>) -> List<u8> {
    identity::<List<u8>>(crate::Bytes::contiguous(bs.clone()))
}

pub fn intern_tokens (tab: Symtab, ts: List<Lexeme>) -> Option<Symtab> {
    fold(
        ((Rc::new(move |s: List<u8>, state: Option<Symtab>| -> Option<Symtab> {
            bind(
                state.clone(),
                (({
                    let s_cap = s.clone();
                    Rc::new(move |t: Symtab| -> Option<Symtab> {
                        map_option(((Rc::new(move |a: (Symtab, u64)| -> Symtab {
                            fst(a.clone())
                        })) as Rc<dyn Fn((Symtab, u64)) -> Symtab>), intern(t.clone(), source_bytes(s_cap.clone())))
                    })
                }) as Rc<dyn Fn(Symtab) -> Option<Symtab>>)
            )
        })) as Rc<dyn Fn(List<u8>, Option<Symtab>) -> Option<Symtab>>),
        identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::nil()),
        maps(((Rc::new(move |a: Lexeme| -> List<List<u8>> {
            token_names(a.clone())
        })) as Rc<dyn Fn(Lexeme) -> List<List<u8>>>), ts.clone()))),
        Option::Some (tab.clone())
    )
}

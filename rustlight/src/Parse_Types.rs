use num_bigint::*;
use num_traits::sign::Signed as _;

use ::std::convert::identity;
use crate::Arith::Num;
use crate::Arith::One;
use crate::Arith::char_of_nat;
use crate::Arith::int_of_nat;
use crate::Arith::nat;
use crate::Arith::nat_of_char;
use crate::Arith::power;
use crate::Arith::suc;
use crate::Arith::uminus_int;
use crate::Bytes::List;
use crate::Euclidean_Rings::divide_nat;
use crate::Euclidean_Rings::modulo_nat;
use crate::Fun::comp;
use crate::Fun::id;
use crate::HOL::Equal;
use crate::Lexer::Delim;
use crate::Lexer::LexKind;
use crate::Lexer::Lexeme;
use crate::Lexer::equal_lex_kind;
use crate::Lexer::lx_escape;
use crate::Lexer::lx_hex;
use crate::Lexer::lx_hex_value;
use crate::Lexer::lx_starts;
use crate::Lexer::source_bytes;
use crate::Lexer::source_chars;
use crate::List::append;
use crate::List::butlast;
use crate::List::drop_while;
use crate::List::filter;
use crate::List::foldl;
use crate::List::hd;
use crate::List::last;
use crate::List::list_all;
use crate::List::list_ex;
use crate::List::mapa;
use crate::List::member;
use crate::List::null;
use crate::List::replicate;
use crate::List::rev;
use crate::List::size_list;
use crate::List::take;
use crate::List::take_while;
use crate::List::tl;
use crate::Map::map_of;
use crate::Option::bind;
use crate::Option::is_none;
use crate::Option::map_option;
use crate::Product_Type::apfst;
use crate::Product_Type::fst;
use crate::Product_Type::snd;
use crate::RL_Ident::Ident;
use crate::RL_Ident::Lt;
use crate::RL_Ident::Mut;
use crate::RL_Ident::PathRef;
use crate::RL_Ident::Symtab;
use crate::RL_Ident::lookup_symbol;
use crate::RL_Ident::spelling;
use crate::RL_Ops::Lit;
use crate::RL_Ops::RangeK;
use crate::RL_Syntax::Bound;
use crate::RL_Syntax::FnSig;
use crate::RL_Syntax::Gparam;
use crate::RL_Syntax::Pat;
use crate::RL_Syntax::Wpred;
use crate::RL_Types::ContainerKind;
use crate::RL_Types::IntTy;
use crate::RL_Types::Ty;
use crate::RustLight::Option;

use std::marker::PhantomData;

use std::rc::Rc;

pub fn whole <A>
    (r: Rc<dyn Fn(List<Lexeme>) -> Option<(A, List<Lexeme>)>>,
      ts: List<Lexeme>) -> Option<A>
where
    A : Clone + 'static
{
    match (*r)(ts.clone()) {
        Option::<(A, List<Lexeme>)>::None => Option::<A>::None,
        Option::Some ((x, xs)) => match crate::Bytes::uncons(xs.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (x.clone()),
            Option::Some ((_, _)) => Option::<A>::None,
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn symbol (tab: Symtab, s: List<u8>) -> Option<u64> {
    lookup_symbol(tab.clone(), source_bytes(s.clone()))
}

pub fn ty_angle_delta (x0: Lexeme) -> (BigInt, BigInt) {
    match x0 {
        Lexeme::Atom (LexKind::PunctTok, s) => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"<"))) {
            (<BigInt as One>::one(), BigInt::ZERO)
        } else {
            if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"<<"))) {
                ((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), BigInt::ZERO)
            } else {
                if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b">"))) {
                    (BigInt::ZERO, <BigInt as One>::one())
                } else {
                    if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b">>"))) {
                        (BigInt::ZERO, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))
                    } else {
                        (BigInt::ZERO, BigInt::ZERO)
                    }
                }
            }
        },
        Lexeme::Atom (LexKind::NameTok, _) => (BigInt::ZERO, BigInt::ZERO),
        Lexeme::Atom (LexKind::LiteralTok, _) => (BigInt::ZERO, BigInt::ZERO),
        Lexeme::Atom (LexKind::CommentTok, _) => (BigInt::ZERO, BigInt::ZERO),
        Lexeme::Group (_, _) => (BigInt::ZERO, BigInt::ZERO),
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_same_atom (x0: Lexeme, x1: Lexeme) -> bool {
    match (x0, x1) {
        (Lexeme::Atom (k, s), Lexeme::Atom (l, v)) => equal_lex_kind(k.clone(), l.clone()) &&
                crate::Bytes::text_equal(s.clone(), v.clone()),
        (Lexeme::Group (_, _), _) => false,
        (_, Lexeme::Group (_, _)) => false,
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_split_aux
    (x1ca: Lexeme, x2ca: BigInt, x3ca: List<Lexeme>,
      xa: List<Lexeme>) -> List<List<Lexeme>> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => identity::<List<List<Lexeme>>>(List::cons(rev(x3ca.clone()),
   identity::<List<List<Lexeme>>>(List::nil()))),
        Option::Some ((y, ys)) => if x2ca.clone() == BigInt::ZERO &&
                                       ty_same_atom(y.clone(), x1ca.clone()) {
            identity::<List<List<Lexeme>>>(List::cons(rev(x3ca.clone()),
     ty_split_aux(x1ca.clone(), BigInt::ZERO, identity::<List<Lexeme>>(List::nil()), ys.clone())))
        } else {
            match ty_angle_delta(y.clone()) {
                (a, b) => ty_split_aux(x1ca.clone(), (match ((x2ca.clone() +
                       a.clone()).clone(), b.clone().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), identity::<List<Lexeme>>(List::cons(y.clone(),
                           x3ca.clone())), ys.clone()),
                _ => panic!("non-exhaustive match")
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_parts (sep: Lexeme, ts: List<Lexeme>) -> List<List<Lexeme>> {
    ty_split_aux(sep.clone(), BigInt::ZERO, identity::<List<Lexeme>>(List::nil()), ts.clone())
}

pub fn ty_sym (x: List<u8>) -> Lexeme {
    Lexeme::Atom (LexKind::PunctTok, x.clone())
}

pub fn ty_csv (ts: List<Lexeme>) -> List<List<Lexeme>> {
    let ps = ty_parts(ty_sym(identity::<List<u8>>(List::literal(b","))), ts.clone());
    if null(last(ps.clone())) {
        butlast(ps.clone())
    } else {
        ps.clone()
    }
}

pub fn ty_sum (xa: List<BigInt>) -> BigInt {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(BigInt, List<BigInt>)>::None => BigInt::ZERO,
        Option::Some ((y, ys)) => y.clone() + ty_sum(ys.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_node_count (x0: Lexeme) -> BigInt {
    match x0 {
        Lexeme::Atom (_, _) => <BigInt as One>::one(),
        Lexeme::Group (_, p0) => {
            let ts = *p0;
            suc(ty_sum(mapa(((Rc::new(move |a: Lexeme| -> BigInt {
                ty_node_count(a.clone())
            })) as Rc<dyn Fn(Lexeme) -> BigInt>), ts.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_fuel (ts: List<Lexeme>) -> BigInt {
    (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) *
    suc(ty_sum(mapa(((Rc::new(move |a: Lexeme| -> BigInt {
        ty_node_count(a.clone())
    })) as Rc<dyn Fn(Lexeme) -> BigInt>), ts.clone())))
}

pub fn literal_line_endings (xa: List<u8>) -> List<u8> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(u8, List<u8>)>::None => identity::<List<u8>>(List::nil()),
        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(u8, List<u8>)>::None => identity::<List<u8>>(List::cons(y.clone(), identity::<List<u8>>(List::nil()))),
            Option::Some ((ya, ysa)) => if y.clone() == b'\r' &&
     ya.clone() == b'\n' {
                identity::<List<u8>>(List::cons(ya.clone(), literal_line_endings(ysa.clone())))
            } else {
                identity::<List<u8>>(List::cons(y.clone(), literal_line_endings(identity::<List<u8>>(List::cons(ya.clone(), ysa.clone())))))
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn int_types () -> List<(List<u8>, IntTy)> {
    identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"u8")), IntTy::U8),
  identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"u16")), IntTy::U16),
identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"u32")), IntTy::U32),
                                      identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"u64")), IntTy::U64),
                                    identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"u128")), IntTy::U128),
                                  identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"usize")), IntTy::Usize),
                                identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"i8")), IntTy::I8),
                              identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"i16")), IntTy::I16),
                            identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"i32")), IntTy::I32),
                          identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"i64")), IntTy::I64),
                        identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"i128")), IntTy::I128),
                      identity::<List<(List<u8>, IntTy)>>(List::cons((identity::<List<u8>>(List::literal(b"isize")), IntTy::Isize),
                    identity::<List<(List<u8>, IntTy)>>(List::nil())))))))))))))))))))))))))
}

pub fn decode_integer (s: List<u8>) -> Option<(BigInt, Option<IntTy>)> {
    match fst(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), s.clone()))) {
        prefix => match if crate::Bytes::text_equal(prefix.clone(), identity::<List<u8>>(List::literal(b"0x"))) {
            (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[16]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })
        } else {
            if crate::Bytes::text_equal(prefix.clone(), identity::<List<u8>>(List::literal(b"0o"))) {
                (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[8]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })
            } else {
                if crate::Bytes::text_equal(prefix.clone(), identity::<List<u8>>(List::literal(b"0b"))) {
                    (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })
                } else {
                    (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[10]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })
                }
            }
        } {
            radix => match if radix.clone() ==
                                (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[10]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) {
                s.clone()
            } else {
                snd(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), s.clone())))
            } {
                text => match fst(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split(radix.clone(), identity::<List<u8>>(List::literal(b"0123456789abcdef"))))) {
                    allowed => match (({
                        let radix_cap = radix.clone();
                        let allowed_cap = allowed.clone();
                        Rc::new(move |c: u8| -> bool {
                            member(allowed_cap.clone(), c.clone()) ||
                              radix_cap.clone() ==
                                (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[16]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) &&
                                member(identity::<List<u8>>(List::literal(b"ABCDEF")), c.clone())
                        })
                    }) as Rc<dyn Fn(u8) -> bool>) {
                        is_digit => match identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(
                            (({
                                let is_digit_cap = is_digit.clone();
                                Rc::new(move |c: u8| -> bool {
                                    (*is_digit_cap)(c.clone()) ||
                                      c.clone() == b'_'
                                })
                            }) as Rc<dyn Fn(u8) -> bool>),
                            text.clone()
                        )) {
                            (digits, suffix) => {
                                let n = foldl(
                                    (({
                                        let radix_cap = radix.clone();
Rc::new(move |v: BigInt, c: u8| -> BigInt {
    v.clone() * radix_cap.clone() + lx_hex_value(c.clone())
})
                                    }) as Rc<dyn Fn(BigInt, u8) -> BigInt>),
                                    BigInt::ZERO,
                                    filter(is_digit.clone(), digits.clone())
                                );
                                if ! list_ex(is_digit.clone(), digits.clone()) {
                                    Option::<(BigInt, Option<IntTy>)>::None
                                } else {
                                    if crate::Bytes::text_equal(suffix.clone(), identity::<List<u8>>(List::nil())) {
                                        Option::Some ((int_of_nat(n.clone()), Option::<IntTy>::None))
                                    } else {
                                        map_option(
    (({
        let n_cap = n.clone();
        Rc::new(move |t: IntTy| -> (BigInt, Option<IntTy>) {
            (int_of_nat(n_cap.clone()), Option::Some (t.clone()))
        })
    }) as Rc<dyn Fn(IntTy) -> (BigInt, Option<IntTy>)>),
    map_of(int_types(), suffix.clone())
)
                                    }
                                }
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        _ => panic!("non-exhaustive match")
                    },
                    _ => panic!("non-exhaustive match")
                },
                _ => panic!("non-exhaustive match")
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn continuation_space (c: u8) -> bool {
    member(identity::<List<u8>>(List::literal(b" \t\n\r")), c.clone())
}

pub fn utf8_chars (n: BigInt) -> List<u8> {
    if n.clone() <
         (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[128]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) {
        identity::<List<u8>>(List::cons(char_of_nat(n.clone()), identity::<List<u8>>(List::nil())))
    } else {
        {
            let cont = (({
                let n_cap = n.clone();
                Rc::new(move |shift: BigInt| -> u8 {
                    char_of_nat((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[128]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) +
                                  modulo_nat(divide_nat(n_cap.clone(), power((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[64]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), shift.clone())), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[64]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })))
                })
            }) as Rc<dyn Fn(BigInt) -> u8>);
            if n.clone() <
                 (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[8, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) {
                identity::<List<u8>>(List::cons(char_of_nat((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[192]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) +
                      divide_nat(n.clone(), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[64]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))), identity::<List<u8>>(List::cons((*cont)(BigInt::ZERO), identity::<List<u8>>(List::nil())))))
            } else {
                if n.clone() <
                     (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[1, 0, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) {
                    identity::<List<u8>>(List::cons(char_of_nat((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[224]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) +
                          divide_nat(n.clone(), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[16, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))), identity::<List<u8>>(List::cons((*cont)(<BigInt as One>::one()), identity::<List<u8>>(List::cons((*cont)(BigInt::ZERO), identity::<List<u8>>(List::nil())))))))
                } else {
                    identity::<List<u8>>(List::cons(char_of_nat((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[240]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) +
                          divide_nat(n.clone(), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4, 0, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))), identity::<List<u8>>(List::cons((*cont)((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })), identity::<List<u8>>(List::cons((*cont)(<BigInt as One>::one()), identity::<List<u8>>(List::cons((*cont)(BigInt::ZERO), identity::<List<u8>>(List::nil())))))))))
                }
            }
        }
    }
}

pub fn escaped_chars
    (fuel: BigInt, bytes: bool, text: List<u8>) -> Option<List<u8>> {
    if fuel.clone() == BigInt::ZERO {
        if crate::Bytes::text_equal(text.clone(), identity::<List<u8>>(List::nil())) {
            Option::Some (identity::<List<u8>>(List::nil()))
        } else {
            Option::<List<u8>>::None
        }
    } else {
        match crate::Bytes::uncons(text.clone()) {
            Option::<(u8, List<u8>)>::None => Option::Some (identity::<List<u8>>(List::nil())),
            Option::Some ((y, ys)) => if ! (y.clone() == b'\\') {
                map_option((({
                    let y_cap = y.clone();
                    Rc::new(move |a: List<u8>| -> List<u8> {
                        identity::<List<u8>>(List::cons(y_cap.clone(),
       a.clone()))
                    })
                }) as Rc<dyn Fn(List<u8>) -> List<u8>>), escaped_chars((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), bytes.clone(), ys.clone()))
            } else {
                bind(
                    lx_escape(bytes.clone(), b'"', ys.clone()),
                    (({
                        let bytes_cap = bytes.clone();
                        let fuel_cap = fuel.clone();
                        Rc::new(move |a: (List<u8>, List<u8>)| -> Option<List<u8>> {
                            match a.clone() {
                                (part, tail) => match crate::Bytes::uncons(part.clone()) {
                                    Option::<(u8, List<u8>)>::None => {
                                        let value = foldl(
    ((Rc::new(move |n: BigInt, d: u8| -> BigInt {
        (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[16]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) *
          n.clone() +
          lx_hex_value(d.clone())
    })) as Rc<dyn Fn(BigInt, u8) -> BigInt>),
    BigInt::ZERO,
    filter(((Rc::new(move |aa: u8| -> bool {
        lx_hex(aa.clone())
    })) as Rc<dyn Fn(u8) -> bool>), part.clone())
);
map_option((({
    let value_cap = value.clone();
    Rc::new(move |aa: List<u8>| -> List<u8> {
        append(utf8_chars(value_cap.clone()), aa.clone())
    })
}) as Rc<dyn Fn(List<u8>) -> List<u8>>), escaped_chars((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), bytes_cap.clone(), tail.clone()))
                                    },
                                    Option::Some ((ya, ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                                        Option::<(u8, List<u8>)>::None => if ya.clone() ==
                                       b'\n' {
    escaped_chars((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), bytes_cap.clone(), snd(identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |aa: u8| -> bool {
        continuation_space(aa.clone())
    })) as Rc<dyn Fn(u8) -> bool>), tail.clone()))))
} else {
    bind(
        map_of(identity::<List<(u8, u8)>>(List::cons((b'n', b'\n'),
    identity::<List<(u8, u8)>>(List::cons((b'r', b'\r'),
                                 identity::<List<(u8, u8)>>(List::cons((b't', b'\t'),
                      identity::<List<(u8, u8)>>(List::cons((b'0', b'\0'),
           identity::<List<(u8, u8)>>(List::cons((b'\'', b'\''),
identity::<List<(u8, u8)>>(List::cons((b'"', b'"'),
                             identity::<List<(u8, u8)>>(List::cons((b'\\', b'\\'),
                  identity::<List<(u8, u8)>>(List::nil()))))))))))))))), ya.clone()),
        (({
            let tail_cap = tail.clone();
            let bytes_capa = bytes_cap.clone();
            let fuel_capa = fuel_cap.clone();
            Rc::new(move |value: u8| -> Option<List<u8>> {
                map_option((({
                    let value_cap = value.clone();
                    Rc::new(move |aa: List<u8>| -> List<u8> {
                        identity::<List<u8>>(List::cons(value_cap.clone(),
       aa.clone()))
                    })
                }) as Rc<dyn Fn(List<u8>) -> List<u8>>), escaped_chars((match (fuel_capa.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), bytes_capa.clone(), tail_cap.clone()))
            })
        }) as Rc<dyn Fn(u8) -> Option<List<u8>>>)
    )
},
Option::Some ((yb, ysb)) => match crate::Bytes::uncons(ysb.clone()) {
    Option::<(u8, List<u8>)>::None => escaped_chars((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), bytes_cap.clone(), snd(identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |aa: u8| -> bool {
        continuation_space(aa.clone())
    })) as Rc<dyn Fn(u8) -> bool>), tail.clone())))),
    Option::Some ((yaa, ysc)) => match crate::Bytes::uncons(ysc.clone()) {
        Option::<(u8, List<u8>)>::None => map_option((({
            let ya_cap = yaa.clone();
            let y_cap = yb.clone();
            Rc::new(move |aa: List<u8>| -> List<u8> {
                identity::<List<u8>>(List::cons(char_of_nat((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[16]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) *
                      lx_hex_value(y_cap.clone()) +
                      lx_hex_value(ya_cap.clone())),
                                       aa.clone()))
            })
        }) as Rc<dyn Fn(List<u8>) -> List<u8>>), escaped_chars((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), bytes_cap.clone(), tail.clone())),
        Option::Some ((_, _)) => {
            let value = foldl(
                ((Rc::new(move |n: BigInt, d: u8| -> BigInt {
                    (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[16]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) *
                      n.clone() +
                      lx_hex_value(d.clone())
                })) as Rc<dyn Fn(BigInt, u8) -> BigInt>),
                BigInt::ZERO,
                filter(((Rc::new(move |aa: u8| -> bool {
                    lx_hex(aa.clone())
                })) as Rc<dyn Fn(u8) -> bool>), part.clone())
            );
            map_option((({
                let value_cap = value.clone();
                Rc::new(move |aa: List<u8>| -> List<u8> {
                    append(utf8_chars(value_cap.clone()), aa.clone())
                })
            }) as Rc<dyn Fn(List<u8>) -> List<u8>>), escaped_chars((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), bytes_cap.clone(), tail.clone()))
        },
        _ => panic!("non-exhaustive match")
    },
    _ => panic!("non-exhaustive match")
},
_ => panic!("non-exhaustive match")
                                    },
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((List<u8>, List<u8>)) -> Option<List<u8>>>)
                )
            },
            _ => panic!("non-exhaustive match")
        }
    }
}

pub fn utf8_scalar (text: List<u8>) -> Option<BigInt> {
    match crate::Bytes::uncons(mapa(((Rc::new(move |a: u8| -> BigInt {
        nat_of_char(a.clone())
    })) as Rc<dyn Fn(u8) -> BigInt>), text.clone())) {
        Option::<(BigInt, List<BigInt>)>::None => Option::<BigInt>::None,
        Option::Some ((y, ys)) => match if y.clone() <
     (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[128]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) {
            (BigInt::ZERO, (y.clone(), BigInt::ZERO))
        } else {
            if (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[192]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) <=
                 y.clone() &&
                 y.clone() <
                   (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[224]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) {
                (<BigInt as One>::one(), ((match (y.clone().clone(), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[192]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }).clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[128]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })))
            } else {
                if (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[224]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) <=
                     y.clone() &&
                     y.clone() <
                       (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[240]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) {
                    ((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), ((match (y.clone().clone(), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[224]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }).clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[8, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })))
                } else {
                    if (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[240]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) <=
                         y.clone() &&
                         y.clone() <
                           (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[248]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) {
                        ((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[3]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), ((match (y.clone().clone(), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[240]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }).clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[1, 0, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })))
                    } else {
                        ((match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }), (BigInt::ZERO, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[17, 0, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })))
                    }
                }
            }
        } {
            (remaining, (initial, minimum)) => {
                let value = foldl(
                    ((Rc::new(move |n: BigInt, b: BigInt| -> BigInt {
                        (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[64]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) *
                          n.clone() +
                          (match (b.clone().clone(), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[128]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }).clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } })
                    })) as Rc<dyn Fn(BigInt, BigInt) -> BigInt>),
                    initial.clone(),
                    ys.clone()
                );
                if size_list(ys.clone()) == remaining.clone() &&
                (list_all(
                    ((Rc::new(move |b: BigInt| -> bool {
                        (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[128]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) <=
                          b.clone() &&
                          b.clone() <
                            (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[192]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })
                    })) as Rc<dyn Fn(BigInt) -> bool>),
                    ys.clone()
                ) &&
                (minimum.clone() <= value.clone() &&
                  (value.clone() <
                     (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[17, 0, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) &&
                    (value.clone() <
                       (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[216, 0]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) ||
                      (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[223, 255]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }) <
                        value.clone())))) {
                    Option::Some (value.clone())
                } else {
                    Option::<BigInt>::None
                }
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn string_lit (bytes: bool, text: List<u8>) -> Lit {
    (*(if bytes.clone() {
        ((Rc::new(move |a: List<u8>| -> Lit {
            Lit::LByteStr (a.clone())
        })) as Rc<dyn Fn(List<u8>) -> Lit>)
    } else {
        ((Rc::new(move |a: List<u8>| -> Lit {
            Lit::LStr (a.clone())
        })) as Rc<dyn Fn(List<u8>) -> Lit>)
    }))(source_bytes(text.clone()))
}

pub fn read_literal_text (text: List<u8>) -> Option<Lit> {
    let bytes = crate::Bytes::text_equal(fst(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split(<BigInt as One>::one(), text.clone()))), identity::<List<u8>>(List::literal(b"b")));
    let xs = if bytes.clone() {
        tl(text.clone())
    } else {
        text.clone()
    };
    match crate::Bytes::uncons(xs.clone()) {
        Option::<(u8, List<u8>)>::None => Option::<Lit>::None,
        Option::Some ((y, ys)) => if y.clone() == b'"' || y.clone() == b'\'' {
            bind(
                escaped_chars(crate::Bytes::text_length(ys.clone()), bytes.clone(), literal_line_endings(butlast(ys.clone()))),
                (({
                    let bytes_cap = bytes.clone();
                    let y_cap = y.clone();
                    Rc::new(move |chars: List<u8>| -> Option<Lit> {
                        if y_cap.clone() == b'"' {
                            Option::Some (string_lit(bytes_cap.clone(), chars.clone()))
                        } else {
                            if bytes_cap.clone() {
                                match crate::Bytes::uncons(chars.clone()) {
                                    Option::<(u8, List<u8>)>::None => Option::<Lit>::None,
                                    Option::Some ((ya, ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                                        Option::<(u8, List<u8>)>::None => Option::Some (Lit::LByte (ya.clone())),
Option::Some ((_, _)) => Option::<Lit>::None,
_ => panic!("non-exhaustive match")
                                    },
                                    _ => panic!("non-exhaustive match")
                                }
                            } else {
                                map_option(((Rc::new(move |a: BigInt| -> Lit {
                                    Lit::LChar (a.clone())
                                })) as Rc<dyn Fn(BigInt) -> Lit>), utf8_scalar(chars.clone()))
                            }
                        }
                    })
                }) as Rc<dyn Fn(List<u8>) -> Option<Lit>>)
            )
        } else {
            if y.clone() == b'r' {
                match identity::<(List<u8>, List<u8>)>(crate::Bytes::byte_span(((Rc::new(move |a: u8| -> bool {
                    b'#' == a.clone()
                })) as Rc<dyn Fn(u8) -> bool>), ys.clone())) {
                    (hashes, contents) => if lx_starts(((Rc::new(move |a: u8| -> bool {
                        b'"' == a.clone()
                    })) as Rc<dyn Fn(u8) -> bool>), contents.clone()) {
                        Option::Some (string_lit(bytes.clone(), literal_line_endings(fst(identity::<(List<u8>, List<u8>)>(crate::Bytes::text_split((match ((match (crate::Bytes::text_length(contents.clone()).clone(), crate::Bytes::text_length(hashes.clone()).clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }).clone(), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }).clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tl(contents.clone())))))))
                    } else {
                        Option::<Lit>::None
                    },
                    _ => panic!("non-exhaustive match")
                }
            } else {
                map_option(
                    ((Rc::new(move |a: (BigInt, Option<IntTy>)| -> Lit {
                        match a.clone() {
                            (aa, b) => Lit::LInt (aa.clone(), b.clone()),
                            _ => panic!("non-exhaustive match")
                        }
                    })) as Rc<dyn Fn((BigInt, Option<IntTy>)) -> Lit>),
                    decode_integer(text.clone())
                )
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_lit (tok: Lexeme) -> Option<Lit> {
    match tok.clone() {
        Lexeme::Atom (LexKind::NameTok, s) => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"true"))) {
            Option::Some (Lit::LBool (true))
        } else {
            if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"false"))) {
                Option::Some (Lit::LBool (false))
            } else {
                Option::<Lit>::None
            }
        },
        Lexeme::Atom (LexKind::LiteralTok, s) => read_literal_text(s.clone()),
        Lexeme::Atom (LexKind::PunctTok, _) => Option::<Lit>::None,
        Lexeme::Atom (LexKind::CommentTok, _) => Option::<Lit>::None,
        Lexeme::Group (Delim::Round, p0) => {
            let list = *p0;
            match crate::Bytes::uncons(list.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Lit::LUnit),
                Option::Some ((_, _)) => Option::<Lit>::None,
                _ => panic!("non-exhaustive match")
            }
        },
        Lexeme::Group (Delim::Square, _) => Option::<Lit>::None,
        Lexeme::Group (Delim::Curly, _) => Option::<Lit>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn take_mut (xa: List<Lexeme>) -> (Mut, List<Lexeme>) {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => (Mut::Shared, identity::<List<Lexeme>>(List::nil())),
        Option::Some ((Lexeme::Atom (LexKind::NameTok, x2a), ys)) => if crate::Bytes::text_equal(x2a.clone(), identity::<List<u8>>(List::literal(b"mut"))) {
            (Mut::Mut, ys.clone())
        } else {
            (Mut::Shared, identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::NameTok, x2a.clone()),
             ys.clone())))
        },
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, x2a), ys)) => (Mut::Shared, identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::LiteralTok, x2a.clone()),
                                 ys.clone()))),
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, x2a), ys)) => (Mut::Shared, identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x2a.clone()),
                               ys.clone()))),
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, x2a), ys)) => (Mut::Shared, identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::CommentTok, x2a.clone()),
                                 ys.clone()))),
        Option::Some ((Lexeme::Group (x3a, p0), ys)) => {
            let x2ea = *p0;
            (Mut::Shared, identity::<List<Lexeme>>(List::cons(Lexeme::Group (x3a.clone(), Box::new(x2ea.clone())),
             ys.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_ident (s: List<u8>) -> bool {
    ! crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::nil())) &&
      (! member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"_")),
     identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"r#_")),
                                  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"r#self")),
                       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"r#Self")),
            identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"r#super")),
 identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"r#crate")),
                              identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"as")),
                   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"async")),
        identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"await")),
                                     identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"break")),
                          identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"const")),
               identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"continue")),
    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"dyn")),
                                 identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"else")),
                      identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"enum")),
           identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"extern")),
identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"false")),
                             identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"fn")),
                  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"for")),
       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"if")),
                                    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"impl")),
                         identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"in")),
              identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"let")),
   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"loop")),
                                identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"match")),
                     identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"mod")),
          identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"move")),
                                       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"mut")),
                            identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"pub")),
                 identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"ref")),
      identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"return")),
                                   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"static")),
                        identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"struct")),
             identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"trait")),
  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"true")),
                               identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"type")),
                    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"unsafe")),
         identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"use")),
                                      identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"where")),
                           identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"while")),
                identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"abstract")),
     identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"become")),
                                  identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"box")),
                       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"do")),
            identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"final")),
 identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"gen")),
                              identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"macro")),
                   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"override")),
        identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"priv")),
                                     identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"try")),
                          identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"typeof")),
               identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"unsized")),
    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"virtual")),
                                 identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"yield")),
                      identity::<List<List<u8>>>(List::nil()))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))), s.clone()) &&
        ! (hd(s.clone()) == b'\''))
}

pub fn decl_name (n: List<u8>) -> bool {
    ty_ident(n.clone()) &&
      ! member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"self")),
    identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Self")),
                                 identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"crate")),
                      identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"super")),
           identity::<List<List<u8>>>(List::nil()))))))))), n.clone())
}

pub fn qualified_type
    (names: List<List<u8>>, path: List<u64>, args: List<Ty>) -> Ty {
    match crate::Bytes::uncons(args.clone()) {
        Option::<(Ty, List<Ty>)>::None => Ty::TyAdt (PathRef::PathRef (path.clone(), Option::<List<u64>>::None), Box::new(args.clone())),
        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Ty, List<Ty>)>::None => {
                let segments = if <List<List<u8>> as Equal>::equal(take(<BigInt as One>::one(), names.clone()), identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::nil()),
                     identity::<List<List<u8>>>(List::nil())))) {
                    tl(names.clone())
                } else {
                    names.clone()
                };
                if <List<List<u8>> as Equal>::equal(segments.clone(), identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"std")),
                   identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"boxed")),
        identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Box")),
                                     identity::<List<List<u8>>>(List::nil())))))))) {
                    Ty::TyContainer (path.clone(), ContainerKind::CBox, Box::new(y.clone()))
                } else {
                    if <List<List<u8>> as Equal>::equal(segments.clone(), identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"std")),
                       identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"rc")),
            identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"Rc")),
 identity::<List<List<u8>>>(List::nil())))))))) {
                        Ty::TyContainer (path.clone(), ContainerKind::CRc, Box::new(y.clone()))
                    } else {
                        if <List<List<u8>> as Equal>::equal(segments.clone(), identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"std")),
                           identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"marker")),
                identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"PhantomData")),
     identity::<List<List<u8>>>(List::nil())))))))) {
                            Ty::TyContainer (path.clone(), ContainerKind::CPhantom, Box::new(y.clone()))
                        } else {
                            Ty::TyAdt (PathRef::PathRef (path.clone(), Option::<List<u64>>::None), Box::new(args.clone()))
                        }
                    }
                }
            },
            Option::Some ((_, _)) => Ty::TyAdt (PathRef::PathRef (path.clone(), Option::<List<u64>>::None), Box::new(args.clone())),
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn path_names (tab: Symtab, ns: List<u64>) -> List<List<u8>> {
    mapa(
        (({
            let tab_cap = tab.clone();
            Rc::new(move |n: u64| -> List<u8> {
                source_chars(
                    match spelling(tab_cap.clone(), n.clone()) {
                        Option::<List<u8>>::None => identity::<List<u8>>(List::nil()),
                        Option::Some (a) => id(a.clone()),
                        _ => panic!("non-exhaustive match")
                    }
                )
            })
        }) as Rc<dyn Fn(u64) -> List<u8>>),
        ns.clone()
    )
}

pub fn named_type (s: List<u8>, path: List<u64>, args: List<Ty>) -> Ty {
    match crate::Bytes::uncons(args.clone()) {
        Option::<(Ty, List<Ty>)>::None => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"bool"))) {
            Ty::TyBool
        } else {
            if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"Self"))) {
                Ty::TySelf
            } else {
                if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"BigInt"))) {
                    Ty::TyBigInt
                } else {
                    if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"str"))) {
                        Ty::TyStr
                    } else {
                        match map_of(int_types(), s.clone()) {
                            Option::<IntTy>::None => Ty::TyAdt (PathRef::PathRef (path.clone(), Option::<List<u64>>::None), Box::new(identity::<List<Ty>>(List::nil()))),
                            Option::Some (a) => Ty::TyInt (a.clone()),
                            _ => panic!("non-exhaustive match")
                        }
                    }
                }
            }
        },
        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Ty, List<Ty>)>::None => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"Box"))) {
                Ty::TyContainer (path.clone(), ContainerKind::CBox, Box::new(y.clone()))
            } else {
                if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"Rc"))) {
                    Ty::TyContainer (path.clone(), ContainerKind::CRc, Box::new(y.clone()))
                } else {
                    if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"PhantomData"))) {
                        Ty::TyContainer (path.clone(), ContainerKind::CPhantom, Box::new(y.clone()))
                    } else {
                        Ty::TyAdt (PathRef::PathRef (path.clone(), Option::<List<u64>>::None), Box::new(identity::<List<Ty>>(List::cons(y.clone(),
       identity::<List<Ty>>(List::nil())))))
                    }
                }
            },
            Option::Some ((_, _)) => Ty::TyAdt (PathRef::PathRef (path.clone(), Option::<List<u64>>::None), Box::new(args.clone())),
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn path_type (tab: Symtab, path: List<u64>, args: List<Ty>) -> Ty {
    let names = path_names(tab.clone(), path.clone());
    match crate::Bytes::uncons(names.clone()) {
        Option::<(List<u8>, List<List<u8>>)>::None => qualified_type(names.clone(), path.clone(), args.clone()),
        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(List<u8>, List<List<u8>>)>::None => named_type(y.clone(), path.clone(), args.clone()),
            Option::Some ((_, _)) => qualified_type(names.clone(), path.clone(), args.clone()),
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn path_segments
    (x1pa: Symtab, xa: List<Lexeme>) -> Option<(List<u64>, List<Lexeme>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::<(List<u64>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Atom (LexKind::NameTok, x5a), ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => map_option(
                ((Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                    (identity::<List<u64>>(List::cons(n.clone(),
     identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::nil()))
                })) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                if ty_ident(x5a.clone()) {
                    symbol(x1pa.clone(), x5a.clone())
                } else {
                    Option::<u64>::None
                }
            ),
            Option::Some ((Lexeme::Atom (LexKind::NameTok, x4a), ysa)) => map_option(
                (({
                    let ys_cap = ysa.clone();
                    let x4a_cap = x4a.clone();
                    Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                        (identity::<List<u64>>(List::cons(n.clone(),
         identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::NameTok, x4a_cap.clone()),
                                  ys_cap.clone())))
                    })
                }) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                if ty_ident(x5a.clone()) {
                    symbol(x1pa.clone(), x5a.clone())
                } else {
                    Option::<u64>::None
                }
            ),
            Option::Some ((Lexeme::Atom (LexKind::LiteralTok, x4a), ysa)) => map_option(
                (({
                    let ys_cap = ysa.clone();
                    let x4a_cap = x4a.clone();
                    Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                        (identity::<List<u64>>(List::cons(n.clone(),
         identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::LiteralTok, x4a_cap.clone()),
                                  ys_cap.clone())))
                    })
                }) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                if ty_ident(x5a.clone()) {
                    symbol(x1pa.clone(), x5a.clone())
                } else {
                    Option::<u64>::None
                }
            ),
            Option::Some ((Lexeme::Atom (LexKind::PunctTok, x4a), ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => map_option(
                    (({
                        let x4a_cap = x4a.clone();
                        Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                            (identity::<List<u64>>(List::cons(n.clone(),
             identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a_cap.clone()),
                                      identity::<List<Lexeme>>(List::nil()))))
                        })
                    }) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                    if ty_ident(x5a.clone()) {
                        symbol(x1pa.clone(), x5a.clone())
                    } else {
                        Option::<u64>::None
                    }
                ),
                Option::Some ((Lexeme::Atom (LexKind::NameTok, x3a), ysb)) => if crate::Bytes::text_equal(x4a.clone(), identity::<List<u8>>(List::literal(b"::"))) {
                    bind(
                        if ty_ident(x5a.clone()) {
                            symbol(x1pa.clone(), x5a.clone())
                        } else {
                            Option::<u64>::None
                        },
                        (({
                            let ys_cap = ysb.clone();
                            let x3a_cap = x3a.clone();
                            let x1pa_cap = x1pa.clone();
                            Rc::new(move |n: u64| -> Option<(List<u64>, List<Lexeme>)> {
                                bind(
                                    path_segments(x1pa_cap.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::NameTok, x3a_cap.clone()),
               ys_cap.clone()))),
                                    (({
                                        let n_cap = n.clone();
Rc::new(move |a: (List<u64>, List<Lexeme>)| -> Option<(List<u64>, List<Lexeme>)> {
    match a.clone() {
        (ns, rest) => Option::Some ((identity::<List<u64>>(List::cons(n_cap.clone(),
                     ns.clone())), rest.clone())),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((List<u64>, List<Lexeme>)) -> Option<(List<u64>, List<Lexeme>)>>)
                                )
                            })
                        }) as Rc<dyn Fn(u64) -> Option<(List<u64>, List<Lexeme>)>>)
                    )
                } else {
                    map_option(
                        (({
                            let ys_cap = ysb.clone();
                            let x3a_cap = x3a.clone();
                            let x4a_cap = x4a.clone();
                            Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                                (identity::<List<u64>>(List::cons(n.clone(),
                 identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a_cap.clone()),
  identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::NameTok, x3a_cap.clone()),
                             ys_cap.clone())))))
                            })
                        }) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                        if ty_ident(x5a.clone()) {
                            symbol(x1pa.clone(), x5a.clone())
                        } else {
                            Option::<u64>::None
                        }
                    )
                },
                Option::Some ((Lexeme::Atom (LexKind::LiteralTok, x3a), ysb)) => map_option(
                    (({
                        let ys_cap = ysb.clone();
                        let x3a_cap = x3a.clone();
                        let x4a_cap = x4a.clone();
                        Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                            (identity::<List<u64>>(List::cons(n.clone(),
             identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a_cap.clone()),
                                      identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::LiteralTok, x3a_cap.clone()),
                         ys_cap.clone())))))
                        })
                    }) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                    if ty_ident(x5a.clone()) {
                        symbol(x1pa.clone(), x5a.clone())
                    } else {
                        Option::<u64>::None
                    }
                ),
                Option::Some ((Lexeme::Atom (LexKind::PunctTok, x3a), ysb)) => map_option(
                    (({
                        let ys_cap = ysb.clone();
                        let x3a_cap = x3a.clone();
                        let x4a_cap = x4a.clone();
                        Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                            (identity::<List<u64>>(List::cons(n.clone(),
             identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a_cap.clone()),
                                      identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x3a_cap.clone()),
                         ys_cap.clone())))))
                        })
                    }) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                    if ty_ident(x5a.clone()) {
                        symbol(x1pa.clone(), x5a.clone())
                    } else {
                        Option::<u64>::None
                    }
                ),
                Option::Some ((Lexeme::Atom (LexKind::CommentTok, x3a), ysb)) => map_option(
                    (({
                        let ys_cap = ysb.clone();
                        let x3a_cap = x3a.clone();
                        let x4a_cap = x4a.clone();
                        Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                            (identity::<List<u64>>(List::cons(n.clone(),
             identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a_cap.clone()),
                                      identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::CommentTok, x3a_cap.clone()),
                         ys_cap.clone())))))
                        })
                    }) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                    if ty_ident(x5a.clone()) {
                        symbol(x1pa.clone(), x5a.clone())
                    } else {
                        Option::<u64>::None
                    }
                ),
                Option::Some ((Lexeme::Group (x4ia, p0), ysb)) => {
                    let x3ja = *p0;
                    map_option(
                        (({
                            let ys_cap = ysb.clone();
                            let x3ja_cap = x3ja.clone();
                            let x4ia_cap = x4ia.clone();
                            let x4a_cap = x4a.clone();
                            Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                                (identity::<List<u64>>(List::cons(n.clone(),
                 identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::PunctTok, x4a_cap.clone()),
  identity::<List<Lexeme>>(List::cons(Lexeme::Group (x4ia_cap.clone(), Box::new(x3ja_cap.clone())),
                             ys_cap.clone())))))
                            })
                        }) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                        if ty_ident(x5a.clone()) {
                            symbol(x1pa.clone(), x5a.clone())
                        } else {
                            Option::<u64>::None
                        }
                    )
                },
                _ => panic!("non-exhaustive match")
            },
            Option::Some ((Lexeme::Atom (LexKind::CommentTok, x4a), ysa)) => map_option(
                (({
                    let ys_cap = ysa.clone();
                    let x4a_cap = x4a.clone();
                    Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                        (identity::<List<u64>>(List::cons(n.clone(),
         identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::CommentTok, x4a_cap.clone()),
                                  ys_cap.clone())))
                    })
                }) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                if ty_ident(x5a.clone()) {
                    symbol(x1pa.clone(), x5a.clone())
                } else {
                    Option::<u64>::None
                }
            ),
            Option::Some ((Lexeme::Group (x4ea, p0), ysa)) => {
                let x3ea = *p0;
                map_option(
                    (({
                        let ys_cap = ysa.clone();
                        let x3ea_cap = x3ea.clone();
                        let x4ea_cap = x4ea.clone();
                        Rc::new(move |n: u64| -> (List<u64>, List<Lexeme>) {
                            (identity::<List<u64>>(List::cons(n.clone(),
             identity::<List<u64>>(List::nil()))), identity::<List<Lexeme>>(List::cons(Lexeme::Group (x4ea_cap.clone(), Box::new(x3ea_cap.clone())),
                                      ys_cap.clone())))
                        })
                    }) as Rc<dyn Fn(u64) -> (List<u64>, List<Lexeme>)>),
                    if ty_ident(x5a.clone()) {
                        symbol(x1pa.clone(), x5a.clone())
                    } else {
                        Option::<u64>::None
                    }
                )
            },
            _ => panic!("non-exhaustive match")
        },
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<(List<u64>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => Option::<(List<u64>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<(List<u64>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Group (_, _), _)) => Option::<(List<u64>, List<Lexeme>)>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_path
    (x1fa: Symtab, xa: List<Lexeme>) -> Option<(List<u64>, List<Lexeme>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => path_segments(x1fa.clone(), identity::<List<Lexeme>>(List::nil())),
        Option::Some ((Lexeme::Atom (LexKind::NameTok, x3a), ys)) => path_segments(x1fa.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::NameTok, x3a.clone()),
    ys.clone()))),
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, x3a), ys)) => path_segments(x1fa.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::LiteralTok, x3a.clone()),
       ys.clone()))),
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, x3a), ys)) => if crate::Bytes::text_equal(x3a.clone(), identity::<List<u8>>(List::literal(b"::"))) {
            bind(
                symbol(x1fa.clone(), identity::<List<u8>>(List::nil())),
                (({
                    let ys_cap = ys.clone();
                    let x1fa_cap = x1fa.clone();
                    Rc::new(move |root: u64| -> Option<(List<u64>, List<Lexeme>)> {
                        bind(
                            path_segments(x1fa_cap.clone(), ys_cap.clone()),
                            (({
                                let root_cap = root.clone();
                                Rc::new(move |a: (List<u64>, List<Lexeme>)| -> Option<(List<u64>, List<Lexeme>)> {
                                    match a.clone() {
                                        (ns, rest) => Option::Some ((identity::<List<u64>>(List::cons(root_cap.clone(),
             ns.clone())), rest.clone())),
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((List<u64>, List<Lexeme>)) -> Option<(List<u64>, List<Lexeme>)>>)
                        )
                    })
                }) as Rc<dyn Fn(u64) -> Option<(List<u64>, List<Lexeme>)>>)
            )
        } else {
            Option::<(List<u64>, List<Lexeme>)>::None
        },
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, x3a), ys)) => path_segments(x1fa.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (LexKind::CommentTok, x3a.clone()),
       ys.clone()))),
        Option::Some ((Lexeme::Group (x4a, p0), ys)) => {
            let x3ea = *p0;
            path_segments(x1fa.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (x4a.clone(), Box::new(x3ea.clone())),
                           ys.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_take_angles
    (x1ca: BigInt, x2ca: List<Lexeme>,
      xa: List<Lexeme>) -> Option<(List<Lexeme>, List<Lexeme>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::<(List<Lexeme>, List<Lexeme>)>::None,
        Option::Some ((y, ys)) => match ty_angle_delta(y.clone()) {
            (a, b) => if x1ca.clone() < b.clone() {
                Option::Some ((append(rev(x2ca.clone()), replicate(x1ca.clone(), ty_sym(identity::<List<u8>>(List::literal(b">"))))), append(replicate((match ((match (b.clone().clone(), x1ca.clone().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }).clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), ty_sym(identity::<List<u8>>(List::literal(b">")))), ys.clone())))
            } else {
                ty_take_angles((match ((x1ca.clone() +
 a.clone()).clone(), b.clone().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), identity::<List<Lexeme>>(List::cons(y.clone(),
     x2ca.clone())), ys.clone())
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_open_angles
    (xa: List<Lexeme>) -> Option<(List<Lexeme>, List<Lexeme>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::<(List<Lexeme>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Atom (LexKind::NameTok, _), _)) => Option::<(List<Lexeme>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<(List<Lexeme>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, x2a), ys)) => if crate::Bytes::text_equal(x2a.clone(), identity::<List<u8>>(List::literal(b"<"))) {
            ty_take_angles(BigInt::ZERO, identity::<List<Lexeme>>(List::nil()), ys.clone())
        } else {
            if crate::Bytes::text_equal(x2a.clone(), identity::<List<u8>>(List::literal(b"<<"))) {
                ty_take_angles(<BigInt as One>::one(), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b"<"))),
  identity::<List<Lexeme>>(List::nil()))), ys.clone())
            } else {
                Option::<(List<Lexeme>, List<Lexeme>)>::None
            }
        },
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<(List<Lexeme>, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Group (_, _), _)) => Option::<(List<Lexeme>, List<Lexeme>)>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_map_options <B, A>
    (x1ba: Rc<dyn Fn(A) -> Option<B>>, xaa: List<A>) -> Option<List<B>>
where
    A : Clone + 'static,
    B : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => Option::Some (identity::<List<B>>(List::nil())),
        Option::Some ((y, ys)) => match (*x1ba)(y.clone()) {
            Option::<B>::None => Option::<List<B>>::None,
            Option::Some (ya) => map_option((({
                let y_cap = ya.clone();
                Rc::new(move |a: List<B>| -> List<B> {
                    identity::<List<B>>(List::cons(y_cap.clone(), a.clone()))
                })
            }) as Rc<dyn Fn(List<B>) -> List<B>>), ty_map_options(x1ba.clone(), ys.clone())),
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_lifetime (x0: Lexeme) -> Option<List<u8>> {
    match x0 {
        Lexeme::Atom (k, s) => if (equal_lex_kind(k.clone(), LexKind::NameTok) ||
                                    equal_lex_kind(k.clone(), LexKind::LiteralTok)) &&
                                    (! crate::Bytes::text_equal(tl(s.clone()), identity::<List<u8>>(List::nil())) &&
                                      (hd(s.clone()) == b'\'' &&
(! (last(s.clone()) == b'\'') &&
  (decl_name(tl(s.clone())) ||
    member(identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"static")),
identity::<List<List<u8>>>(List::cons(identity::<List<u8>>(List::literal(b"_")),
                             identity::<List<List<u8>>>(List::nil()))))), tl(s.clone())))))) {
            Option::Some (s.clone())
        } else {
            Option::<List<u8>>::None
        },
        Lexeme::Group (_, _) => Option::<List<u8>>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_lifetime (tab: Symtab, t: Lexeme) -> Option<Lt> {
    match ty_lifetime(t.clone()) {
        Option::<List<u8>>::None => Option::<Lt>::None,
        Option::Some (s) => if crate::Bytes::text_equal(tl(s.clone()), identity::<List<u8>>(List::literal(b"static"))) {
            Option::Some (Lt::LtStatic)
        } else {
            if crate::Bytes::text_equal(tl(s.clone()), identity::<List<u8>>(List::literal(b"_"))) {
                Option::Some (Lt::LtAnon)
            } else {
                map_option(((Rc::new(move |a: u64| -> Lt {
                    Lt::LtNamed (a.clone())
                })) as Rc<dyn Fn(u64) -> Lt>), symbol(tab.clone(), tl(s.clone())))
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn ty_starts (x1ba: Lexeme, xaa: List<Lexeme>) -> bool {
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => false,
        Option::Some ((y, _)) => ty_same_atom(x1ba.clone(), y.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_type
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<(Ty, List<Lexeme>)> {
    if fuel.clone() == BigInt::ZERO {
        Option::<(Ty, List<Lexeme>)>::None
    } else {
        match crate::Bytes::uncons(ts.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => Option::<(Ty, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Atom (LexKind::NameTok, s), ys)) => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"_"))) {
                Option::Some ((Ty::TyInfer, ys.clone()))
            } else {
                if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"dyn"))) {
                    match crate::Bytes::uncons(ys.clone()) {
                        Option::<(Lexeme, List<Lexeme>)>::None => Option::<(Ty, List<Lexeme>)>::None,
                        Option::Some ((Lexeme::Atom (LexKind::NameTok, f), ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => Option::<(Ty, List<Lexeme>)>::None,
                            Option::Some ((Lexeme::Atom (_, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                            Option::Some ((Lexeme::Group (Delim::Round, p0), ysb)) => {
                                let args = *p0;
                                if crate::Bytes::text_equal(f.clone(), identity::<List<u8>>(List::literal(b"Fn"))) {
                                    bind(
                                        ty_map_options((({
    let tab_cap = tab.clone();
    let fuel_cap = fuel.clone();
    Rc::new(move |a: List<Lexeme>| -> Option<Ty> {
        whole((({
            let tab_capa = tab_cap.clone();
            let fuel_capa = fuel_cap.clone();
            Rc::new(move |aa: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                read_type((match (fuel_capa.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capa.clone(), aa.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), a.clone())
    })
}) as Rc<dyn Fn(List<Lexeme>) -> Option<Ty>>), ty_csv(args.clone())),
(({
    let tab_cap = tab.clone();
    let fuel_cap = fuel.clone();
    let ys_cap = ysb.clone();
    Rc::new(move |params: List<Ty>| -> Option<(Ty, List<Lexeme>)> {
        if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"->"))), ys_cap.clone()) {
            map_option(
                (({
                    let params_cap = params.clone();
                    Rc::new(move |a: (Ty, List<Lexeme>)| -> (Ty, List<Lexeme>) {
                        match a.clone() {
                            (t, aa) => (Ty::TyDynFn (Box::new(params_cap.clone()), Box::new(t.clone())), aa.clone()),
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((Ty, List<Lexeme>)) -> (Ty, List<Lexeme>)>),
                read_type((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), tl(ys_cap.clone()))
            )
        } else {
            Option::Some ((Ty::TyDynFn (Box::new(params.clone()), Box::new(Ty::TyUnit)), ys_cap.clone()))
        }
    })
}) as Rc<dyn Fn(List<Ty>) -> Option<(Ty, List<Lexeme>)>>)
                                    )
                                } else {
                                    Option::<(Ty, List<Lexeme>)>::None
                                }
                            },
                            Option::Some ((Lexeme::Group (Delim::Square, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                            Option::Some ((Lexeme::Group (Delim::Curly, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                            _ => panic!("non-exhaustive match")
                        },
                        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                        Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                        Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                        Option::Some ((Lexeme::Group (_, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                        _ => panic!("non-exhaustive match")
                    }
                } else {
                    bind(
                        read_path(tab.clone(), ts.clone()),
                        (({
                            let fuel_cap = fuel.clone();
                            let tab_cap = tab.clone();
                            Rc::new(move |a: (List<u64>, List<Lexeme>)| -> Option<(Ty, List<Lexeme>)> {
                                match a.clone() {
                                    (p, r) => match ty_open_angles(r.clone()) {
                                        Option::<(List<Lexeme>, List<Lexeme>)>::None => Option::Some ((path_type(tab_cap.clone(), p.clone(), identity::<List<Ty>>(List::nil())), r.clone())),
Option::Some ((asa, more)) => map_option(
    (({
        let more_cap = more.clone();
        let p_cap = p.clone();
        let tab_capa = tab_cap.clone();
        Rc::new(move |tsa: List<Ty>| -> (Ty, List<Lexeme>) {
            (path_type(tab_capa.clone(), p_cap.clone(), tsa.clone()), more_cap.clone())
        })
    }) as Rc<dyn Fn(List<Ty>) -> (Ty, List<Lexeme>)>),
    ty_map_options((({
        let tab_capa = tab_cap.clone();
        let fuel_capa = fuel_cap.clone();
        Rc::new(move |aa: List<Lexeme>| -> Option<Ty> {
            whole((({
                let tab_capb = tab_capa.clone();
                let fuel_capb = fuel_capa.clone();
                Rc::new(move |ab: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                    read_type((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capb.clone(), ab.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), aa.clone())
        })
    }) as Rc<dyn Fn(List<Lexeme>) -> Option<Ty>>), ty_csv(asa.clone()))
),
_ => panic!("non-exhaustive match")
                                    },
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((List<u64>, List<Lexeme>)) -> Option<(Ty, List<Lexeme>)>>)
                    )
                }
            },
            Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Atom (LexKind::PunctTok, s), ys)) => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"&"))) {
                match match crate::Bytes::uncons(ys.clone()) {
                    Option::<(Lexeme, List<Lexeme>)>::None => (Option::<Lt>::None, identity::<List<Lexeme>>(List::nil())),
                    Option::Some ((y, ysa)) => match read_lifetime(tab.clone(), y.clone()) {
                        Option::<Lt>::None => (Option::<Lt>::None, ys.clone()),
                        Option::Some (lt) => (Option::Some (lt.clone()), ysa.clone()),
                        _ => panic!("non-exhaustive match")
                    },
                    _ => panic!("non-exhaustive match")
                } {
                    (l, tail) => match take_mut(tail.clone()) {
                        (m, taila) => map_option(
                            (({
                                let m_cap = m.clone();
                                let l_cap = l.clone();
                                Rc::new(move |a: (Ty, List<Lexeme>)| -> (Ty, List<Lexeme>) {
                                    match a.clone() {
                                        (t, aa) => (Ty::TyRef (l_cap.clone(), m_cap.clone(), Box::new(t.clone())), aa.clone()),
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((Ty, List<Lexeme>)) -> (Ty, List<Lexeme>)>),
                            read_type((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), taila.clone())
                        ),
                        _ => panic!("non-exhaustive match")
                    },
                    _ => panic!("non-exhaustive match")
                }
            } else {
                if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"&&"))) {
                    map_option(((Rc::new(move |a: (Ty, List<Lexeme>)| -> (Ty, List<Lexeme>) {
                        apfst(((Rc::new(move |aa: Ty| -> Ty {
                            Ty::TyRef (Option::<Lt>::None, Mut::Shared, Box::new(aa.clone()))
                        })) as Rc<dyn Fn(Ty) -> Ty>), a.clone())
                    })) as Rc<dyn Fn((Ty, List<Lexeme>)) -> (Ty, List<Lexeme>)>), read_type((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b"&"))),
            ys.clone()))))
                } else {
                    if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"!"))) {
                        Option::Some ((Ty::TyNever, ys.clone()))
                    } else {
                        if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"::"))) {
                            bind(
                                read_path(tab.clone(), ts.clone()),
                                (({
                                    let fuel_cap = fuel.clone();
                                    let tab_cap = tab.clone();
                                    Rc::new(move |a: (List<u64>, List<Lexeme>)| -> Option<(Ty, List<Lexeme>)> {
                                        match a.clone() {
    (p, r) => match ty_open_angles(r.clone()) {
        Option::<(List<Lexeme>, List<Lexeme>)>::None => Option::Some ((path_type(tab_cap.clone(), p.clone(), identity::<List<Ty>>(List::nil())), r.clone())),
        Option::Some ((asa, more)) => map_option(
            (({
                let more_cap = more.clone();
                let p_cap = p.clone();
                let tab_capa = tab_cap.clone();
                Rc::new(move |tsa: List<Ty>| -> (Ty, List<Lexeme>) {
                    (path_type(tab_capa.clone(), p_cap.clone(), tsa.clone()), more_cap.clone())
                })
            }) as Rc<dyn Fn(List<Ty>) -> (Ty, List<Lexeme>)>),
            ty_map_options((({
                let tab_capa = tab_cap.clone();
                let fuel_capa = fuel_cap.clone();
                Rc::new(move |aa: List<Lexeme>| -> Option<Ty> {
                    whole((({
                        let tab_capb = tab_capa.clone();
                        let fuel_capb = fuel_capa.clone();
                        Rc::new(move |ab: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                            read_type((match (fuel_capb.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capb.clone(), ab.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), aa.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<Ty>>), ty_csv(asa.clone()))
        ),
        _ => panic!("non-exhaustive match")
    },
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((List<u64>, List<Lexeme>)) -> Option<(Ty, List<Lexeme>)>>)
                            )
                        } else {
                            Option::<(Ty, List<Lexeme>)>::None
                        }
                    }
                }
            },
            Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
            Option::Some ((Lexeme::Group (Delim::Round, p0), ys)) => {
                let args = *p0;
                map_option(
                    (({
                        let ys_cap = ys.clone();
                        let args_cap = args.clone();
                        Rc::new(move |tsa: List<Ty>| -> (Ty, List<Lexeme>) {
                            (
                                match crate::Bytes::uncons(tsa.clone()) {
                                    Option::<(Ty, List<Ty>)>::None => Ty::TyUnit,
                                    Option::Some ((y, ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                                        Option::<(Ty, List<Ty>)>::None => if <List<List<Lexeme>> as Equal>::equal(ty_parts(ty_sym(identity::<List<u8>>(List::literal(b","))), args_cap.clone()), identity::<List<List<Lexeme>>>(List::cons(args_cap.clone(),
                          identity::<List<List<Lexeme>>>(List::nil())))) {
    y.clone()
} else {
    Ty::TyTuple (Box::new(identity::<List<Ty>>(List::cons(y.clone(),
         identity::<List<Ty>>(List::nil())))))
},
Option::Some ((_, _)) => Ty::TyTuple (Box::new(tsa.clone())),
_ => panic!("non-exhaustive match")
                                    },
                                    _ => panic!("non-exhaustive match")
                                },
                                ys_cap.clone()
                            )
                        })
                    }) as Rc<dyn Fn(List<Ty>) -> (Ty, List<Lexeme>)>),
                    ty_map_options((({
                        let tab_cap = tab.clone();
                        let fuel_cap = fuel.clone();
                        Rc::new(move |a: List<Lexeme>| -> Option<Ty> {
                            whole((({
                                let tab_capa = tab_cap.clone();
                                let fuel_capa = fuel_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                                    read_type((match (fuel_capa.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), a.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<Ty>>), ty_csv(args.clone()))
                )
            },
            Option::Some ((Lexeme::Group (Delim::Square, p0), ys)) => {
                let args = *p0;
                match crate::Bytes::uncons(ty_parts(ty_sym(identity::<List<u8>>(List::literal(b";"))), args.clone())) {
                    Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => Option::<(Ty, List<Lexeme>)>::None,
                    Option::Some ((y, ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                        Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => map_option(
                            (({
                                let ys_cap = ys.clone();
                                Rc::new(move |t: Ty| -> (Ty, List<Lexeme>) {
                                    (Ty::TySlice (Box::new(t.clone())), ys_cap.clone())
                                })
                            }) as Rc<dyn Fn(Ty) -> (Ty, List<Lexeme>)>),
                            whole((({
                                let tab_cap = tab.clone();
                                let fuel_cap = fuel.clone();
                                Rc::new(move |a: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                                    read_type((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), a.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), y.clone())
                        ),
                        Option::Some ((ya, ysaa)) => match crate::Bytes::uncons(ya.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => Option::<(Ty, List<Lexeme>)>::None,
                            Option::Some ((Lexeme::Atom (LexKind::NameTok, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                            Option::Some ((Lexeme::Atom (LexKind::LiteralTok, n), ysb)) => match crate::Bytes::uncons(ysb.clone()) {
                                Option::<(Lexeme, List<Lexeme>)>::None => match crate::Bytes::uncons(ysaa.clone()) {
                                    Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => bind(
                                        whole((({
    let tab_cap = tab.clone();
    let fuel_cap = fuel.clone();
    Rc::new(move |a: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
        read_type((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), a.clone())
    })
}) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), y.clone()),
(({
    let ys_cap = ys.clone();
    let n_cap = n.clone();
    Rc::new(move |t: Ty| -> Option<(Ty, List<Lexeme>)> {
        bind(
            decode_integer(n_cap.clone()),
            (({
                let ys_capa = ys_cap.clone();
                let t_cap = t.clone();
                Rc::new(move |a: (BigInt, Option<IntTy>)| -> Option<(Ty, List<Lexeme>)> {
                    match a.clone() {
                        (v, suffix) => if is_none(suffix.clone()) {
                            Option::Some ((Ty::TyArray (Box::new(t_cap.clone()), nat(v.clone())), ys_capa.clone()))
                        } else {
                            Option::<(Ty, List<Lexeme>)>::None
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((BigInt, Option<IntTy>)) -> Option<(Ty, List<Lexeme>)>>)
        )
    })
}) as Rc<dyn Fn(Ty) -> Option<(Ty, List<Lexeme>)>>)
                                    ),
                                    Option::Some ((_, _)) => Option::<(Ty, List<Lexeme>)>::None,
                                    _ => panic!("non-exhaustive match")
                                },
                                Option::Some ((_, _)) => Option::<(Ty, List<Lexeme>)>::None,
                                _ => panic!("non-exhaustive match")
                            },
                            Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                            Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                            Option::Some ((Lexeme::Group (_, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
                            _ => panic!("non-exhaustive match")
                        },
                        _ => panic!("non-exhaustive match")
                    },
                    _ => panic!("non-exhaustive match")
                }
            },
            Option::Some ((Lexeme::Group (Delim::Curly, _), _)) => Option::<(Ty, List<Lexeme>)>::None,
            _ => panic!("non-exhaustive match")
        }
    }
}

pub fn take_name
    (x1fa: Symtab, xa: List<Lexeme>) -> Option<(u64, List<Lexeme>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::<(u64, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Atom (LexKind::NameTok, x3a), ys)) => if decl_name(x3a.clone()) {
            map_option(
                (({
                    let ys_cap = ys.clone();
                    Rc::new(move |n: u64| -> (u64, List<Lexeme>) {
                        (n.clone(), ys_cap.clone())
                    })
                }) as Rc<dyn Fn(u64) -> (u64, List<Lexeme>)>),
                symbol(x1fa.clone(), x3a.clone())
            )
        } else {
            Option::<(u64, List<Lexeme>)>::None
        },
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => Option::<(u64, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => Option::<(u64, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<(u64, List<Lexeme>)>::None,
        Option::Some ((Lexeme::Group (_, _), _)) => Option::<(u64, List<Lexeme>)>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn header_end (x0: Lexeme) -> bool {
    match x0 {
        Lexeme::Group (Delim::Curly, _) => true,
        Lexeme::Atom (LexKind::PunctTok, p) => crate::Bytes::text_equal(p.clone(), identity::<List<u8>>(List::literal(b";"))) ||
         crate::Bytes::text_equal(p.clone(), identity::<List<u8>>(List::literal(b"="))),
        Lexeme::Atom (LexKind::NameTok, _) => false,
        Lexeme::Atom (LexKind::LiteralTok, _) => false,
        Lexeme::Atom (LexKind::CommentTok, _) => false,
        Lexeme::Group (Delim::Round, _) => false,
        Lexeme::Group (Delim::Square, _) => false,
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_bound
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<Bound> {
    match crate::Bytes::uncons(ts.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => bind(
            read_path(tab.clone(), ts.clone()),
            (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: (List<u64>, List<Lexeme>)| -> Option<Bound> {
                    match a.clone() {
                        (p, r) => match crate::Bytes::uncons(r.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Bound::BTrait (p.clone(), identity::<List<Ty>>(List::nil()))),
                            Option::Some ((_, _)) => bind(
                                ty_open_angles(r.clone()),
                                (({
                                    let tab_capa = tab_cap.clone();
                                    let fuel_capa = fuel_cap.clone();
                                    let p_cap = p.clone();
                                    Rc::new(move |aa: (List<Lexeme>, List<Lexeme>)| -> Option<Bound> {
                                        match aa.clone() {
    (args, tail) => if null(tail.clone()) {
        map_option((({
            let p_capa = p_cap.clone();
            Rc::new(move |ab: List<Ty>| -> Bound {
                Bound::BTrait (p_capa.clone(), ab.clone())
            })
        }) as Rc<dyn Fn(List<Ty>) -> Bound>), ty_map_options((({
            let tab_capb = tab_capa.clone();
            let fuel_capb = fuel_capa.clone();
            Rc::new(move |ab: List<Lexeme>| -> Option<Ty> {
                whole((({
                    let tab_capc = tab_capb.clone();
                    let fuel_capc = fuel_capb.clone();
                    Rc::new(move |ac: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                        read_type(fuel_capc.clone(), tab_capc.clone(), ac.clone())
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), ab.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<Ty>>), ty_csv(args.clone())))
    } else {
        Option::<Bound>::None
    },
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<Bound>>)
                            ),
                            _ => panic!("non-exhaustive match")
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<u64>, List<Lexeme>)) -> Option<Bound>>)
        ),
        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => match read_lifetime(tab.clone(), y.clone()) {
                Option::<Lt>::None => map_option(
                    ((Rc::new(move |p: List<u64>| -> Bound {
                        Bound::BTrait (p.clone(), identity::<List<Ty>>(List::nil()))
                    })) as Rc<dyn Fn(List<u64>) -> Bound>),
                    whole((({
                        let tab_cap = tab.clone();
                        Rc::new(move |a: List<Lexeme>| -> Option<(List<u64>, List<Lexeme>)> {
                            read_path(tab_cap.clone(), a.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(List<u64>, List<Lexeme>)>>), ts.clone())
                ),
                Option::Some (l) => Option::Some (Bound::BLifetime (l.clone())),
                _ => panic!("non-exhaustive match")
            },
            Option::Some ((_, _)) => bind(
                read_path(tab.clone(), ts.clone()),
                (({
                    let tab_cap = tab.clone();
                    let fuel_cap = fuel.clone();
                    Rc::new(move |a: (List<u64>, List<Lexeme>)| -> Option<Bound> {
                        match a.clone() {
                            (p, r) => match crate::Bytes::uncons(r.clone()) {
                                Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Bound::BTrait (p.clone(), identity::<List<Ty>>(List::nil()))),
                                Option::Some ((_, _)) => bind(
                                    ty_open_angles(r.clone()),
                                    (({
                                        let tab_capa = tab_cap.clone();
let fuel_capa = fuel_cap.clone();
let p_cap = p.clone();
Rc::new(move |aa: (List<Lexeme>, List<Lexeme>)| -> Option<Bound> {
    match aa.clone() {
        (args, tail) => if null(tail.clone()) {
            map_option((({
                let p_capa = p_cap.clone();
                Rc::new(move |ab: List<Ty>| -> Bound {
                    Bound::BTrait (p_capa.clone(), ab.clone())
                })
            }) as Rc<dyn Fn(List<Ty>) -> Bound>), ty_map_options((({
                let tab_capb = tab_capa.clone();
                let fuel_capb = fuel_capa.clone();
                Rc::new(move |ab: List<Lexeme>| -> Option<Ty> {
                    whole((({
                        let tab_capc = tab_capb.clone();
                        let fuel_capc = fuel_capb.clone();
                        Rc::new(move |ac: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                            read_type(fuel_capc.clone(), tab_capc.clone(), ac.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), ab.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<Ty>>), ty_csv(args.clone())))
        } else {
            Option::<Bound>::None
        },
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<Bound>>)
                                ),
                                _ => panic!("non-exhaustive match")
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<u64>, List<Lexeme>)) -> Option<Bound>>)
            ),
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_pattern_integer (xa: List<Lexeme>) -> Option<Lit> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::<Lit>::None,
        Option::Some ((Lexeme::Atom (LexKind::NameTok, _), _)) => Option::<Lit>::None,
        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, xda), ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => match read_literal_text(xda.clone()) {
                Option::<Lit>::None => Option::<Lit>::None,
                Option::Some (Lit::LUnit) => Option::<Lit>::None,
                Option::Some (Lit::LBool (_)) => Option::<Lit>::None,
                Option::Some (Lit::LInt (v, t)) => Option::Some (Lit::LInt (v.clone(), t.clone())),
                Option::Some (Lit::LChar (_)) => Option::<Lit>::None,
                Option::Some (Lit::LByte (b)) => Option::Some (Lit::LByte (b.clone())),
                Option::Some (Lit::LStr (_)) => Option::<Lit>::None,
                Option::Some (Lit::LByteStr (_)) => Option::<Lit>::None,
                _ => panic!("non-exhaustive match")
            },
            Option::Some ((_, _)) => Option::<Lit>::None,
            _ => panic!("non-exhaustive match")
        },
        Option::Some ((Lexeme::Atom (LexKind::PunctTok, xda), ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => Option::<Lit>::None,
            Option::Some ((Lexeme::Atom (LexKind::NameTok, _), _)) => Option::<Lit>::None,
            Option::Some ((Lexeme::Atom (LexKind::LiteralTok, x1a), ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => if crate::Bytes::text_equal(xda.clone(), identity::<List<u8>>(List::literal(b"-"))) {
                    map_option(
                        ((Rc::new(move |a: (BigInt, Option<IntTy>)| -> Lit {
                            match a.clone() {
                                (v, aa) => Lit::LInt (uminus_int(v.clone()), aa.clone()),
                                _ => panic!("non-exhaustive match")
                            }
                        })) as Rc<dyn Fn((BigInt, Option<IntTy>)) -> Lit>),
                        decode_integer(x1a.clone())
                    )
                } else {
                    Option::<Lit>::None
                },
                Option::Some ((_, _)) => Option::<Lit>::None,
                _ => panic!("non-exhaustive match")
            },
            Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => Option::<Lit>::None,
            Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<Lit>::None,
            Option::Some ((Lexeme::Group (_, _), _)) => Option::<Lit>::None,
            _ => panic!("non-exhaustive match")
        },
        Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => Option::<Lit>::None,
        Option::Some ((Lexeme::Group (_, _), _)) => Option::<Lit>::None,
        _ => panic!("non-exhaustive match")
    }
}

pub fn split_plain
    (x1ba: Lexeme, xa: List<Lexeme>) -> (List<Lexeme>, List<Lexeme>) {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => (identity::<List<Lexeme>>(List::nil()), identity::<List<Lexeme>>(List::nil())),
        Option::Some ((y, ys)) => if ty_same_atom(x1ba.clone(), y.clone()) {
            (identity::<List<Lexeme>>(List::nil()), identity::<List<Lexeme>>(List::cons(y.clone(),
                                       ys.clone())))
        } else {
            apfst((({
                let y_cap = y.clone();
                Rc::new(move |a: List<Lexeme>| -> List<Lexeme> {
                    identity::<List<Lexeme>>(List::cons(y_cap.clone(),
       a.clone()))
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> List<Lexeme>>), split_plain(x1ba.clone(), ys.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_integer_range_pattern (ts: List<Lexeme>) -> Option<Pat> {
    match ((Rc::new(move |xs: List<Lexeme>| -> Option<Option<Lit>> {
        if null(xs.clone()) {
            Option::Some (Option::<Lit>::None)
        } else {
            map_option(((Rc::new(move |a: Lit| -> Option<Lit> {
                Option::Some (a.clone())
            })) as Rc<dyn Fn(Lit) -> Option<Lit>>), read_pattern_integer(xs.clone()))
        }
    })) as Rc<dyn Fn(List<Lexeme>) -> Option<Option<Lit>>>) {
        endpoint => match (({
            let endpoint_cap = endpoint.clone();
            Rc::new(move |lo: List<Lexeme>, kind: RangeK, hi: List<Lexeme>| -> Option<Pat> {
                bind(
                    (*endpoint_cap)(lo.clone()),
                    (({
                        let kind_cap = kind.clone();
                        let hi_cap = hi.clone();
                        let endpoint_capa = endpoint_cap.clone();
                        Rc::new(move |lower: Option<Lit>| -> Option<Pat> {
                            bind(
                                (*endpoint_capa)(hi_cap.clone()),
                                (({
                                    let kind_capa = kind_cap.clone();
                                    let lower_cap = lower.clone();
                                    Rc::new(move |upper: Option<Lit>| -> Option<Pat> {
                                        Option::Some (Pat::PRange (lower_cap.clone(), kind_capa.clone(), upper.clone()))
                                    })
                                }) as Rc<dyn Fn(Option<Lit>) -> Option<Pat>>)
                            )
                        })
                    }) as Rc<dyn Fn(Option<Lit>) -> Option<Pat>>)
                )
            })
        }) as Rc<dyn Fn(List<Lexeme>, RangeK, List<Lexeme>) -> Option<Pat>>) {
            rangea => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"..="))), ts.clone()) {
                (lo, xs) => match crate::Bytes::uncons(xs.clone()) {
                    Option::<(Lexeme, List<Lexeme>)>::None => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b".."))), ts.clone()) {
                        (loa, xsa) => match crate::Bytes::uncons(xsa.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => Option::<Pat>::None,
                            Option::Some ((_, ys)) => if null(loa.clone()) &&
                   null(ys.clone()) {
                                Option::<Pat>::None
                            } else {
                                (*rangea)(loa.clone(), RangeK::HalfOpen, ys.clone())
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        _ => panic!("non-exhaustive match")
                    },
                    Option::Some ((_, ys)) => if null(ys.clone()) {
                        Option::<Pat>::None
                    } else {
                        (*rangea)(lo.clone(), RangeK::Closed, ys.clone())
                    },
                    _ => panic!("non-exhaustive match")
                },
                _ => panic!("non-exhaustive match")
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn split_delimited (x1ba: Lexeme, xa: List<Lexeme>) -> List<List<Lexeme>> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => identity::<List<List<Lexeme>>>(List::nil()),
        Option::Some ((y, ys)) => {
            let parts = split_delimited(x1ba.clone(), ys.clone());
            if ty_same_atom(x1ba.clone(), y.clone()) {
                identity::<List<List<Lexeme>>>(List::cons(identity::<List<Lexeme>>(List::nil()),
         parts.clone()))
            } else {
                match crate::Bytes::uncons(parts.clone()) {
                    Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => identity::<List<List<Lexeme>>>(List::cons(identity::<List<Lexeme>>(List::cons(y.clone(),
                       identity::<List<Lexeme>>(List::nil()))),
                           identity::<List<List<Lexeme>>>(List::nil()))),
                    Option::Some ((ya, a)) => identity::<List<List<Lexeme>>>(List::cons(identity::<List<Lexeme>>(List::cons(y.clone(),
                                   ya.clone())),
                                       a.clone())),
                    _ => panic!("non-exhaustive match")
                }
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn generic_args
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<(List<Ty>, List<Lexeme>)> {
    if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), ts.clone()) {
        bind(
            ty_open_angles(tl(ts.clone())),
            (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: (List<Lexeme>, List<Lexeme>)| -> Option<(List<Ty>, List<Lexeme>)> {
                    match a.clone() {
                        (args, rest) => bind(
                            ty_map_options((({
                                let tab_capa = tab_cap.clone();
                                let fuel_capa = fuel_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<Ty> {
                                    whole((({
                                        let tab_capb = tab_capa.clone();
let fuel_capb = fuel_capa.clone();
Rc::new(move |ab: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
    read_type(fuel_capb.clone(), tab_capb.clone(), ab.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<Ty>>), ty_csv(args.clone())),
                            (({
                                let rest_cap = rest.clone();
                                Rc::new(move |tys: List<Ty>| -> Option<(List<Ty>, List<Lexeme>)> {
                                    Option::Some ((tys.clone(), rest_cap.clone()))
                                })
                            }) as Rc<dyn Fn(List<Ty>) -> Option<(List<Ty>, List<Lexeme>)>>)
                        ),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(List<Ty>, List<Lexeme>)>>)
        )
    } else {
        Option::Some ((identity::<List<Ty>>(List::nil()), ts.clone()))
    }
}

pub fn read_pattern
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<Pat> {
    if fuel.clone() == BigInt::ZERO {
        Option::<Pat>::None
    } else {
        {
            let parse = (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: List<Lexeme>| -> Option<Pat> {
                    read_pattern((match (fuel_cap.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab_cap.clone(), a.clone())
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<Pat>>);
            let alts = split_delimited(ty_sym(identity::<List<u8>>(List::literal(b"|"))), ts.clone());
            if <BigInt as One>::one() < size_list(alts.clone()) {
                map_option(((Rc::new(move |a: List<Pat>| -> Pat {
                    Pat::POr (Box::new(a.clone()))
                })) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), alts.clone()))
            } else {
                match read_integer_range_pattern(ts.clone()) {
                    Option::<Pat>::None => match crate::Bytes::uncons(ts.clone()) {
                        Option::<(Lexeme, List<Lexeme>)>::None => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                            (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
                                    Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
                                    Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
                                        Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
Option::Some ((Lexeme::Atom (lex_kind, listb), ys)) => bind(
    generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                 ys.clone()))),
    (({
        let tab_cap = tab.clone();
        let p_cap = p.clone();
        Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
            match a.clone() {
                (tsa, tail) => if null(tsa.clone()) ||
                                    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                    Option::<Pat>::None
                } else {
                    map_option((({
                        let ts_cap = tsa.clone();
                        let p_capa = p_cap.clone();
                        Rc::new(move |aa: u64| -> Pat {
                            Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                        })
                    }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                        let tab_capa = tab_cap.clone();
                        Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                            take_name(tab_capa.clone(), aa.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                },
                _ => panic!("non-exhaustive match")
            }
        })
    }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
),
Option::Some ((Lexeme::Group (Delim::Round, p0), ys)) => {
    let args = *p0;
    match crate::Bytes::uncons(ys.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
            let p_cap = p.clone();
            Rc::new(move |a: List<Pat>| -> Pat {
                (*comp((({
                    let p_capa = p_cap.clone();
                    Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                        Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                    })
                }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                    Option::Some (aa.clone())
                })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
            })
        }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(args.clone()))),
        Option::Some ((y, ysa)) => bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(args.clone())),
                         identity::<List<Lexeme>>(List::cons(y.clone(),
            ysa.clone()))))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        ),
        _ => panic!("non-exhaustive match")
    }
},
Option::Some ((Lexeme::Group (Delim::Square, p0), ys)) => {
    let args = *p0;
    bind(
        generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(args.clone())),
                     ys.clone()))),
        (({
            let tab_cap = tab.clone();
            let p_cap = p.clone();
            Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                match a.clone() {
                    (tsa, tail) => if null(tsa.clone()) ||
! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                        Option::<Pat>::None
                    } else {
                        map_option((({
                            let ts_cap = tsa.clone();
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: u64| -> Pat {
                                Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                            let tab_capa = tab_cap.clone();
                            Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                take_name(tab_capa.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
    )
},
Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
    let args = *p0;
    match crate::Bytes::uncons(ys.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => {
            let fields = ty_csv(args.clone());
            let rest = ! null(fields.clone()) &&
                         <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                         identity::<List<Lexeme>>(List::nil()))));
            let field = (({
                let parse_cap = parse.clone();
                let tab_cap = tab.clone();
                Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                    bind(
                        take_name(tab_cap.clone(), tokens.clone()),
                        (({
                            let parse_capa = parse_cap.clone();
                            Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                match a.clone() {
                                    (n, more) => if null(more.clone()) {
                                        Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
                                    } else {
                                        if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
    map_option((({
        let n_cap = n.clone();
        Rc::new(move |aa: Pat| -> (u64, Pat) {
            (n_cap.clone(), aa.clone())
        })
    }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
} else {
    Option::<(u64, Pat)>::None
}
                                    },
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                    )
                })
            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
            map_option(
                (({
                    let rest_cap = rest.clone();
                    let p_cap = p.clone();
                    Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                        Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                    })
                }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                ty_map_options(
                    field.clone(),
                    if rest.clone() {
                        butlast(fields.clone())
                    } else {
                        fields.clone()
                    }
                )
            )
        },
        Option::Some ((y, ysa)) => bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(args.clone())),
                         identity::<List<Lexeme>>(List::cons(y.clone(),
            ysa.clone()))))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        ),
        _ => panic!("non-exhaustive match")
    }
},
_ => panic!("non-exhaustive match")
                                    },
                                    _ => panic!("non-exhaustive match")
                                },
                                Option::Some ((_, ys)) => bind(
                                    (*parse)(lhs.clone()),
                                    (({
                                        let ys_cap = ys.clone();
let parse_cap = parse.clone();
Rc::new(move |p: Pat| -> Option<Pat> {
    bind(
        (*parse_cap)(ys_cap.clone()),
        (({
            let p_cap = p.clone();
            Rc::new(move |q: Pat| -> Option<Pat> {
                match p_cap.clone() {
                    Pat::PWild => Option::<Pat>::None,
                    Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                    Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                    Pat::PAt (_, _, _) => Option::<Pat>::None,
                    Pat::PLit (_) => Option::<Pat>::None,
                    Pat::PRef (_, _) => Option::<Pat>::None,
                    Pat::PTuple (_) => Option::<Pat>::None,
                    Pat::PCtor (_, _) => Option::<Pat>::None,
                    Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                    Pat::PStruct (_, _, _) => Option::<Pat>::None,
                    Pat::POr (_) => Option::<Pat>::None,
                    Pat::PRange (_, _, _) => Option::<Pat>::None,
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
    )
})
                                    }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
                                ),
                                _ => panic!("non-exhaustive match")
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        Option::Some ((Lexeme::Atom (LexKind::NameTok, s), ys)) => match crate::Bytes::uncons(ys.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"_"))) {
                                Option::Some (Pat::PWild)
                            } else {
                                match read_lit(Lexeme::Atom (LexKind::NameTok, s.clone())) {
                                    Option::<Lit>::None => map_option(
                                        ((Rc::new(move |a: u64| -> Pat {
    Pat::PRawIdent (a.clone())
})) as Rc<dyn Fn(u64) -> Pat>),
if decl_name(s.clone()) {
    symbol(tab.clone(), s.clone())
} else {
    Option::<u64>::None
}
                                    ),
                                    Option::Some (l) => Option::Some (Pat::PLit (l.clone())),
                                    _ => panic!("non-exhaustive match")
                                }
                            },
                            Option::Some ((Lexeme::Atom (LexKind::NameTok, sa), ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                                Option::<(Lexeme, List<Lexeme>)>::None => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"mut"))) &&
                                       decl_name(sa.clone()) {
                                    map_option(((Rc::new(move |a: u64| -> Pat {
                                        (*comp(((Rc::new(move |aa: Ident| -> Pat {
    Pat::PVar (Mut::Mut, aa.clone())
})) as Rc<dyn Fn(Ident) -> Pat>), ((Rc::new(move |aa: u64| -> Ident {
    Ident::Raw (aa.clone())
})) as Rc<dyn Fn(u64) -> Ident>)))(a.clone())
                                    })) as Rc<dyn Fn(u64) -> Pat>), symbol(tab.clone(), sa.clone()))
                                } else {
                                    Option::<Pat>::None
                                },
                                Option::Some ((_, _)) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                                    (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                        Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
    Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
    Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
        Option::Some ((Lexeme::Atom (lex_kind, listb), ysb)) => bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                         ysb.clone()))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        ),
        Option::Some ((Lexeme::Group (Delim::Round, p0), ysb)) => {
            let args = *p0;
            match crate::Bytes::uncons(ysb.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                    let p_cap = p.clone();
                    Rc::new(move |a: List<Pat>| -> Pat {
                        (*comp((({
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                                Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                            })
                        }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                            Option::Some (aa.clone())
                        })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
                    })
                }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(args.clone()))),
                Option::Some ((y, ysc)) => bind(
                    generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(args.clone())),
                                 identity::<List<Lexeme>>(List::cons(y.clone(),
                    ysc.clone()))))),
                    (({
                        let tab_cap = tab.clone();
                        let p_cap = p.clone();
                        Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                            match a.clone() {
                                (tsa, tail) => if null(tsa.clone()) ||
            ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                    Option::<Pat>::None
                                } else {
                                    map_option((({
                                        let ts_cap = tsa.clone();
let p_capa = p_cap.clone();
Rc::new(move |aa: u64| -> Pat {
    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                        let tab_capa = tab_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
    take_name(tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        },
        Option::Some ((Lexeme::Group (Delim::Square, p0), ysb)) => {
            let args = *p0;
            bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(args.clone())),
                             ysb.clone()))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            )
        },
        Option::Some ((Lexeme::Group (Delim::Curly, p0), ysb)) => {
            let args = *p0;
            match crate::Bytes::uncons(ysb.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => {
                    let fields = ty_csv(args.clone());
                    let rest = ! null(fields.clone()) &&
                                 <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                                 identity::<List<Lexeme>>(List::nil()))));
                    let field = (({
                        let parse_cap = parse.clone();
                        let tab_cap = tab.clone();
                        Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                            bind(
                                take_name(tab_cap.clone(), tokens.clone()),
                                (({
                                    let parse_capa = parse_cap.clone();
                                    Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                        match a.clone() {
    (n, more) => if null(more.clone()) {
        Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
    } else {
        if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
            map_option((({
                let n_cap = n.clone();
                Rc::new(move |aa: Pat| -> (u64, Pat) {
                    (n_cap.clone(), aa.clone())
                })
            }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
        } else {
            Option::<(u64, Pat)>::None
        }
    },
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                            )
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
                    map_option(
                        (({
                            let rest_cap = rest.clone();
                            let p_cap = p.clone();
                            Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                                Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                            })
                        }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                        ty_map_options(
                            field.clone(),
                            if rest.clone() {
                                butlast(fields.clone())
                            } else {
                                fields.clone()
                            }
                        )
                    )
                },
                Option::Some ((y, ysc)) => bind(
                    generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(args.clone())),
                                 identity::<List<Lexeme>>(List::cons(y.clone(),
                    ysc.clone()))))),
                    (({
                        let tab_cap = tab.clone();
                        let p_cap = p.clone();
                        Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                            match a.clone() {
                                (tsa, tail) => if null(tsa.clone()) ||
            ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                    Option::<Pat>::None
                                } else {
                                    map_option((({
                                        let ts_cap = tsa.clone();
let p_capa = p_cap.clone();
Rc::new(move |aa: u64| -> Pat {
    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                        let tab_capa = tab_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
    take_name(tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        },
        _ => panic!("non-exhaustive match")
    },
    _ => panic!("non-exhaustive match")
},
Option::Some ((_, ysb)) => bind(
    (*parse)(lhs.clone()),
    (({
        let ys_cap = ysb.clone();
        let parse_cap = parse.clone();
        Rc::new(move |p: Pat| -> Option<Pat> {
            bind(
                (*parse_cap)(ys_cap.clone()),
                (({
                    let p_cap = p.clone();
                    Rc::new(move |q: Pat| -> Option<Pat> {
                        match p_cap.clone() {
                            Pat::PWild => Option::<Pat>::None,
                            Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                            Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                            Pat::PAt (_, _, _) => Option::<Pat>::None,
                            Pat::PLit (_) => Option::<Pat>::None,
                            Pat::PRef (_, _) => Option::<Pat>::None,
                            Pat::PTuple (_) => Option::<Pat>::None,
                            Pat::PCtor (_, _) => Option::<Pat>::None,
                            Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                            Pat::PStruct (_, _, _) => Option::<Pat>::None,
                            Pat::POr (_) => Option::<Pat>::None,
                            Pat::PRange (_, _, _) => Option::<Pat>::None,
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
            )
        })
    }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
),
_ => panic!("non-exhaustive match")
                                    },
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            },
                            Option::Some ((Lexeme::Atom (LexKind::LiteralTok, _), _)) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                                (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                    Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
                                        Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
    Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
    Option::Some ((Lexeme::Atom (lex_kind, listb), ysa)) => bind(
        generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                     ysa.clone()))),
        (({
            let tab_cap = tab.clone();
            let p_cap = p.clone();
            Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                match a.clone() {
                    (tsa, tail) => if null(tsa.clone()) ||
! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                        Option::<Pat>::None
                    } else {
                        map_option((({
                            let ts_cap = tsa.clone();
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: u64| -> Pat {
                                Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                            let tab_capa = tab_cap.clone();
                            Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                take_name(tab_capa.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
    ),
    Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                let p_cap = p.clone();
                Rc::new(move |a: List<Pat>| -> Pat {
                    (*comp((({
                        let p_capa = p_cap.clone();
                        Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                            Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                        })
                    }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                        Option::Some (aa.clone())
                    })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
                })
            }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(args.clone()))),
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    Option::Some ((Lexeme::Group (Delim::Square, p0), ysa)) => {
        let args = *p0;
        bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(args.clone())),
                         ysa.clone()))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        )
    },
    Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => {
                let fields = ty_csv(args.clone());
                let rest = ! null(fields.clone()) &&
                             <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                             identity::<List<Lexeme>>(List::nil()))));
                let field = (({
                    let parse_cap = parse.clone();
                    let tab_cap = tab.clone();
                    Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                        bind(
                            take_name(tab_cap.clone(), tokens.clone()),
                            (({
                                let parse_capa = parse_cap.clone();
                                Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                    match a.clone() {
                                        (n, more) => if null(more.clone()) {
    Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
} else {
    if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
        map_option((({
            let n_cap = n.clone();
            Rc::new(move |aa: Pat| -> (u64, Pat) {
                (n_cap.clone(), aa.clone())
            })
        }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
    } else {
        Option::<(u64, Pat)>::None
    }
},
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                        )
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
                map_option(
                    (({
                        let rest_cap = rest.clone();
                        let p_cap = p.clone();
                        Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                            Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                        })
                    }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                    ty_map_options(
                        field.clone(),
                        if rest.clone() {
                            butlast(fields.clone())
                        } else {
                            fields.clone()
                        }
                    )
                )
            },
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    _ => panic!("non-exhaustive match")
},
_ => panic!("non-exhaustive match")
                                    },
                                    Option::Some ((_, ysa)) => bind(
                                        (*parse)(lhs.clone()),
(({
    let ys_cap = ysa.clone();
    let parse_cap = parse.clone();
    Rc::new(move |p: Pat| -> Option<Pat> {
        bind(
            (*parse_cap)(ys_cap.clone()),
            (({
                let p_cap = p.clone();
                Rc::new(move |q: Pat| -> Option<Pat> {
                    match p_cap.clone() {
                        Pat::PWild => Option::<Pat>::None,
                        Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                        Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                        Pat::PAt (_, _, _) => Option::<Pat>::None,
                        Pat::PLit (_) => Option::<Pat>::None,
                        Pat::PRef (_, _) => Option::<Pat>::None,
                        Pat::PTuple (_) => Option::<Pat>::None,
                        Pat::PCtor (_, _) => Option::<Pat>::None,
                        Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                        Pat::PStruct (_, _, _) => Option::<Pat>::None,
                        Pat::POr (_) => Option::<Pat>::None,
                        Pat::PRange (_, _, _) => Option::<Pat>::None,
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
        )
    })
}) as Rc<dyn Fn(Pat) -> Option<Pat>>)
                                    ),
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            },
                            Option::Some ((Lexeme::Atom (LexKind::PunctTok, _), _)) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                                (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                    Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
                                        Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
    Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
    Option::Some ((Lexeme::Atom (lex_kind, listb), ysa)) => bind(
        generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                     ysa.clone()))),
        (({
            let tab_cap = tab.clone();
            let p_cap = p.clone();
            Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                match a.clone() {
                    (tsa, tail) => if null(tsa.clone()) ||
! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                        Option::<Pat>::None
                    } else {
                        map_option((({
                            let ts_cap = tsa.clone();
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: u64| -> Pat {
                                Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                            let tab_capa = tab_cap.clone();
                            Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                take_name(tab_capa.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
    ),
    Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                let p_cap = p.clone();
                Rc::new(move |a: List<Pat>| -> Pat {
                    (*comp((({
                        let p_capa = p_cap.clone();
                        Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                            Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                        })
                    }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                        Option::Some (aa.clone())
                    })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
                })
            }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(args.clone()))),
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    Option::Some ((Lexeme::Group (Delim::Square, p0), ysa)) => {
        let args = *p0;
        bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(args.clone())),
                         ysa.clone()))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        )
    },
    Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => {
                let fields = ty_csv(args.clone());
                let rest = ! null(fields.clone()) &&
                             <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                             identity::<List<Lexeme>>(List::nil()))));
                let field = (({
                    let parse_cap = parse.clone();
                    let tab_cap = tab.clone();
                    Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                        bind(
                            take_name(tab_cap.clone(), tokens.clone()),
                            (({
                                let parse_capa = parse_cap.clone();
                                Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                    match a.clone() {
                                        (n, more) => if null(more.clone()) {
    Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
} else {
    if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
        map_option((({
            let n_cap = n.clone();
            Rc::new(move |aa: Pat| -> (u64, Pat) {
                (n_cap.clone(), aa.clone())
            })
        }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
    } else {
        Option::<(u64, Pat)>::None
    }
},
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                        )
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
                map_option(
                    (({
                        let rest_cap = rest.clone();
                        let p_cap = p.clone();
                        Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                            Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                        })
                    }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                    ty_map_options(
                        field.clone(),
                        if rest.clone() {
                            butlast(fields.clone())
                        } else {
                            fields.clone()
                        }
                    )
                )
            },
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    _ => panic!("non-exhaustive match")
},
_ => panic!("non-exhaustive match")
                                    },
                                    Option::Some ((_, ysa)) => bind(
                                        (*parse)(lhs.clone()),
(({
    let ys_cap = ysa.clone();
    let parse_cap = parse.clone();
    Rc::new(move |p: Pat| -> Option<Pat> {
        bind(
            (*parse_cap)(ys_cap.clone()),
            (({
                let p_cap = p.clone();
                Rc::new(move |q: Pat| -> Option<Pat> {
                    match p_cap.clone() {
                        Pat::PWild => Option::<Pat>::None,
                        Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                        Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                        Pat::PAt (_, _, _) => Option::<Pat>::None,
                        Pat::PLit (_) => Option::<Pat>::None,
                        Pat::PRef (_, _) => Option::<Pat>::None,
                        Pat::PTuple (_) => Option::<Pat>::None,
                        Pat::PCtor (_, _) => Option::<Pat>::None,
                        Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                        Pat::PStruct (_, _, _) => Option::<Pat>::None,
                        Pat::POr (_) => Option::<Pat>::None,
                        Pat::PRange (_, _, _) => Option::<Pat>::None,
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
        )
    })
}) as Rc<dyn Fn(Pat) -> Option<Pat>>)
                                    ),
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            },
                            Option::Some ((Lexeme::Atom (LexKind::CommentTok, _), _)) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                                (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                    Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
                                        Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
    Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
    Option::Some ((Lexeme::Atom (lex_kind, listb), ysa)) => bind(
        generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                     ysa.clone()))),
        (({
            let tab_cap = tab.clone();
            let p_cap = p.clone();
            Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                match a.clone() {
                    (tsa, tail) => if null(tsa.clone()) ||
! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                        Option::<Pat>::None
                    } else {
                        map_option((({
                            let ts_cap = tsa.clone();
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: u64| -> Pat {
                                Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                            let tab_capa = tab_cap.clone();
                            Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                take_name(tab_capa.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
    ),
    Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                let p_cap = p.clone();
                Rc::new(move |a: List<Pat>| -> Pat {
                    (*comp((({
                        let p_capa = p_cap.clone();
                        Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                            Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                        })
                    }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                        Option::Some (aa.clone())
                    })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
                })
            }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(args.clone()))),
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    Option::Some ((Lexeme::Group (Delim::Square, p0), ysa)) => {
        let args = *p0;
        bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(args.clone())),
                         ysa.clone()))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        )
    },
    Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => {
                let fields = ty_csv(args.clone());
                let rest = ! null(fields.clone()) &&
                             <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                             identity::<List<Lexeme>>(List::nil()))));
                let field = (({
                    let parse_cap = parse.clone();
                    let tab_cap = tab.clone();
                    Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                        bind(
                            take_name(tab_cap.clone(), tokens.clone()),
                            (({
                                let parse_capa = parse_cap.clone();
                                Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                    match a.clone() {
                                        (n, more) => if null(more.clone()) {
    Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
} else {
    if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
        map_option((({
            let n_cap = n.clone();
            Rc::new(move |aa: Pat| -> (u64, Pat) {
                (n_cap.clone(), aa.clone())
            })
        }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
    } else {
        Option::<(u64, Pat)>::None
    }
},
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                        )
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
                map_option(
                    (({
                        let rest_cap = rest.clone();
                        let p_cap = p.clone();
                        Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                            Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                        })
                    }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                    ty_map_options(
                        field.clone(),
                        if rest.clone() {
                            butlast(fields.clone())
                        } else {
                            fields.clone()
                        }
                    )
                )
            },
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    _ => panic!("non-exhaustive match")
},
_ => panic!("non-exhaustive match")
                                    },
                                    Option::Some ((_, ysa)) => bind(
                                        (*parse)(lhs.clone()),
(({
    let ys_cap = ysa.clone();
    let parse_cap = parse.clone();
    Rc::new(move |p: Pat| -> Option<Pat> {
        bind(
            (*parse_cap)(ys_cap.clone()),
            (({
                let p_cap = p.clone();
                Rc::new(move |q: Pat| -> Option<Pat> {
                    match p_cap.clone() {
                        Pat::PWild => Option::<Pat>::None,
                        Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                        Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                        Pat::PAt (_, _, _) => Option::<Pat>::None,
                        Pat::PLit (_) => Option::<Pat>::None,
                        Pat::PRef (_, _) => Option::<Pat>::None,
                        Pat::PTuple (_) => Option::<Pat>::None,
                        Pat::PCtor (_, _) => Option::<Pat>::None,
                        Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                        Pat::PStruct (_, _, _) => Option::<Pat>::None,
                        Pat::POr (_) => Option::<Pat>::None,
                        Pat::PRange (_, _, _) => Option::<Pat>::None,
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
        )
    })
}) as Rc<dyn Fn(Pat) -> Option<Pat>>)
                                    ),
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            },
                            Option::Some ((Lexeme::Group (_, _), _)) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                                (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                    Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
                                        Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
    Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
    Option::Some ((Lexeme::Atom (lex_kind, listb), ysa)) => bind(
        generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                     ysa.clone()))),
        (({
            let tab_cap = tab.clone();
            let p_cap = p.clone();
            Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                match a.clone() {
                    (tsa, tail) => if null(tsa.clone()) ||
! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                        Option::<Pat>::None
                    } else {
                        map_option((({
                            let ts_cap = tsa.clone();
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: u64| -> Pat {
                                Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                            let tab_capa = tab_cap.clone();
                            Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                take_name(tab_capa.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
    ),
    Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                let p_cap = p.clone();
                Rc::new(move |a: List<Pat>| -> Pat {
                    (*comp((({
                        let p_capa = p_cap.clone();
                        Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                            Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                        })
                    }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                        Option::Some (aa.clone())
                    })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
                })
            }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(args.clone()))),
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    Option::Some ((Lexeme::Group (Delim::Square, p0), ysa)) => {
        let args = *p0;
        bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(args.clone())),
                         ysa.clone()))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        )
    },
    Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => {
                let fields = ty_csv(args.clone());
                let rest = ! null(fields.clone()) &&
                             <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                             identity::<List<Lexeme>>(List::nil()))));
                let field = (({
                    let parse_cap = parse.clone();
                    let tab_cap = tab.clone();
                    Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                        bind(
                            take_name(tab_cap.clone(), tokens.clone()),
                            (({
                                let parse_capa = parse_cap.clone();
                                Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                    match a.clone() {
                                        (n, more) => if null(more.clone()) {
    Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
} else {
    if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
        map_option((({
            let n_cap = n.clone();
            Rc::new(move |aa: Pat| -> (u64, Pat) {
                (n_cap.clone(), aa.clone())
            })
        }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
    } else {
        Option::<(u64, Pat)>::None
    }
},
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                        )
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
                map_option(
                    (({
                        let rest_cap = rest.clone();
                        let p_cap = p.clone();
                        Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                            Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                        })
                    }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                    ty_map_options(
                        field.clone(),
                        if rest.clone() {
                            butlast(fields.clone())
                        } else {
                            fields.clone()
                        }
                    )
                )
            },
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    _ => panic!("non-exhaustive match")
},
_ => panic!("non-exhaustive match")
                                    },
                                    Option::Some ((_, ysa)) => bind(
                                        (*parse)(lhs.clone()),
(({
    let ys_cap = ysa.clone();
    let parse_cap = parse.clone();
    Rc::new(move |p: Pat| -> Option<Pat> {
        bind(
            (*parse_cap)(ys_cap.clone()),
            (({
                let p_cap = p.clone();
                Rc::new(move |q: Pat| -> Option<Pat> {
                    match p_cap.clone() {
                        Pat::PWild => Option::<Pat>::None,
                        Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                        Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                        Pat::PAt (_, _, _) => Option::<Pat>::None,
                        Pat::PLit (_) => Option::<Pat>::None,
                        Pat::PRef (_, _) => Option::<Pat>::None,
                        Pat::PTuple (_) => Option::<Pat>::None,
                        Pat::PCtor (_, _) => Option::<Pat>::None,
                        Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                        Pat::PStruct (_, _, _) => Option::<Pat>::None,
                        Pat::POr (_) => Option::<Pat>::None,
                        Pat::PRange (_, _, _) => Option::<Pat>::None,
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
        )
    })
}) as Rc<dyn Fn(Pat) -> Option<Pat>>)
                                    ),
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        Option::Some ((Lexeme::Atom (LexKind::LiteralTok, s), ys)) => match crate::Bytes::uncons(ys.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => map_option(((Rc::new(move |a: Lit| -> Pat {
                                Pat::PLit (a.clone())
                            })) as Rc<dyn Fn(Lit) -> Pat>), read_lit(Lexeme::Atom (LexKind::LiteralTok, s.clone()))),
                            Option::Some ((_, _)) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                                (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                    Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
                                        Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
    Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
    Option::Some ((Lexeme::Atom (lex_kind, listb), ysa)) => bind(
        generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                     ysa.clone()))),
        (({
            let tab_cap = tab.clone();
            let p_cap = p.clone();
            Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                match a.clone() {
                    (tsa, tail) => if null(tsa.clone()) ||
! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                        Option::<Pat>::None
                    } else {
                        map_option((({
                            let ts_cap = tsa.clone();
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: u64| -> Pat {
                                Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                            let tab_capa = tab_cap.clone();
                            Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                take_name(tab_capa.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
    ),
    Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                let p_cap = p.clone();
                Rc::new(move |a: List<Pat>| -> Pat {
                    (*comp((({
                        let p_capa = p_cap.clone();
                        Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                            Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                        })
                    }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                        Option::Some (aa.clone())
                    })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
                })
            }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(args.clone()))),
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    Option::Some ((Lexeme::Group (Delim::Square, p0), ysa)) => {
        let args = *p0;
        bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(args.clone())),
                         ysa.clone()))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        )
    },
    Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => {
                let fields = ty_csv(args.clone());
                let rest = ! null(fields.clone()) &&
                             <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                             identity::<List<Lexeme>>(List::nil()))));
                let field = (({
                    let parse_cap = parse.clone();
                    let tab_cap = tab.clone();
                    Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                        bind(
                            take_name(tab_cap.clone(), tokens.clone()),
                            (({
                                let parse_capa = parse_cap.clone();
                                Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                    match a.clone() {
                                        (n, more) => if null(more.clone()) {
    Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
} else {
    if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
        map_option((({
            let n_cap = n.clone();
            Rc::new(move |aa: Pat| -> (u64, Pat) {
                (n_cap.clone(), aa.clone())
            })
        }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
    } else {
        Option::<(u64, Pat)>::None
    }
},
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                        )
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
                map_option(
                    (({
                        let rest_cap = rest.clone();
                        let p_cap = p.clone();
                        Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                            Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                        })
                    }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                    ty_map_options(
                        field.clone(),
                        if rest.clone() {
                            butlast(fields.clone())
                        } else {
                            fields.clone()
                        }
                    )
                )
            },
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    _ => panic!("non-exhaustive match")
},
_ => panic!("non-exhaustive match")
                                    },
                                    Option::Some ((_, ysa)) => bind(
                                        (*parse)(lhs.clone()),
(({
    let ys_cap = ysa.clone();
    let parse_cap = parse.clone();
    Rc::new(move |p: Pat| -> Option<Pat> {
        bind(
            (*parse_cap)(ys_cap.clone()),
            (({
                let p_cap = p.clone();
                Rc::new(move |q: Pat| -> Option<Pat> {
                    match p_cap.clone() {
                        Pat::PWild => Option::<Pat>::None,
                        Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                        Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                        Pat::PAt (_, _, _) => Option::<Pat>::None,
                        Pat::PLit (_) => Option::<Pat>::None,
                        Pat::PRef (_, _) => Option::<Pat>::None,
                        Pat::PTuple (_) => Option::<Pat>::None,
                        Pat::PCtor (_, _) => Option::<Pat>::None,
                        Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                        Pat::PStruct (_, _, _) => Option::<Pat>::None,
                        Pat::POr (_) => Option::<Pat>::None,
                        Pat::PRange (_, _, _) => Option::<Pat>::None,
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
        )
    })
}) as Rc<dyn Fn(Pat) -> Option<Pat>>)
                                    ),
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        Option::Some ((Lexeme::Atom (LexKind::PunctTok, s), ys)) => if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"&"))) {
                            match take_mut(ys.clone()) {
                                (m, more) => map_option((({
                                    let m_cap = m.clone();
                                    Rc::new(move |a: Pat| -> Pat {
                                        Pat::PRef (m_cap.clone(), Box::new(a.clone()))
                                    })
                                }) as Rc<dyn Fn(Pat) -> Pat>), (*parse)(more.clone())),
                                _ => panic!("non-exhaustive match")
                            }
                        } else {
                            if crate::Bytes::text_equal(s.clone(), identity::<List<u8>>(List::literal(b"-"))) {
                                map_option(((Rc::new(move |a: Lit| -> Pat {
                                    Pat::PLit (a.clone())
                                })) as Rc<dyn Fn(Lit) -> Pat>), read_pattern_integer(ts.clone()))
                            } else {
                                Option::<Pat>::None
                            }
                        },
                        Option::Some ((Lexeme::Atom (LexKind::CommentTok, s), ys)) => match crate::Bytes::uncons(ys.clone()) {
                            Option::<(Lexeme, List<Lexeme>)>::None => map_option(((Rc::new(move |a: Lit| -> Pat {
                                Pat::PLit (a.clone())
                            })) as Rc<dyn Fn(Lit) -> Pat>), read_lit(Lexeme::Atom (LexKind::CommentTok, s.clone()))),
                            Option::Some ((_, _)) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                                (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                    Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
                                        Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
    Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
    Option::Some ((Lexeme::Atom (lex_kind, listb), ysa)) => bind(
        generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                     ysa.clone()))),
        (({
            let tab_cap = tab.clone();
            let p_cap = p.clone();
            Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                match a.clone() {
                    (tsa, tail) => if null(tsa.clone()) ||
! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                        Option::<Pat>::None
                    } else {
                        map_option((({
                            let ts_cap = tsa.clone();
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: u64| -> Pat {
                                Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                            let tab_capa = tab_cap.clone();
                            Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                take_name(tab_capa.clone(), aa.clone())
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                    },
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
    ),
    Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                let p_cap = p.clone();
                Rc::new(move |a: List<Pat>| -> Pat {
                    (*comp((({
                        let p_capa = p_cap.clone();
                        Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                            Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                        })
                    }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                        Option::Some (aa.clone())
                    })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
                })
            }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(args.clone()))),
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    Option::Some ((Lexeme::Group (Delim::Square, p0), ysa)) => {
        let args = *p0;
        bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(args.clone())),
                         ysa.clone()))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        )
    },
    Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
        let args = *p0;
        match crate::Bytes::uncons(ysa.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => {
                let fields = ty_csv(args.clone());
                let rest = ! null(fields.clone()) &&
                             <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                             identity::<List<Lexeme>>(List::nil()))));
                let field = (({
                    let parse_cap = parse.clone();
                    let tab_cap = tab.clone();
                    Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                        bind(
                            take_name(tab_cap.clone(), tokens.clone()),
                            (({
                                let parse_capa = parse_cap.clone();
                                Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                    match a.clone() {
                                        (n, more) => if null(more.clone()) {
    Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
} else {
    if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
        map_option((({
            let n_cap = n.clone();
            Rc::new(move |aa: Pat| -> (u64, Pat) {
                (n_cap.clone(), aa.clone())
            })
        }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
    } else {
        Option::<(u64, Pat)>::None
    }
},
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                        )
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
                map_option(
                    (({
                        let rest_cap = rest.clone();
                        let p_cap = p.clone();
                        Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                            Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                        })
                    }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                    ty_map_options(
                        field.clone(),
                        if rest.clone() {
                            butlast(fields.clone())
                        } else {
                            fields.clone()
                        }
                    )
                )
            },
            Option::Some ((y, ysb)) => bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(args.clone())),
                             identity::<List<Lexeme>>(List::cons(y.clone(),
                ysb.clone()))))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    },
    _ => panic!("non-exhaustive match")
},
_ => panic!("non-exhaustive match")
                                    },
                                    Option::Some ((_, ysa)) => bind(
                                        (*parse)(lhs.clone()),
(({
    let ys_cap = ysa.clone();
    let parse_cap = parse.clone();
    Rc::new(move |p: Pat| -> Option<Pat> {
        bind(
            (*parse_cap)(ys_cap.clone()),
            (({
                let p_cap = p.clone();
                Rc::new(move |q: Pat| -> Option<Pat> {
                    match p_cap.clone() {
                        Pat::PWild => Option::<Pat>::None,
                        Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                        Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                        Pat::PAt (_, _, _) => Option::<Pat>::None,
                        Pat::PLit (_) => Option::<Pat>::None,
                        Pat::PRef (_, _) => Option::<Pat>::None,
                        Pat::PTuple (_) => Option::<Pat>::None,
                        Pat::PCtor (_, _) => Option::<Pat>::None,
                        Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                        Pat::PStruct (_, _, _) => Option::<Pat>::None,
                        Pat::POr (_) => Option::<Pat>::None,
                        Pat::PRange (_, _, _) => Option::<Pat>::None,
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
        )
    })
}) as Rc<dyn Fn(Pat) -> Option<Pat>>)
                                    ),
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            },
                            _ => panic!("non-exhaustive match")
                        },
                        Option::Some ((Lexeme::Group (Delim::Round, p0), ys)) => {
                            let args = *p0;
                            match crate::Bytes::uncons(ys.clone()) {
                                Option::<(Lexeme, List<Lexeme>)>::None => match crate::Bytes::uncons(args.clone()) {
                                    Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PLit (Lit::LUnit)),
                                    Option::Some ((_, _)) => if <List<List<Lexeme>> as Equal>::equal(ty_parts(ty_sym(identity::<List<u8>>(List::literal(b","))), args.clone()), identity::<List<List<Lexeme>>>(List::cons(args.clone(),
         identity::<List<List<Lexeme>>>(List::nil())))) {
                                        (*parse)(args.clone())
                                    } else {
                                        map_option(((Rc::new(move |a: List<Pat>| -> Pat {
    Pat::PTuple (Box::new(a.clone()))
})) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(args.clone())))
                                    },
                                    _ => panic!("non-exhaustive match")
                                },
                                Option::Some ((_, _)) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                                    (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                        Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
    Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
    Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
        Option::Some ((Lexeme::Atom (lex_kind, listb), ysa)) => bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                         ysa.clone()))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        ),
        Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
            let argsa = *p0;
            match crate::Bytes::uncons(ysa.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                    let p_cap = p.clone();
                    Rc::new(move |a: List<Pat>| -> Pat {
                        (*comp((({
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                                Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                            })
                        }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                            Option::Some (aa.clone())
                        })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
                    })
                }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(argsa.clone()))),
                Option::Some ((y, ysb)) => bind(
                    generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(argsa.clone())),
                                 identity::<List<Lexeme>>(List::cons(y.clone(),
                    ysb.clone()))))),
                    (({
                        let tab_cap = tab.clone();
                        let p_cap = p.clone();
                        Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                            match a.clone() {
                                (tsa, tail) => if null(tsa.clone()) ||
            ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                    Option::<Pat>::None
                                } else {
                                    map_option((({
                                        let ts_cap = tsa.clone();
let p_capa = p_cap.clone();
Rc::new(move |aa: u64| -> Pat {
    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                        let tab_capa = tab_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
    take_name(tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        },
        Option::Some ((Lexeme::Group (Delim::Square, p0), ysa)) => {
            let argsa = *p0;
            bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(argsa.clone())),
                             ysa.clone()))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            )
        },
        Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
            let argsa = *p0;
            match crate::Bytes::uncons(ysa.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => {
                    let fields = ty_csv(argsa.clone());
                    let rest = ! null(fields.clone()) &&
                                 <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                                 identity::<List<Lexeme>>(List::nil()))));
                    let field = (({
                        let parse_cap = parse.clone();
                        let tab_cap = tab.clone();
                        Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                            bind(
                                take_name(tab_cap.clone(), tokens.clone()),
                                (({
                                    let parse_capa = parse_cap.clone();
                                    Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                        match a.clone() {
    (n, more) => if null(more.clone()) {
        Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
    } else {
        if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
            map_option((({
                let n_cap = n.clone();
                Rc::new(move |aa: Pat| -> (u64, Pat) {
                    (n_cap.clone(), aa.clone())
                })
            }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
        } else {
            Option::<(u64, Pat)>::None
        }
    },
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                            )
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
                    map_option(
                        (({
                            let rest_cap = rest.clone();
                            let p_cap = p.clone();
                            Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                                Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                            })
                        }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                        ty_map_options(
                            field.clone(),
                            if rest.clone() {
                                butlast(fields.clone())
                            } else {
                                fields.clone()
                            }
                        )
                    )
                },
                Option::Some ((y, ysb)) => bind(
                    generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(argsa.clone())),
                                 identity::<List<Lexeme>>(List::cons(y.clone(),
                    ysb.clone()))))),
                    (({
                        let tab_cap = tab.clone();
                        let p_cap = p.clone();
                        Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                            match a.clone() {
                                (tsa, tail) => if null(tsa.clone()) ||
            ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                    Option::<Pat>::None
                                } else {
                                    map_option((({
                                        let ts_cap = tsa.clone();
let p_capa = p_cap.clone();
Rc::new(move |aa: u64| -> Pat {
    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                        let tab_capa = tab_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
    take_name(tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        },
        _ => panic!("non-exhaustive match")
    },
    _ => panic!("non-exhaustive match")
},
Option::Some ((_, ysa)) => bind(
    (*parse)(lhs.clone()),
    (({
        let ys_cap = ysa.clone();
        let parse_cap = parse.clone();
        Rc::new(move |p: Pat| -> Option<Pat> {
            bind(
                (*parse_cap)(ys_cap.clone()),
                (({
                    let p_cap = p.clone();
                    Rc::new(move |q: Pat| -> Option<Pat> {
                        match p_cap.clone() {
                            Pat::PWild => Option::<Pat>::None,
                            Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                            Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                            Pat::PAt (_, _, _) => Option::<Pat>::None,
                            Pat::PLit (_) => Option::<Pat>::None,
                            Pat::PRef (_, _) => Option::<Pat>::None,
                            Pat::PTuple (_) => Option::<Pat>::None,
                            Pat::PCtor (_, _) => Option::<Pat>::None,
                            Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                            Pat::PStruct (_, _, _) => Option::<Pat>::None,
                            Pat::POr (_) => Option::<Pat>::None,
                            Pat::PRange (_, _, _) => Option::<Pat>::None,
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
            )
        })
    }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
),
_ => panic!("non-exhaustive match")
                                    },
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        },
                        Option::Some ((Lexeme::Group (Delim::Square, p0), ys)) => {
                            let args = *p0;
                            match crate::Bytes::uncons(ys.clone()) {
                                Option::<(Lexeme, List<Lexeme>)>::None => map_option(((Rc::new(move |a: Lit| -> Pat {
                                    Pat::PLit (a.clone())
                                })) as Rc<dyn Fn(Lit) -> Pat>), read_lit(Lexeme::Group (Delim::Square, Box::new(args.clone())))),
                                Option::Some ((_, _)) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                                    (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                        Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
    Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
    Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
        Option::Some ((Lexeme::Atom (lex_kind, listb), ysa)) => bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                         ysa.clone()))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        ),
        Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
            let argsa = *p0;
            match crate::Bytes::uncons(ysa.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                    let p_cap = p.clone();
                    Rc::new(move |a: List<Pat>| -> Pat {
                        (*comp((({
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                                Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                            })
                        }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                            Option::Some (aa.clone())
                        })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
                    })
                }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(argsa.clone()))),
                Option::Some ((y, ysb)) => bind(
                    generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(argsa.clone())),
                                 identity::<List<Lexeme>>(List::cons(y.clone(),
                    ysb.clone()))))),
                    (({
                        let tab_cap = tab.clone();
                        let p_cap = p.clone();
                        Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                            match a.clone() {
                                (tsa, tail) => if null(tsa.clone()) ||
            ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                    Option::<Pat>::None
                                } else {
                                    map_option((({
                                        let ts_cap = tsa.clone();
let p_capa = p_cap.clone();
Rc::new(move |aa: u64| -> Pat {
    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                        let tab_capa = tab_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
    take_name(tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        },
        Option::Some ((Lexeme::Group (Delim::Square, p0), ysa)) => {
            let argsa = *p0;
            bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(argsa.clone())),
                             ysa.clone()))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            )
        },
        Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
            let argsa = *p0;
            match crate::Bytes::uncons(ysa.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => {
                    let fields = ty_csv(argsa.clone());
                    let rest = ! null(fields.clone()) &&
                                 <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                                 identity::<List<Lexeme>>(List::nil()))));
                    let field = (({
                        let parse_cap = parse.clone();
                        let tab_cap = tab.clone();
                        Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                            bind(
                                take_name(tab_cap.clone(), tokens.clone()),
                                (({
                                    let parse_capa = parse_cap.clone();
                                    Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                        match a.clone() {
    (n, more) => if null(more.clone()) {
        Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
    } else {
        if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
            map_option((({
                let n_cap = n.clone();
                Rc::new(move |aa: Pat| -> (u64, Pat) {
                    (n_cap.clone(), aa.clone())
                })
            }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
        } else {
            Option::<(u64, Pat)>::None
        }
    },
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                            )
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
                    map_option(
                        (({
                            let rest_cap = rest.clone();
                            let p_cap = p.clone();
                            Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                                Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                            })
                        }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                        ty_map_options(
                            field.clone(),
                            if rest.clone() {
                                butlast(fields.clone())
                            } else {
                                fields.clone()
                            }
                        )
                    )
                },
                Option::Some ((y, ysb)) => bind(
                    generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(argsa.clone())),
                                 identity::<List<Lexeme>>(List::cons(y.clone(),
                    ysb.clone()))))),
                    (({
                        let tab_cap = tab.clone();
                        let p_cap = p.clone();
                        Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                            match a.clone() {
                                (tsa, tail) => if null(tsa.clone()) ||
            ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                    Option::<Pat>::None
                                } else {
                                    map_option((({
                                        let ts_cap = tsa.clone();
let p_capa = p_cap.clone();
Rc::new(move |aa: u64| -> Pat {
    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                        let tab_capa = tab_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
    take_name(tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        },
        _ => panic!("non-exhaustive match")
    },
    _ => panic!("non-exhaustive match")
},
Option::Some ((_, ysa)) => bind(
    (*parse)(lhs.clone()),
    (({
        let ys_cap = ysa.clone();
        let parse_cap = parse.clone();
        Rc::new(move |p: Pat| -> Option<Pat> {
            bind(
                (*parse_cap)(ys_cap.clone()),
                (({
                    let p_cap = p.clone();
                    Rc::new(move |q: Pat| -> Option<Pat> {
                        match p_cap.clone() {
                            Pat::PWild => Option::<Pat>::None,
                            Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                            Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                            Pat::PAt (_, _, _) => Option::<Pat>::None,
                            Pat::PLit (_) => Option::<Pat>::None,
                            Pat::PRef (_, _) => Option::<Pat>::None,
                            Pat::PTuple (_) => Option::<Pat>::None,
                            Pat::PCtor (_, _) => Option::<Pat>::None,
                            Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                            Pat::PStruct (_, _, _) => Option::<Pat>::None,
                            Pat::POr (_) => Option::<Pat>::None,
                            Pat::PRange (_, _, _) => Option::<Pat>::None,
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
            )
        })
    }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
),
_ => panic!("non-exhaustive match")
                                    },
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        },
                        Option::Some ((Lexeme::Group (Delim::Curly, p0), ys)) => {
                            let args = *p0;
                            match crate::Bytes::uncons(ys.clone()) {
                                Option::<(Lexeme, List<Lexeme>)>::None => map_option(((Rc::new(move |a: Lit| -> Pat {
                                    Pat::PLit (a.clone())
                                })) as Rc<dyn Fn(Lit) -> Pat>), read_lit(Lexeme::Group (Delim::Curly, Box::new(args.clone())))),
                                Option::Some ((_, _)) => match split_plain(ty_sym(identity::<List<u8>>(List::literal(b"@"))), ts.clone()) {
                                    (lhs, xs) => match crate::Bytes::uncons(xs.clone()) {
                                        Option::<(Lexeme, List<Lexeme>)>::None => match read_path(tab.clone(), ts.clone()) {
    Option::<(List<u64>, List<Lexeme>)>::None => Option::<Pat>::None,
    Option::Some ((p, xsa)) => match crate::Bytes::uncons(xsa.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => Option::Some (Pat::PCtor (PathRef::PathRef (p.clone(), Option::<List<u64>>::None), Box::new(Option::<List<Pat>>::None))),
        Option::Some ((Lexeme::Atom (lex_kind, listb), ysa)) => bind(
            generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Atom (lex_kind.clone(), listb.clone()),
                         ysa.clone()))),
            (({
                let tab_cap = tab.clone();
                let p_cap = p.clone();
                Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                    match a.clone() {
                        (tsa, tail) => if null(tsa.clone()) ||
    ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                            Option::<Pat>::None
                        } else {
                            map_option((({
                                let ts_cap = tsa.clone();
                                let p_capa = p_cap.clone();
                                Rc::new(move |aa: u64| -> Pat {
                                    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                let tab_capa = tab_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                    take_name(tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                        },
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
        ),
        Option::Some ((Lexeme::Group (Delim::Round, p0), ysa)) => {
            let argsa = *p0;
            match crate::Bytes::uncons(ysa.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => map_option((({
                    let p_cap = p.clone();
                    Rc::new(move |a: List<Pat>| -> Pat {
                        (*comp((({
                            let p_capa = p_cap.clone();
                            Rc::new(move |aa: Option<List<Pat>>| -> Pat {
                                Pat::PCtor (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), Box::new(aa.clone()))
                            })
                        }) as Rc<dyn Fn(Option<List<Pat>>) -> Pat>), ((Rc::new(move |aa: List<Pat>| -> Option<List<Pat>> {
                            Option::Some (aa.clone())
                        })) as Rc<dyn Fn(List<Pat>) -> Option<List<Pat>>>)))(a.clone())
                    })
                }) as Rc<dyn Fn(List<Pat>) -> Pat>), ty_map_options(parse.clone(), ty_csv(argsa.clone()))),
                Option::Some ((y, ysb)) => bind(
                    generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Round, Box::new(argsa.clone())),
                                 identity::<List<Lexeme>>(List::cons(y.clone(),
                    ysb.clone()))))),
                    (({
                        let tab_cap = tab.clone();
                        let p_cap = p.clone();
                        Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                            match a.clone() {
                                (tsa, tail) => if null(tsa.clone()) ||
            ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                    Option::<Pat>::None
                                } else {
                                    map_option((({
                                        let ts_cap = tsa.clone();
let p_capa = p_cap.clone();
Rc::new(move |aa: u64| -> Pat {
    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                        let tab_capa = tab_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
    take_name(tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        },
        Option::Some ((Lexeme::Group (Delim::Square, p0), ysa)) => {
            let argsa = *p0;
            bind(
                generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Square, Box::new(argsa.clone())),
                             ysa.clone()))),
                (({
                    let tab_cap = tab.clone();
                    let p_cap = p.clone();
                    Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                        match a.clone() {
                            (tsa, tail) => if null(tsa.clone()) ||
        ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                Option::<Pat>::None
                            } else {
                                map_option((({
                                    let ts_cap = tsa.clone();
                                    let p_capa = p_cap.clone();
                                    Rc::new(move |aa: u64| -> Pat {
                                        Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                    let tab_capa = tab_cap.clone();
                                    Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                                        take_name(tab_capa.clone(), aa.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
            )
        },
        Option::Some ((Lexeme::Group (Delim::Curly, p0), ysa)) => {
            let argsa = *p0;
            match crate::Bytes::uncons(ysa.clone()) {
                Option::<(Lexeme, List<Lexeme>)>::None => {
                    let fields = ty_csv(argsa.clone());
                    let rest = ! null(fields.clone()) &&
                                 <List<Lexeme> as Equal>::equal(last(fields.clone()), identity::<List<Lexeme>>(List::cons(ty_sym(identity::<List<u8>>(List::literal(b".."))),
                                 identity::<List<Lexeme>>(List::nil()))));
                    let field = (({
                        let parse_cap = parse.clone();
                        let tab_cap = tab.clone();
                        Rc::new(move |tokens: List<Lexeme>| -> Option<(u64, Pat)> {
                            bind(
                                take_name(tab_cap.clone(), tokens.clone()),
                                (({
                                    let parse_capa = parse_cap.clone();
                                    Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(u64, Pat)> {
                                        match a.clone() {
    (n, more) => if null(more.clone()) {
        Option::Some ((n.clone(), Pat::PRawIdent (n.clone())))
    } else {
        if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b":"))), more.clone()) {
            map_option((({
                let n_cap = n.clone();
                Rc::new(move |aa: Pat| -> (u64, Pat) {
                    (n_cap.clone(), aa.clone())
                })
            }) as Rc<dyn Fn(Pat) -> (u64, Pat)>), (*parse_capa)(tl(more.clone())))
        } else {
            Option::<(u64, Pat)>::None
        }
    },
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(u64, Pat)>>)
                            )
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, Pat)>>);
                    map_option(
                        (({
                            let rest_cap = rest.clone();
                            let p_cap = p.clone();
                            Rc::new(move |fs: List<(u64, Pat)>| -> Pat {
                                Pat::PStruct (PathRef::PathRef (p_cap.clone(), Option::<List<u64>>::None), Box::new(fs.clone()), rest_cap.clone())
                            })
                        }) as Rc<dyn Fn(List<(u64, Pat)>) -> Pat>),
                        ty_map_options(
                            field.clone(),
                            if rest.clone() {
                                butlast(fields.clone())
                            } else {
                                fields.clone()
                            }
                        )
                    )
                },
                Option::Some ((y, ysb)) => bind(
                    generic_args((match (fuel.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), tab.clone(), identity::<List<Lexeme>>(List::cons(Lexeme::Group (Delim::Curly, Box::new(argsa.clone())),
                                 identity::<List<Lexeme>>(List::cons(y.clone(),
                    ysb.clone()))))),
                    (({
                        let tab_cap = tab.clone();
                        let p_cap = p.clone();
                        Rc::new(move |a: (List<Ty>, List<Lexeme>)| -> Option<Pat> {
                            match a.clone() {
                                (tsa, tail) => if null(tsa.clone()) ||
            ! ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"::"))), tail.clone()) {
                                    Option::<Pat>::None
                                } else {
                                    map_option((({
                                        let ts_cap = tsa.clone();
let p_capa = p_cap.clone();
Rc::new(move |aa: u64| -> Pat {
    Pat::PAssocUnit (PathRef::PathRef (p_capa.clone(), Option::<List<u64>>::None), ts_cap.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(u64) -> Pat>), whole((({
                                        let tab_capa = tab_cap.clone();
Rc::new(move |aa: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
    take_name(tab_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), tl(tail.clone())))
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((List<Ty>, List<Lexeme>)) -> Option<Pat>>)
                ),
                _ => panic!("non-exhaustive match")
            }
        },
        _ => panic!("non-exhaustive match")
    },
    _ => panic!("non-exhaustive match")
},
Option::Some ((_, ysa)) => bind(
    (*parse)(lhs.clone()),
    (({
        let ys_cap = ysa.clone();
        let parse_cap = parse.clone();
        Rc::new(move |p: Pat| -> Option<Pat> {
            bind(
                (*parse_cap)(ys_cap.clone()),
                (({
                    let p_cap = p.clone();
                    Rc::new(move |q: Pat| -> Option<Pat> {
                        match p_cap.clone() {
                            Pat::PWild => Option::<Pat>::None,
                            Pat::PRawIdent (n) => Option::Some (Pat::PAt (Mut::Shared, Ident::Raw (n.clone()), Box::new(q.clone()))),
                            Pat::PVar (m, n) => Option::Some (Pat::PAt (m.clone(), n.clone(), Box::new(q.clone()))),
                            Pat::PAt (_, _, _) => Option::<Pat>::None,
                            Pat::PLit (_) => Option::<Pat>::None,
                            Pat::PRef (_, _) => Option::<Pat>::None,
                            Pat::PTuple (_) => Option::<Pat>::None,
                            Pat::PCtor (_, _) => Option::<Pat>::None,
                            Pat::PAssocUnit (_, _, _) => Option::<Pat>::None,
                            Pat::PStruct (_, _, _) => Option::<Pat>::None,
                            Pat::POr (_) => Option::<Pat>::None,
                            Pat::PRange (_, _, _) => Option::<Pat>::None,
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
            )
        })
    }) as Rc<dyn Fn(Pat) -> Option<Pat>>)
),
_ => panic!("non-exhaustive match")
                                    },
                                    _ => panic!("non-exhaustive match")
                                },
                                _ => panic!("non-exhaustive match")
                            }
                        },
                        _ => panic!("non-exhaustive match")
                    },
                    Option::Some (a) => Option::Some (a.clone()),
                    _ => panic!("non-exhaustive match")
                }
            }
        }
    }
}

pub fn read_param
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<(Pat, Ty)> {
    match crate::Bytes::uncons(ty_parts(ty_sym(identity::<List<u8>>(List::literal(b":"))), ts.clone())) {
        Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => Option::<(Pat, Ty)>::None,
        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => Option::<(Pat, Ty)>::None,
            Option::Some ((ya, ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => bind(
                    read_pattern(fuel.clone(), tab.clone(), y.clone()),
                    (({
                        let ya_cap = ya.clone();
                        let tab_cap = tab.clone();
                        let fuel_cap = fuel.clone();
                        Rc::new(move |lhs: Pat| -> Option<(Pat, Ty)> {
                            bind(
                                whole((({
                                    let tab_capa = tab_cap.clone();
                                    let fuel_capa = fuel_cap.clone();
                                    Rc::new(move |a: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                                        read_type(fuel_capa.clone(), tab_capa.clone(), a.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), ya_cap.clone()),
                                (({
                                    let lhs_cap = lhs.clone();
                                    Rc::new(move |rhs: Ty| -> Option<(Pat, Ty)> {
                                        Option::Some ((lhs_cap.clone(), rhs.clone()))
                                    })
                                }) as Rc<dyn Fn(Ty) -> Option<(Pat, Ty)>>)
                            )
                        })
                    }) as Rc<dyn Fn(Pat) -> Option<(Pat, Ty)>>)
                ),
                Option::Some ((_, _)) => Option::<(Pat, Ty)>::None,
                _ => panic!("non-exhaustive match")
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_bounds
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<List<Bound>> {
    ty_map_options((({
        let tab_cap = tab.clone();
        let fuel_cap = fuel.clone();
        Rc::new(move |a: List<Lexeme>| -> Option<Bound> {
            read_bound(fuel_cap.clone(), tab_cap.clone(), a.clone())
        })
    }) as Rc<dyn Fn(List<Lexeme>) -> Option<Bound>>), ty_parts(ty_sym(identity::<List<u8>>(List::literal(b"+"))), ts.clone()))
}

pub fn read_where_pred
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<Wpred> {
    match crate::Bytes::uncons(ty_parts(ty_sym(identity::<List<u8>>(List::literal(b":"))), ts.clone())) {
        Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => Option::<Wpred>::None,
        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => Option::<Wpred>::None,
            Option::Some ((ya, ysa)) => match crate::Bytes::uncons(ysa.clone()) {
                Option::<(List<Lexeme>, List<List<Lexeme>>)>::None => match crate::Bytes::uncons(y.clone()) {
                    Option::<(Lexeme, List<Lexeme>)>::None => bind(
                        whole((({
                            let tab_cap = tab.clone();
                            let fuel_cap = fuel.clone();
                            Rc::new(move |a: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                                read_type(fuel_cap.clone(), tab_cap.clone(), a.clone())
                            })
                        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), y.clone()),
                        (({
                            let ya_cap = ya.clone();
                            let tab_cap = tab.clone();
                            let fuel_cap = fuel.clone();
                            Rc::new(move |t: Ty| -> Option<Wpred> {
                                map_option((({
                                    let t_cap = t.clone();
                                    Rc::new(move |a: List<Bound>| -> Wpred {
                                        Wpred::WType (t_cap.clone(), a.clone())
                                    })
                                }) as Rc<dyn Fn(List<Bound>) -> Wpred>), read_bounds(fuel_cap.clone(), tab_cap.clone(), ya_cap.clone()))
                            })
                        }) as Rc<dyn Fn(Ty) -> Option<Wpred>>)
                    ),
                    Option::Some ((yb, ysb)) => match crate::Bytes::uncons(ysb.clone()) {
                        Option::<(Lexeme, List<Lexeme>)>::None => match read_lifetime(tab.clone(), yb.clone()) {
                            Option::<Lt>::None => bind(
                                whole((({
                                    let tab_cap = tab.clone();
                                    let fuel_cap = fuel.clone();
                                    Rc::new(move |a: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                                        read_type(fuel_cap.clone(), tab_cap.clone(), a.clone())
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), y.clone()),
                                (({
                                    let ya_cap = ya.clone();
                                    let tab_cap = tab.clone();
                                    let fuel_cap = fuel.clone();
                                    Rc::new(move |t: Ty| -> Option<Wpred> {
                                        map_option((({
    let t_cap = t.clone();
    Rc::new(move |a: List<Bound>| -> Wpred {
        Wpred::WType (t_cap.clone(), a.clone())
    })
}) as Rc<dyn Fn(List<Bound>) -> Wpred>), read_bounds(fuel_cap.clone(), tab_cap.clone(), ya_cap.clone()))
                                    })
                                }) as Rc<dyn Fn(Ty) -> Option<Wpred>>)
                            ),
                            Option::Some (l) => map_option((({
                                let l_cap = l.clone();
                                Rc::new(move |a: List<Lt>| -> Wpred {
                                    Wpred::WLifetime (l_cap.clone(), a.clone())
                                })
                            }) as Rc<dyn Fn(List<Lt>) -> Wpred>), ty_map_options(
                                (({
                                    let tab_cap = tab.clone();
                                    Rc::new(move |xs: List<Lexeme>| -> Option<Lt> {
                                        match crate::Bytes::uncons(xs.clone()) {
    Option::<(Lexeme, List<Lexeme>)>::None => Option::<Lt>::None,
    Option::Some ((yc, ysc)) => match crate::Bytes::uncons(ysc.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => read_lifetime(tab_cap.clone(), yc.clone()),
        Option::Some ((_, _)) => Option::<Lt>::None,
        _ => panic!("non-exhaustive match")
    },
    _ => panic!("non-exhaustive match")
}
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<Lt>>),
                                ty_parts(ty_sym(identity::<List<u8>>(List::literal(b"+"))), ya.clone())
                            )),
                            _ => panic!("non-exhaustive match")
                        },
                        Option::Some ((_, _)) => bind(
                            whole((({
                                let tab_cap = tab.clone();
                                let fuel_cap = fuel.clone();
                                Rc::new(move |a: List<Lexeme>| -> Option<(Ty, List<Lexeme>)> {
                                    read_type(fuel_cap.clone(), tab_cap.clone(), a.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Ty, List<Lexeme>)>>), y.clone()),
                            (({
                                let ya_cap = ya.clone();
                                let tab_cap = tab.clone();
                                let fuel_cap = fuel.clone();
                                Rc::new(move |t: Ty| -> Option<Wpred> {
                                    map_option((({
                                        let t_cap = t.clone();
Rc::new(move |a: List<Bound>| -> Wpred {
    Wpred::WType (t_cap.clone(), a.clone())
})
                                    }) as Rc<dyn Fn(List<Bound>) -> Wpred>), read_bounds(fuel_cap.clone(), tab_cap.clone(), ya_cap.clone()))
                                })
                            }) as Rc<dyn Fn(Ty) -> Option<Wpred>>)
                        ),
                        _ => panic!("non-exhaustive match")
                    },
                    _ => panic!("non-exhaustive match")
                },
                Option::Some ((_, _)) => Option::<Wpred>::None,
                _ => panic!("non-exhaustive match")
            },
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn token_name (x: List<u8>) -> Lexeme {
    Lexeme::Atom (LexKind::NameTok, x.clone())
}

pub fn read_where
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<(List<Wpred>, List<Lexeme>)> {
    if ty_starts(token_name(identity::<List<u8>>(List::literal(b"where"))), ts.clone()) {
        match (take_while(((Rc::new(move |a: Lexeme| -> bool {
            (*comp(((Rc::new(move |aa: bool| -> bool {
                ! aa.clone()
            })) as Rc<dyn Fn(bool) -> bool>), ((Rc::new(move |aa: Lexeme| -> bool {
                header_end(aa.clone())
            })) as Rc<dyn Fn(Lexeme) -> bool>)))(a.clone())
        })) as Rc<dyn Fn(Lexeme) -> bool>), tl(ts.clone())), drop_while(((Rc::new(move |a: Lexeme| -> bool {
            (*comp(((Rc::new(move |aa: bool| -> bool {
                ! aa.clone()
            })) as Rc<dyn Fn(bool) -> bool>), ((Rc::new(move |aa: Lexeme| -> bool {
                header_end(aa.clone())
            })) as Rc<dyn Fn(Lexeme) -> bool>)))(a.clone())
        })) as Rc<dyn Fn(Lexeme) -> bool>), tl(ts.clone()))) {
            (body, rest) => bind(
                ty_map_options((({
                    let tab_cap = tab.clone();
                    let fuel_cap = fuel.clone();
                    Rc::new(move |a: List<Lexeme>| -> Option<Wpred> {
                        read_where_pred(fuel_cap.clone(), tab_cap.clone(), a.clone())
                    })
                }) as Rc<dyn Fn(List<Lexeme>) -> Option<Wpred>>), ty_csv(body.clone())),
                (({
                    let rest_cap = rest.clone();
                    Rc::new(move |ws: List<Wpred>| -> Option<(List<Wpred>, List<Lexeme>)> {
                        if null(ws.clone()) {
                            Option::<(List<Wpred>, List<Lexeme>)>::None
                        } else {
                            Option::Some ((ws.clone(), rest_cap.clone()))
                        }
                    })
                }) as Rc<dyn Fn(List<Wpred>) -> Option<(List<Wpred>, List<Lexeme>)>>)
            ),
            _ => panic!("non-exhaustive match")
        }
    } else {
        Option::Some ((identity::<List<Wpred>>(List::nil()), ts.clone()))
    }
}

pub fn after_token (t: Lexeme, ts: List<Lexeme>) -> Option<List<Lexeme>> {
    if ty_starts(t.clone(), ts.clone()) {
        Option::Some (tl(ts.clone()))
    } else {
        Option::<List<Lexeme>>::None
    }
}

pub fn read_gparam
    (fuel: BigInt, tab: Symtab, ts: List<Lexeme>) -> Option<Gparam> {
    match crate::Bytes::uncons(ts.clone()) {
        Option::<(Lexeme, List<Lexeme>)>::None => bind(
            take_name(tab.clone(), ts.clone()),
            (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: (u64, List<Lexeme>)| -> Option<Gparam> {
                    match a.clone() {
                        (n, rest) => bind(
                            after_token(ty_sym(identity::<List<u8>>(List::literal(b":"))), rest.clone()),
                            (({
                                let tab_capa = tab_cap.clone();
                                let fuel_capa = fuel_cap.clone();
                                let n_cap = n.clone();
                                Rc::new(move |rhs: List<Lexeme>| -> Option<Gparam> {
                                    map_option((({
                                        let n_capa = n_cap.clone();
Rc::new(move |aa: List<Bound>| -> Gparam {
    Gparam::GPType (n_capa.clone(), aa.clone())
})
                                    }) as Rc<dyn Fn(List<Bound>) -> Gparam>), read_bounds(fuel_capa.clone(), tab_capa.clone(), rhs.clone()))
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<Gparam>>)
                        ),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<Gparam>>)
        ),
        Option::Some ((y, ys)) => match crate::Bytes::uncons(ys.clone()) {
            Option::<(Lexeme, List<Lexeme>)>::None => match read_lifetime(tab.clone(), y.clone()) {
                Option::<Lt>::None => map_option(
                    ((Rc::new(move |n: u64| -> Gparam {
                        Gparam::GPType (n.clone(), identity::<List<Bound>>(List::nil()))
                    })) as Rc<dyn Fn(u64) -> Gparam>),
                    whole((({
                        let tab_cap = tab.clone();
                        Rc::new(move |a: List<Lexeme>| -> Option<(u64, List<Lexeme>)> {
                            take_name(tab_cap.clone(), a.clone())
                        })
                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(u64, List<Lexeme>)>>), ts.clone())
                ),
                Option::Some (l) => Option::Some (Gparam::GPLifetime (l.clone())),
                _ => panic!("non-exhaustive match")
            },
            Option::Some ((_, _)) => bind(
                take_name(tab.clone(), ts.clone()),
                (({
                    let tab_cap = tab.clone();
                    let fuel_cap = fuel.clone();
                    Rc::new(move |a: (u64, List<Lexeme>)| -> Option<Gparam> {
                        match a.clone() {
                            (n, rest) => bind(
                                after_token(ty_sym(identity::<List<u8>>(List::literal(b":"))), rest.clone()),
                                (({
                                    let tab_capa = tab_cap.clone();
                                    let fuel_capa = fuel_cap.clone();
                                    let n_cap = n.clone();
                                    Rc::new(move |rhs: List<Lexeme>| -> Option<Gparam> {
                                        map_option((({
    let n_capa = n_cap.clone();
    Rc::new(move |aa: List<Bound>| -> Gparam {
        Gparam::GPType (n_capa.clone(), aa.clone())
    })
}) as Rc<dyn Fn(List<Bound>) -> Gparam>), read_bounds(fuel_capa.clone(), tab_capa.clone(), rhs.clone()))
                                    })
                                }) as Rc<dyn Fn(List<Lexeme>) -> Option<Gparam>>)
                            ),
                            _ => panic!("non-exhaustive match")
                        }
                    })
                }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<Gparam>>)
            ),
            _ => panic!("non-exhaustive match")
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn read_generics
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<(List<Gparam>, List<Lexeme>)> {
    if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"<"))), ts.clone()) {
        bind(
            ty_open_angles(ts.clone()),
            (({
                let tab_cap = tab.clone();
                let fuel_cap = fuel.clone();
                Rc::new(move |a: (List<Lexeme>, List<Lexeme>)| -> Option<(List<Gparam>, List<Lexeme>)> {
                    match a.clone() {
                        (args, rest) => bind(
                            ty_map_options((({
                                let tab_capa = tab_cap.clone();
                                let fuel_capa = fuel_cap.clone();
                                Rc::new(move |aa: List<Lexeme>| -> Option<Gparam> {
                                    read_gparam(fuel_capa.clone(), tab_capa.clone(), aa.clone())
                                })
                            }) as Rc<dyn Fn(List<Lexeme>) -> Option<Gparam>>), ty_csv(args.clone())),
                            (({
                                let rest_cap = rest.clone();
                                Rc::new(move |gs: List<Gparam>| -> Option<(List<Gparam>, List<Lexeme>)> {
                                    Option::Some ((gs.clone(), rest_cap.clone()))
                                })
                            }) as Rc<dyn Fn(List<Gparam>) -> Option<(List<Gparam>, List<Lexeme>)>>)
                        ),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((List<Lexeme>, List<Lexeme>)) -> Option<(List<Gparam>, List<Lexeme>)>>)
        )
    } else {
        Option::Some ((identity::<List<Gparam>>(List::nil()), ts.clone()))
    }
}

pub fn read_fn_sig
    (fuel: BigInt, tab: Symtab,
      ts: List<Lexeme>) -> Option<(FnSig, List<Lexeme>)> {
    bind(
        take_name(tab.clone(), ts.clone()),
        (({
            let tab_cap = tab.clone();
            let fuel_cap = fuel.clone();
            Rc::new(move |a: (u64, List<Lexeme>)| -> Option<(FnSig, List<Lexeme>)> {
                match a.clone() {
                    (n, rest) => bind(
                        read_generics(fuel_cap.clone(), tab_cap.clone(), rest.clone()),
                        (({
                            let n_cap = n.clone();
                            let tab_capa = tab_cap.clone();
                            let fuel_capa = fuel_cap.clone();
                            Rc::new(move |aa: (List<Gparam>, List<Lexeme>)| -> Option<(FnSig, List<Lexeme>)> {
                                match aa.clone() {
                                    (ps, xs) => match crate::Bytes::uncons(xs.clone()) {
                                        Option::<(Lexeme, List<Lexeme>)>::None => Option::<(FnSig, List<Lexeme>)>::None,
Option::Some ((Lexeme::Atom (_, _), _)) => Option::<(FnSig, List<Lexeme>)>::None,
Option::Some ((Lexeme::Group (Delim::Round, p0), ys)) => {
    let args = *p0;
    bind(
        ty_map_options((({
            let tab_capb = tab_capa.clone();
            let fuel_capb = fuel_capa.clone();
            Rc::new(move |ab: List<Lexeme>| -> Option<(Pat, Ty)> {
                read_param(fuel_capb.clone(), tab_capb.clone(), ab.clone())
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Pat, Ty)>>), ty_csv(args.clone())),
        (({
            let ps_cap = ps.clone();
            let n_capa = n_cap.clone();
            let tab_capb = tab_capa.clone();
            let fuel_capb = fuel_capa.clone();
            let ys_cap = ys.clone();
            Rc::new(move |params: List<(Pat, Ty)>| -> Option<(FnSig, List<Lexeme>)> {
                bind(
                    if ty_starts(ty_sym(identity::<List<u8>>(List::literal(b"->"))), ys_cap.clone()) {
                        map_option(((Rc::new(move |ab: (Ty, List<Lexeme>)| -> (Option<Ty>, List<Lexeme>) {
                            apfst(((Rc::new(move |ac: Ty| -> Option<Ty> {
                                Option::Some (ac.clone())
                            })) as Rc<dyn Fn(Ty) -> Option<Ty>>), ab.clone())
                        })) as Rc<dyn Fn((Ty, List<Lexeme>)) -> (Option<Ty>, List<Lexeme>)>), read_type(fuel_capb.clone(), tab_capb.clone(), tl(ys_cap.clone())))
                    } else {
                        Option::Some ((Option::<Ty>::None, ys_cap.clone()))
                    },
                    (({
                        let params_cap = params.clone();
                        let ps_capa = ps_cap.clone();
                        let n_capb = n_capa.clone();
                        let tab_capc = tab_capb.clone();
                        let fuel_capc = fuel_capb.clone();
                        Rc::new(move |ab: (Option<Ty>, List<Lexeme>)| -> Option<(FnSig, List<Lexeme>)> {
                            match ab.clone() {
                                (ret, suffix) => bind(
                                    read_where(fuel_capc.clone(), tab_capc.clone(), suffix.clone()),
                                    (({
                                        let ret_cap = ret.clone();
let params_capa = params_cap.clone();
let ps_capb = ps_capa.clone();
let n_capc = n_capb.clone();
Rc::new(move |ac: (List<Wpred>, List<Lexeme>)| -> Option<(FnSig, List<Lexeme>)> {
    match ac.clone() {
        (ws, enda) => Option::Some ((FnSig::FnSig (n_capc.clone(), ps_capb.clone(), params_capa.clone(), ret_cap.clone(), ws.clone()), enda.clone())),
        _ => panic!("non-exhaustive match")
    }
})
                                    }) as Rc<dyn Fn((List<Wpred>, List<Lexeme>)) -> Option<(FnSig, List<Lexeme>)>>)
                                ),
                                _ => panic!("non-exhaustive match")
                            }
                        })
                    }) as Rc<dyn Fn((Option<Ty>, List<Lexeme>)) -> Option<(FnSig, List<Lexeme>)>>)
                )
            })
        }) as Rc<dyn Fn(List<(Pat, Ty)>) -> Option<(FnSig, List<Lexeme>)>>)
    )
},
Option::Some ((Lexeme::Group (Delim::Square, _), _)) => Option::<(FnSig, List<Lexeme>)>::None,
Option::Some ((Lexeme::Group (Delim::Curly, _), _)) => Option::<(FnSig, List<Lexeme>)>::None,
_ => panic!("non-exhaustive match")
                                    },
                                    _ => panic!("non-exhaustive match")
                                }
                            })
                        }) as Rc<dyn Fn((List<Gparam>, List<Lexeme>)) -> Option<(FnSig, List<Lexeme>)>>)
                    ),
                    _ => panic!("non-exhaustive match")
                }
            })
        }) as Rc<dyn Fn((u64, List<Lexeme>)) -> Option<(FnSig, List<Lexeme>)>>)
    )
}

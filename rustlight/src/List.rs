use num_bigint::*;
use num_traits::sign::Signed as _;

use ::std::convert::identity;
use crate::Arith::One;
use crate::Arith::suc;
use crate::Bytes::List;
use crate::Fun::comp;
use crate::Fun::id;
use crate::HOL::Equal;
use crate::HOL::eq;
use crate::Product_Type::Unit;
use crate::RustLight::Option;

use std::rc::Rc;

impl <A : Clone + Equal + 'static> Equal for List<A> {
    fn equal (x1a: List<A>, x2a: List<A>) -> bool {
        match crate::Bytes::uncons(x1a.clone()) {
            Option::<(A, List<A>)>::None => match crate::Bytes::uncons(x2a.clone()) {
                Option::<(A, List<A>)>::None => true,
                Option::Some ((_, _)) => false,
                _ => panic!("non-exhaustive match")
            },
            Option::Some ((y, ys)) => match crate::Bytes::uncons(x2a.clone()) {
                Option::<(A, List<A>)>::None => false,
                Option::Some ((ya, ysa)) => eq(y.clone(), ya.clone()) &&
      <List<A> as Equal>::equal(ys.clone(), ysa.clone()),
                _ => panic!("non-exhaustive match")
            },
            _ => panic!("non-exhaustive match")
        }
    }
}

pub fn nth <A> (xaa: List<A>, x3a: BigInt) -> A
where
    A : Clone + 'static
{
    if x3a.clone() == BigInt::ZERO {
        match crate::Bytes::uncons(xaa.clone()) {
            Option::<(A, List<A>)>::None => panic!("{}", "Missing pattern in List.nth."),
            Option::Some ((y, _)) => y.clone(),
            _ => panic!("non-exhaustive match")
        }
    } else {
        match crate::Bytes::uncons(xaa.clone()) {
            Option::<(A, List<A>)>::None => panic!("{}", "Missing pattern in List.nth."),
            Option::Some ((_, ys)) => nth(ys.clone(), (match (x3a.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } })),
            _ => panic!("non-exhaustive match")
        }
    }
}

pub fn fold <B, A> (x1ca: Rc<dyn Fn(A, B) -> B>, xaa: List<A>, x2ca: B) -> B
where
    A : Clone + 'static,
    B : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => x2ca.clone(),
        Option::Some ((y, ys)) => fold(x1ca.clone(), ys.clone(), (*x1ca)(y.clone(), x2ca.clone())),
        _ => panic!("non-exhaustive match")
    }
}

pub fn rev <A> (xs: List<A>) -> List<A>
where
    A : Clone + 'static
{
    fold(((Rc::new(move |a: A, b: List<A>| -> List<A> {
        identity::<List<A>>(List::cons(a.clone(), b.clone()))
    })) as Rc<dyn Fn(A, List<A>) -> List<A>>), xs.clone(), identity::<List<A>>(List::nil()))
}

pub fn find <A> (x1ba: Rc<dyn Fn(A) -> bool>, xaa: List<A>) -> Option<A>
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => Option::<A>::None,
        Option::Some ((y, ys)) => if (*x1ba)(y.clone()) {
            Option::Some (y.clone())
        } else {
            find(x1ba.clone(), ys.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn null <A> (xaa: List<A>) -> bool
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => true,
        Option::Some ((_, _)) => false,
        _ => panic!("non-exhaustive match")
    }
}

pub fn last <A> (xaa: List<A>) -> A
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => panic!("{}", "Missing pattern in List.last."),
        Option::Some ((y, ys)) => if null(ys.clone()) {
            y.clone()
        } else {
            last(ys.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn append <A> (xaa: List<A>, x3a: List<A>) -> List<A>
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => x3a.clone(),
        Option::Some ((y, ys)) => identity::<List<A>>(List::cons(y.clone(),
                append(ys.clone(), x3a.clone()))),
        _ => panic!("non-exhaustive match")
    }
}

pub fn maps <B, A> (x1ba: Rc<dyn Fn(A) -> List<B>>, xaa: List<A>) -> List<B>
where
    A : Clone + 'static,
    B : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => identity::<List<B>>(List::nil()),
        Option::Some ((y, ys)) => append((*x1ba)(y.clone()), maps(x1ba.clone(), ys.clone())),
        _ => panic!("non-exhaustive match")
    }
}

pub fn take <A> (x1ba: BigInt, xaa: List<A>) -> List<A>
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => identity::<List<A>>(List::nil()),
        Option::Some ((y, ys)) => if x1ba.clone() == BigInt::ZERO {
            identity::<List<A>>(List::nil())
        } else {
            identity::<List<A>>(List::cons(y.clone(),
                                  take((match (x1ba.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), ys.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn foldl <A, B> (x1ca: Rc<dyn Fn(A, B) -> A>, x2ca: A, xaa: List<B>) -> A
where
    A : Clone + 'static,
    B : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(B, List<B>)>::None => x2ca.clone(),
        Option::Some ((y, a)) => foldl(x1ca.clone(), (*x1ca)(x2ca.clone(), y.clone()), a.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn foldr <B, A>
    (x1ba: Rc<dyn Fn(A, B) -> B>, xaa: List<A>) -> Rc<dyn Fn(B) -> B>
where
    A : Clone + 'static,
    B : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => ((Rc::new(move |a: B| -> B {
            id(a.clone())
        })) as Rc<dyn Fn(B) -> B>),
        Option::Some ((y, ys)) => (({
            let ys_cap = ys.clone();
            let y_cap = y.clone();
            let x1ba_cap = x1ba.clone();
            Rc::new(move |a: B| -> B {
                (*comp((({
                    let y_capa = y_cap.clone();
                    let x1ba_capa = x1ba_cap.clone();
                    Rc::new(move |b: B| -> B {
                        (*x1ba_capa)(y_capa.clone(), b.clone())
                    })
                }) as Rc<dyn Fn(B) -> B>), (({
                    let ys_capa = ys_cap.clone();
                    let x1ba_capa = x1ba_cap.clone();
                    Rc::new(move |aa: B| -> B {
                        (*foldr(x1ba_capa.clone(), ys_capa.clone()))(aa.clone())
                    })
                }) as Rc<dyn Fn(B) -> B>)))(a.clone())
            })
        }) as Rc<dyn Fn(B) -> B>),
        _ => panic!("non-exhaustive match")
    }
}

pub fn concat <A> (xss: List<List<A>>) -> List<A>
where
    A : Clone + 'static
{
    (*foldr(((Rc::new(move |a: List<A>, b: List<A>| -> List<A> {
        append(a.clone(), b.clone())
    })) as Rc<dyn Fn(List<A>,
                      List<A>) -> List<A>>), xss.clone()))(identity::<List<A>>(List::nil()))
}

pub fn filter <A> (x1ba: Rc<dyn Fn(A) -> bool>, xaa: List<A>) -> List<A>
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => identity::<List<A>>(List::nil()),
        Option::Some ((y, ys)) => if (*x1ba)(y.clone()) {
            identity::<List<A>>(List::cons(y.clone(),
                                  filter(x1ba.clone(), ys.clone())))
        } else {
            filter(x1ba.clone(), ys.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn member <A> (xaa: List<A>, x3a: A) -> bool
where
    A : Clone + Equal + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => false,
        Option::Some ((y, ys)) => eq(y.clone(), x3a.clone()) ||
                                    member(ys.clone(), x3a.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn insert <A> (x: A, xs: List<A>) -> List<A>
where
    A : Clone + Equal + 'static
{
    if member(xs.clone(), x.clone()) {
        xs.clone()
    } else {
        identity::<List<A>>(List::cons(x.clone(), xs.clone()))
    }
}

pub fn butlast <A> (xaa: List<A>) -> List<A>
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => identity::<List<A>>(List::nil()),
        Option::Some ((y, ys)) => if null(ys.clone()) {
            identity::<List<A>>(List::nil())
        } else {
            identity::<List<A>>(List::cons(y.clone(), butlast(ys.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn hd <A> (xa: List<A>) -> A
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(A, List<A>)>::None => panic!("{}", "Missing pattern in List.list.hd."),
        Option::Some ((y, _)) => y.clone(),
        _ => panic!("non-exhaustive match")
    }
}

pub fn tl <A> (xa: List<A>) -> List<A>
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(A, List<A>)>::None => identity::<List<A>>(List::nil()),
        Option::Some ((_, ys)) => ys.clone(),
        _ => panic!("non-exhaustive match")
    }
}

pub fn list_ex <A> (x1ba: Rc<dyn Fn(A) -> bool>, xaa: List<A>) -> bool
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => false,
        Option::Some ((y, ys)) => (*x1ba)(y.clone()) ||
                                    list_ex(x1ba.clone(), ys.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn remdups <A> (xaa: List<A>) -> List<A>
where
    A : Clone + Equal + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => identity::<List<A>>(List::nil()),
        Option::Some ((y, ys)) => if member(ys.clone(), y.clone()) {
            remdups(ys.clone())
        } else {
            identity::<List<A>>(List::cons(y.clone(), remdups(ys.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn mapa <B, A> (x1ba: Rc<dyn Fn(A) -> B>, xa: List<A>) -> List<B>
where
    A : Clone + 'static,
    B : Clone + 'static
{
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(A, List<A>)>::None => identity::<List<B>>(List::nil()),
        Option::Some ((y, ys)) => identity::<List<B>>(List::cons((*x1ba)(y.clone()),
                mapa(x1ba.clone(), ys.clone()))),
        _ => panic!("non-exhaustive match")
    }
}

pub fn drop_while <A> (x1ba: Rc<dyn Fn(A) -> bool>, xaa: List<A>) -> List<A>
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => identity::<List<A>>(List::nil()),
        Option::Some ((y, ys)) => if (*x1ba)(y.clone()) {
            drop_while(x1ba.clone(), ys.clone())
        } else {
            identity::<List<A>>(List::cons(y.clone(), ys.clone()))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn remove_all <A> (x1ba: A, xaa: List<A>) -> List<A>
where
    A : Clone + Equal + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => identity::<List<A>>(List::nil()),
        Option::Some ((y, ys)) => if eq(x1ba.clone(), y.clone()) {
            remove_all(x1ba.clone(), ys.clone())
        } else {
            identity::<List<A>>(List::cons(y.clone(),
                                  remove_all(x1ba.clone(), ys.clone())))
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn replicate <A> (n: BigInt, x: A) -> List<A>
where
    A : Clone + 'static
{
    if n.clone() == BigInt::ZERO {
        identity::<List<A>>(List::nil())
    } else {
        identity::<List<A>>(List::cons(x.clone(),
                              replicate((match (n.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } }), x.clone())))
    }
}

pub fn take_while <A> (x1ba: Rc<dyn Fn(A) -> bool>, xaa: List<A>) -> List<A>
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => identity::<List<A>>(List::nil()),
        Option::Some ((y, ys)) => if (*x1ba)(y.clone()) {
            identity::<List<A>>(List::cons(y.clone(),
                                  take_while(x1ba.clone(), ys.clone())))
        } else {
            identity::<List<A>>(List::nil())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn gen_length <A> (xca: BigInt, xaa: List<A>) -> BigInt
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => xca.clone(),
        Option::Some ((_, a)) => gen_length(suc(xca.clone()), a.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn list_all <A> (x1ba: Rc<dyn Fn(A) -> bool>, xaa: List<A>) -> bool
where
    A : Clone + 'static
{
    match crate::Bytes::uncons(xaa.clone()) {
        Option::<(A, List<A>)>::None => true,
        Option::Some ((y, ys)) => (*x1ba)(y.clone()) &&
                                    list_all(x1ba.clone(), ys.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn size_list <A> (x: List<A>) -> BigInt
where
    A : Clone + 'static
{
    gen_length(BigInt::ZERO, x.clone())
}

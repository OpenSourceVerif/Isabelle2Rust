use num_bigint::*;
use num_traits::sign::Signed as _;

use ::std::convert::identity;
use crate::Fun::comp;
use crate::Orderings::Ord;
use crate::Orderings::max;
use crate::Product_Type::apsnd;
use crate::Product_Type::fst;
use crate::Product_Type::snd;

use std::rc::Rc;

#[derive(Clone)]
pub enum Num {
    One,
    Bit0 (Box<Num>),
    Bit1 (Box<Num>)
}

impl One for BigInt {
    fn one () -> BigInt {
        num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[1])
    }
}

pub trait One {
    fn one () -> Self where Self: Sized;
}

pub trait Times {
    fn times (x0: Self, x1: Self) -> Self where Self: Sized;
}

pub trait Power : One + Times {
    
}

impl<T : One + Times> Power for T {}

impl Times for BigInt {
    fn times (native_arg: BigInt, native_arh: BigInt) -> BigInt {
        native_arg.clone() * native_arh.clone()
    }
}

impl Ord for BigInt {
    fn less_eq (native_arg: BigInt, native_arh: BigInt) -> bool {
        native_arg.clone() <= native_arh.clone()
    }
    fn less (native_arg: BigInt, native_arh: BigInt) -> bool {
        native_arg.clone() < native_arh.clone()
    }
}

pub fn nat (k: BigInt) -> BigInt {
    max(BigInt::ZERO, k.clone())
}

pub fn suc (n: BigInt) -> BigInt {
    n.clone() + <BigInt as One>::one()
}

pub fn power <A> (a: A, n: BigInt) -> A
where
    A : Clone + Power + 'static
{
    if n.clone() == BigInt::ZERO {
        <A as One>::one()
    } else {
        <A as Times>::times(a.clone(), power(a.clone(), (match (n.clone().clone(), <BigInt as One>::one().clone()) { (m, n) => if m <= n { BigInt::ZERO } else { m - n } })))
    }
}

pub fn uminus_int (k: BigInt) -> BigInt {
    (- k.clone())
}

pub fn zero_int () -> BigInt {
    BigInt::ZERO
}

pub fn abs_int (i: BigInt) -> BigInt {
    if i.clone() < zero_int() {
        uminus_int(i.clone())
    } else {
        i.clone()
    }
}

pub fn int_of_nat (n: BigInt) -> BigInt {
    n.clone()
}

pub fn divmod_integer (k: BigInt, l: BigInt) -> (BigInt, BigInt) {
    if k.clone() == BigInt::ZERO {
        (BigInt::ZERO, BigInt::ZERO)
    } else {
        if BigInt::ZERO < l.clone() {
            if BigInt::ZERO < k.clone() {
                identity::<(BigInt, BigInt)>((match (k.clone().clone(), l.clone().clone()) { (k, l) => { let k = k.abs(); let l = l.abs(); if l == BigInt::ZERO { (BigInt::ZERO, k) } else { let q = k.clone() / l.clone(); let r = k % l; (q, r) } } }))
            } else {
                match identity::<(BigInt, BigInt)>((match (k.clone().clone(), l.clone().clone()) { (k, l) => { let k = k.abs(); let l = l.abs(); if l == BigInt::ZERO { (BigInt::ZERO, k) } else { let q = k.clone() / l.clone(); let r = k % l; (q, r) } } })) {
                    (r, s) => if s.clone() == BigInt::ZERO {
                        ((- r.clone()), BigInt::ZERO)
                    } else {
                        ((- r.clone()) -
                           num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[1]), l.clone() -
              s.clone())
                    },
                    _ => panic!("non-exhaustive match")
                }
            }
        } else {
            if l.clone() == BigInt::ZERO {
                (BigInt::ZERO, k.clone())
            } else {
                apsnd(
                    ((Rc::new(move |a: BigInt| -> BigInt {
                        (- a.clone())
                    })) as Rc<dyn Fn(BigInt) -> BigInt>),
                    if k.clone() < BigInt::ZERO {
                        identity::<(BigInt, BigInt)>((match (k.clone().clone(), l.clone().clone()) { (k, l) => { let k = k.abs(); let l = l.abs(); if l == BigInt::ZERO { (BigInt::ZERO, k) } else { let q = k.clone() / l.clone(); let r = k % l; (q, r) } } }))
                    } else {
                        match identity::<(BigInt, BigInt)>((match (k.clone().clone(), l.clone().clone()) { (k, l) => { let k = k.abs(); let l = l.abs(); if l == BigInt::ZERO { (BigInt::ZERO, k) } else { let q = k.clone() / l.clone(); let r = k % l; (q, r) } } })) {
                            (r, s) => if s.clone() == BigInt::ZERO {
                                ((- r.clone()), BigInt::ZERO)
                            } else {
                                ((- r.clone()) -
                                   num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[1]), (- l.clone()) -
                      s.clone())
                            },
                            _ => panic!("non-exhaustive match")
                        }
                    }
                )
            }
        }
    }
}

pub fn char_of_nat (x: BigInt) -> u8 {
    (*comp(((Rc::new(move |a: BigInt| -> u8 {
        crate::Rust_Char::low_byte(a.clone())
    })) as Rc<dyn Fn(BigInt) -> u8>), ((Rc::new(move |a: BigInt| -> BigInt {
        a.clone()
    })) as Rc<dyn Fn(BigInt) -> BigInt>)))(x.clone())
}

pub fn nat_of_char (c: u8) -> BigInt {
    BigInt::from(c.clone())
}

pub fn divide_integer (k: BigInt, l: BigInt) -> BigInt {
    fst(divmod_integer(k.clone(), l.clone()))
}

pub fn modulo_integer (k: BigInt, l: BigInt) -> BigInt {
    snd(divmod_integer(k.clone(), l.clone()))
}

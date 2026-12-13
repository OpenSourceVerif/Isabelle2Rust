use crate::RustLight::Option;

use std::rc::Rc;

pub fn bind <B, A> (x0: Option<A>, f: Rc<dyn Fn(A) -> Option<B>>) -> Option<B>
where
    A : Clone + 'static,
    B : Clone + 'static
{
    match (x0, f) {
        (Option::<A>::None, _) => Option::<B>::None,
        (Option::Some (x), f) => (*f)(x.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn is_none <A> (x0: Option<A>) -> bool
where
    A : Clone + 'static
{
    match x0 {
        Option::Some (_) => false,
        Option::<A>::None => true,
        _ => panic!("non-exhaustive match")
    }
}

pub fn map_option <B, A> (f: Rc<dyn Fn(A) -> B>, x1: Option<A>) -> Option<B>
where
    A : Clone + 'static,
    B : Clone + 'static
{
    match (f, x1) {
        (_, Option::<A>::None) => Option::<B>::None,
        (f, Option::Some (x2)) => Option::Some ((*f)(x2.clone())),
        _ => panic!("non-exhaustive match")
    }
}

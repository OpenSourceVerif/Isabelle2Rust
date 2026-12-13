use crate::Bytes::List;
use crate::HOL::Equal;
use crate::HOL::eq;
use crate::RustLight::Option;

pub fn map_of <B, A> (xa: List<(A, B)>, xca: A) -> Option<B>
where
    A : Clone + Equal + 'static,
    B : Clone + 'static
{
    match crate::Bytes::uncons(xa.clone()) {
        Option::<((A, B), List<(A, B)>)>::None => Option::<B>::None,
        Option::Some (((x3a, x2ba), ys)) => if eq(x3a.clone(), xca.clone()) {
            Option::Some (x2ba.clone())
        } else {
            map_of(ys.clone(), xca.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

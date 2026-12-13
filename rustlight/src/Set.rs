use ::std::convert::identity;
use crate::Bytes::List;
use crate::HOL::Equal;
use crate::List::remove_all;

#[derive(Clone)]
pub enum Set<A> {
    Set (List<A>),
    Coset (List<A>)
}

pub fn insert <A> (x: A, xa1: Set<A>) -> Set<A>
where
    A : Clone + Equal + 'static
{
    match (x, xa1) {
        (x, Set::Coset (xs)) => Set::Coset (remove_all(x.clone(), xs.clone())),
        (x, Set::Set (xs)) => Set::Set (crate::List::insert(x.clone(), xs.clone())),
        _ => panic!("non-exhaustive match")
    }
}

pub fn member <A> (x: A, xa1: Set<A>) -> bool
where
    A : Clone + Equal + 'static
{
    match (x, xa1) {
        (x, Set::Coset (xs)) => ! crate::List::member(xs.clone(), x.clone()),
        (x, Set::Set (xs)) => crate::List::member(xs.clone(), x.clone()),
        _ => panic!("non-exhaustive match")
    }
}

pub fn bot_set <A> () -> Set<A>
where
    A : Clone + 'static
{
    Set::Set (identity::<List<A>>(List::nil()))
}

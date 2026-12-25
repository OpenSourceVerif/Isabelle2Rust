pub trait Copy {
    fn copy_element (x0: Self) -> Self where Self: Sized;
}

pub fn twice_copy <A> (a: A) -> (A, A)
where
    A : Clone + Copy + 'static
{
    (<A as Copy>::copy_element(a.clone()), a.clone())
}

pub trait Copy {
    fn copy_element (x0: Self) -> Self where Self: Sized;
}

pub fn dup <A> (a: A) -> (A, A)
where
    A : Clone + 'static
{
    (a.clone(), a.clone())
}

pub fn touch <A> (a: A) -> A
where
    A : Clone + Copy + 'static
{
    <A as Copy>::copy_element(a.clone())
}

pub fn call_dup (x: bool) -> (bool, bool) {
    dup(x.clone())
}

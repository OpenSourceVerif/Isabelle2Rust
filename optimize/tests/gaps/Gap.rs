use std::rc::Rc;

#[derive(Clone)]
pub enum Tree {
    Leaf (bool),
    Branch (Box<Tree>)
}

#[derive(Clone)]
pub enum Tray {
    Tray (bool, bool, Tree)
}

pub fn one (p: Tray) -> (bool, Tray) {
    let Tray::Tray (a, _, _) = p.clone();
    (a.clone(), p.clone())
}

pub fn two (p: Tray) -> (bool, (bool, Tray)) {
    let Tray::Tray (a, b, _) = p.clone();
    (a.clone(), (b.clone(), p.clone()))
}

pub fn twop (p: (bool, (bool, Tree))) -> (bool, (bool, (bool, (bool, Tree)))) {
    match p.clone() {
        (a, (b, _)) => (a.clone(), (b.clone(), p.clone())),
        _ => panic!("non-exhaustive match")
    }
}

pub fn readv (x0: Tree) -> bool {
    match x0 {
        Tree::Leaf (b) => b.clone(),
        Tree::Branch (p0) => {
            let t = *p0;
            readv(t.clone())
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn twice (t: Tree) -> (bool, (bool, Tree)) {
    let f = (({
        let t_cap = t.clone();
        Rc::new(move |b: bool| -> bool {
            if b.clone() {
                readv(t_cap.clone())
            } else {
                false
            }
        })
    }) as Rc<dyn Fn(bool) -> bool>);
    ((*f)(true), ((*f)(false), t.clone()))
}

pub fn twice2 (t: Tree, u: Tree) -> (bool, (bool, (Tree, Tree))) {
    let f = (({
        let u_cap = u.clone();
        let t_cap = t.clone();
        Rc::new(move |b: bool| -> bool {
            if b.clone() {
                readv(t_cap.clone())
            } else {
                readv(u_cap.clone())
            }
        })
    }) as Rc<dyn Fn(bool) -> bool>);
    ((*f)(true), ((*f)(false), (t.clone(), u.clone())))
}

pub fn gap_chain <A> (t: A) -> A
where
    A : Clone + 'static
{
    let x = t.clone();
    x.clone()
}

pub fn gap_escape (t: Tree) -> (Rc<dyn Fn(bool) -> bool>, Tree) {
    (
        (({
            let t_cap = t.clone();
            Rc::new(move |b: bool| -> bool {
                if b.clone() {
                    readv(t_cap.clone())
                } else {
                    false
                }
            })
        }) as Rc<dyn Fn(bool) -> bool>),
        t.clone()
    )
}

pub fn gap_ignore <A, B> (a: A, x1: B) -> A
where
    A : Clone + 'static,
    B : Clone + 'static
{
    a.clone()
}

pub fn gap_forward <A, B> (a: A, b: B) -> A
where
    A : Clone + 'static,
    B : Clone + 'static
{
    gap_ignore(a.clone(), b.clone())
}

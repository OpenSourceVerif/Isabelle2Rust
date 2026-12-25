#[derive(Clone)]
pub enum T {
    Yes(String, String),
    No,
}
pub fn pick(x: T) -> (String, T) {
    let y = match x.clone() {
        T::Yes(s, _) => s.clone(),
        T::No => String::new(),
    };
    (y, x.clone())
}

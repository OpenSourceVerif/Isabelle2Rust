use super::*;
pub(crate) struct Rename<'a>(pub(crate) &'a BTreeMap<u64, (u64, u64)>);
impl Visit for Rename<'_> {
    fn expr(&mut self, e: &mut Expr) {
        if let Some((s, id)) = local(e).and_then(|i| self.0.get(&i)) {
            *node(e) = Ekind::EVar(Ident::Local(*s, *id));
        }
        expressions(self, e);
    }
    fn function(&mut self, _: &mut FnDecl) {}
}

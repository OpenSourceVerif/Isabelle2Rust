use super::*;
use crate::transform::*;
pub(crate) type Live = BTreeSet<u64>;
pub(crate) struct Ownership<'a, 'b> {
    pub(crate) facts: &'a BodyFacts,
    pub(crate) c: &'a Context<'b>,
    pub(crate) copy_params: Live,
    pub(crate) clone_params: Live,
    pub(crate) copy: bool,
    pub(crate) move_last: bool,
}
pub(crate) enum Decision {
    Move,
    Copy,
    Keep(&'static str),
}
impl Decision {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::Copy => "copy",
            Self::Keep(reason) => reason,
        }
    }
}
impl Ownership<'_, '_> {
    pub(crate) fn decide(&self, id: u64, allow: bool, later: bool, protected: bool) -> Decision {
        use Decision::*;
        match self.facts.types.get(&id) {
            None => Keep("unknown type"),
            Some(Ty::TyRef(..)) => Keep("borrowed binding"),
            Some(t) if !self.c.transparent_clone(t, &self.clone_params) => {
                Keep("observable or unknown Clone implementation")
            }
            Some(t) if self.copy && self.c.is_copy(t, &self.copy_params) => Copy,
            Some(_) if !self.move_last => Keep("last-use disabled"),
            Some(_) if !allow => Keep("control-flow boundary"),
            Some(_) if later => Keep("read on a continuation"),
            Some(_) if protected => Keep("possible live borrow or reusable capture"),
            Some(_) => Move,
        }
    }

}

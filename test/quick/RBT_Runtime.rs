use isabelle_exported::Orderings::Ord;
use isabelle_exported::RBT_Impl::{Color, Rbt, inv1, is_rbt};

#[derive(Clone)]
struct Key(u8);

impl Ord for Key {
    fn less_eq(x: Self, y: Self) -> bool {
        x.0 <= y.0
    }

    fn less(x: Self, y: Self) -> bool {
        x.0 < y.0
    }
}

type Tree = Rbt<Key, ()>;

fn branch(color: Color, left: Tree, key: u8, right: Tree) -> Tree {
    Rbt::Branch(color, Box::new(left), Key(key), (), Box::new(right))
}

#[test]
fn red_black_invariants() {
    use Color::{B, R};
    use Rbt::Empty;

    assert!(is_rbt(Tree::Empty));
    let red = branch(R, Empty, 1, Empty);
    assert!(inv1(red.clone()));
    assert!(!is_rbt(red.clone()));
    assert!(!inv1(branch(R, red.clone(), 2, Empty)));
    assert!(is_rbt(branch(B, red.clone(), 2, Empty)));
    assert!(!is_rbt(branch(B, Empty, 2, red)));
    assert!(!is_rbt(branch(B, branch(B, Empty, 1, Empty), 2, Empty)));
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Skip optional diagnostic snapshots when only the printed files are used.
    pub omit_diagnostics: bool,
    pub preserve_api: bool,
    /// Closed Isabelle/HOL values: generic Clone preserves values and there
    /// are no untracked Rust callers of exported functions.
    pub hol_values: bool,
    pub analysis_only: bool,
    pub disable_copy: bool,
    pub keep_unused_copy: bool,
    pub disable_mut: bool,
    pub disable_borrow: bool,
    pub disable_prefer_owned: bool,
    pub disable_last_use: bool,
    pub disable_binding_cleanup: bool,
    pub disable_closure: bool,
    pub disable_match_cleanup: bool,
    pub disable_literal_packing: bool,
}

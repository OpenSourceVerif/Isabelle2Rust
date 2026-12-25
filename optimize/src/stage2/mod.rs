//! Public API for the pinned RustLight frontend and Stage 2.
pub use crate::frontend::{Output, ResultPackage, Source};
pub use crate::pipeline::{emit, optimize, optimize_crate, roundtrip, Options};

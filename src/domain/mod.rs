//! The domain layer: issues and the rules about them, with no side effects.
//!
//! Nothing here touches files, the clock, the environment, or the terminal
//! (see the Layers section of ARCHITECTURE.md).

pub(crate) mod document;
pub(crate) mod frontmatter;
pub(crate) mod issue;
pub(crate) mod label;
pub(crate) mod markdown;
#[cfg(test)]
mod proptests;
pub(crate) mod yaml;

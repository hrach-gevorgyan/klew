//! Logic for the `klew` binary. The binary itself is a thin wrapper so that
//! everything here is testable without running it.

pub mod artifacts;
pub mod audit;
pub mod config;
pub mod discover;
pub mod identity;
pub mod layout;
pub mod logs;
pub mod mermaid;
pub mod pipeline;
pub mod review;

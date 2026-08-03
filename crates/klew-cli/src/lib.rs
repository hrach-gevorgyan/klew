//! Logic for the `klew` binary. The binary itself is a thin wrapper so that
//! everything here is testable without running it.

pub mod audit;
pub mod baseline;
pub mod compare;
pub mod config;
pub mod discover;
pub mod identity;
pub mod mermaid;

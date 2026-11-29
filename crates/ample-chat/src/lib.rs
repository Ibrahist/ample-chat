#![forbid(unsafe_code)]

//! Main crate for `ample-chat`: encrypted, RAM-only chat with zero-knowledge SRP-6a authentication.

pub mod cli;
pub mod client;

#[cfg(feature = "gui")]
pub mod gui;

#[cfg(feature = "tui")]
pub mod tui;

//! One question in, one answer out: `Core::ask(op, json) -> json`. Nothing here touches the network, the microphone or the screen; the app
//! around it does that and reports back. Each piece works on plain data:
//! `sentence` (does this match?), `number` (spoken numbers), `pack` (a language), `suite` (the apps), `gemini` (requests and answers),
//! `screens` (what is on each page), and `core`, which puts them together.
pub mod core;
pub mod fixes;
pub mod gemini;
pub mod number;
pub mod pack;
pub mod screens;
pub mod sentence;
pub mod suite;
mod tryout;
pub use crate::core::Core;

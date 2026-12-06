//! Where `http_get` may connect.
//!
//! The rules live in `midad-net`, which the runtime inside a compiled binary
//! reads too, so the interpreter and a native build cannot drift apart the way
//! they did when each carried its own copy. This module keeps the name the rest
//! of this crate calls, and `tests/netguard.rs` holds the rules to their
//! behaviour.
pub use midad_net::{is_private, plan, plan_with, Policy, Refusal};

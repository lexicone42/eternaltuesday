//! The rules now live in `darkness-model`, shared with the API so the clock
//! the players see and the clock the server enforces are the same function.
pub use darkness_model::{Action, LightState, SourceKind, apply};

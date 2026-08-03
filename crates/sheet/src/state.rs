//! Re-export the shared state machine so the WASM sheet and the server run
//! the identical rules (crates/sheet-model). This file used to own them;
//! it now just re-exports to keep main.rs imports stable.
pub use sheet_model::{Action, Recharge, SheetState, apply};

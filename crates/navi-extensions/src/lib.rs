//! NaviWealth app extensions.
//!
//! An extension is a pure function over a snapshot: the app builds [`Inputs`] containing only
//! what the extension's grants allow, the [`Host`] runs the extension's script on its own thread
//! in a sandbox with time, memory and stack limits, and the result comes back as typed
//! [`Outputs`] (views for declared slots, facts, storage) that the app applies. Extensions never
//! receive a handle to app data and never write business data.

mod engine;
mod error;
pub mod examples;
mod host;
mod io;
mod manifest;
mod reply;
mod view;

pub use engine::Limits;
pub use error::ExtError;
pub use host::Host;
pub use io::{Fact, FactUnit, Inputs, Outputs, SlotView, Txn};
pub use manifest::{API_VERSION, InputSpec, Manifest, ManifestError, Permission};
pub use reply::Reply;
pub use view::{Item, Slot, View};

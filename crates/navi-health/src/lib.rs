//! Health models, deterministic calculations and validated SQLite repositories.
//! Hosts own device transports, UI consent, migration ordering and cross-domain
//! transactions. This crate parses estimates but never sends a request.

pub mod bodycomp;
pub mod catalog;
pub mod favorite;
pub mod meal;
pub mod measurement;
pub mod nutrition;
pub mod profile;
pub mod recognition;
pub mod review;
pub mod store;
pub mod wearable;
pub mod weight;

pub use recognition::MealEstimate;

/// Complete health storage contract for tools and domain fixtures.
pub const SCHEMA: &str = concat!(include_str!("schema.sql"), include_str!("occurrence.sql"));

//! The engine: a pure, seeded simulation of a language family.
//!
//! Given a seed, it generates a world, a proto-language and its descendants,
//! and writes everything it decides into one JSON family record.
//! See `docs/ARCHITECTURE.md`.

/// Generating a family makes and drops a great many short lists, which the
/// allocator of Windows is slow at. Every program and test that uses the
/// engine gets this one.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[macro_use]
mod text;
#[cfg(test)]
#[path = "../tests/support/threads.rs"]
mod threads;

pub mod alternation;
pub mod analysis;
pub mod data;
mod edit;
pub mod error;
pub mod family;
pub mod generate;
pub mod grammar;
mod grow;
pub mod history;
pub mod language;
pub mod lexicon;
pub mod names;
pub mod phonology;
mod proto;
pub mod reconstruction;
pub mod record;
pub mod rng;
pub mod scholarship;
pub mod sentence;
pub mod statistics;
pub mod tree;
pub mod world;
pub mod writing;

pub use data::Catalogue;
pub use edit::edit_distance;
pub use error::EngineError;
pub use generate::generate;
pub use grow::proto_language;
pub use record::FamilyRecord;
pub use rng::Seed;

/// Version of the family-record schema this engine writes.
pub const RECORD_SCHEMA_VERSION: u32 = 31;

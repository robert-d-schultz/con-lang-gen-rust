//! The engine: a pure, seeded simulation of a language family.
//!
//! Given a seed, it generates a world, a proto-language and its descendants,
//! and writes everything it decides into one JSON family record.
//! See `docs/DESIGN.md`.

/// Version of the family-record schema this engine writes.
pub const RECORD_SCHEMA_VERSION: u32 = 0;

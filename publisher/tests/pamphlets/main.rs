//! The tests over whole pamphlets: their source, their fonts and the polish
//! pass. They are one program, which links once.

mod fonts;
mod golden;
mod polish;
#[path = "../../../engine/tests/support/seeds.rs"]
mod seeds;
#[path = "../../../engine/tests/support/threads.rs"]
mod threads;

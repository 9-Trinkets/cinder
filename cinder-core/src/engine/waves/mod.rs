//! Unified dynamic wave and siege execution engine.
//!
//! Drives clock-driven waves, periodic squad dispatches, lane progression,
//! repeatable survival scaling, and objective-based rout conditions.

pub(crate) mod activation;
mod controller;
mod schedule;

pub use controller::step_wave_controllers;

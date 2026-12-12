//! Agent Control Centre core: everything except the window. No GUI dependencies, so the
//! `acc` CLI, the SDK client and the tests build without a display.
pub mod api;
pub mod audit;
pub mod auth;
pub mod cli;
pub mod config;
pub mod diff;
pub mod digest;
pub mod license;
pub mod log;
pub mod phone;
pub mod procs;
pub mod protect;
pub mod remote;
pub mod replay;
pub mod report;
pub mod rules;
pub mod schedule;
pub mod sdk;
pub mod store;
pub mod undo;
pub mod usage;
pub mod webhook;

#![forbid(unsafe_code)]

//! LunaCare Rust HTTP API and PostgreSQL storage backend.
//!
//! Shares deterministic calendar/date validation with `lunacare-core`, persists
//! accounts and sensitive wellness records in PostgreSQL with strict per-user
//! ownership checks, and invokes the separate `backend-rust` `file-inspector`
//! worker for authenticated upload byte inspection.

pub mod auth;
pub mod config;
pub mod db;
pub mod health_crypto;
pub mod inspector_client;
pub mod rate_limit;
pub mod routes;
pub mod security;

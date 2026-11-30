//! # `WolfTeam` Nexus
//!
//! A fast, lightweight, native desktop companion for `WolfTeam` players.
//!
//! The crate is organised by feature (see `docs/ARCHITECTURE.md`):
//!
//! * [`app`] — composition root, routing, async task bridge.
//! * [`modules`] — one sub-module per feature (dashboard, companion, ...).
//! * [`database`], [`network`], [`config`] — infrastructure.
//! * [`models`] — plain domain types shared by everything.
//! * [`ui`], [`theme`], [`i18n`] — presentation helpers.

pub mod app;
pub mod config;
pub mod database;
pub mod i18n;
pub mod models;
pub mod modules;
pub mod network;
pub mod theme;
pub mod ui;
pub mod utils;

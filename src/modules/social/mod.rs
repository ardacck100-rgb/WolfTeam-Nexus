//! `WolfTeam` Social.
//!
//! Real-time features (friends, DMs, group chat, clans, tournaments) need the
//! Nexus server, which does not exist yet; see `docs/ARCHITECTURE.md` for the
//! planned protocol. Until then the module offers what works offline today:
//! a personal library of guides, builds, notes and video links that can be
//! published once the server is available.

pub mod view;

pub use view::SocialPage;

//! Core logic for Home Assistant Desktop.
//!
//! This crate holds everything that is not UI: settings persistence, legacy
//! migration, Smart Connect, Home Assistant REST / WebSocket clients, desktop
//! sensor collection and the delivery queue. It has no GUI dependencies, so it
//! can be tested on any platform.

pub mod config;
pub mod ha;
pub mod logs;
pub mod notify;
pub mod paths;
pub mod platform;
pub mod queue;
pub mod scripts;
pub mod secrets;
pub mod sensors;
pub mod smart_connect;
pub mod urls;
pub mod ws;

pub use config::{ServerProfile, Settings, WindowState};
pub use smart_connect::Target;

/// User agent sent to Home Assistant.
pub fn user_agent() -> String {
    format!("HomeAssistantDesktop/{}", env!("CARGO_PKG_VERSION"))
}

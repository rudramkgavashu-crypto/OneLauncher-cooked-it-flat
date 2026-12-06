//! Portable mode state, resolved once at startup and reported by diagnostics.
//!
//! The root has to be chosen before anything else touches the filesystem, but
//! the debug page needs to say what was chosen, so the outcome is kept here
//! rather than threaded through the app state.

use std::path::PathBuf;
use std::sync::OnceLock;

use oneclient_core::portable::{PortableRoot, Source};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Ordinary install, files live in the user's data directory
    Installed,
    /// Portable and writable
    Portable(PortableRoot),
    /// Asked to run portable but the folder could not be written to, so the
    /// standard directory is used instead of failing later on a write
    Fallback { wanted: PathBuf, source: Source },
}

static MODE: OnceLock<Mode> = const { OnceLock::new() };

pub fn set(mode: Mode) {
    let _ = MODE.set(mode);
}

#[must_use]
pub fn mode() -> Mode {
    MODE.get().cloned().unwrap_or(Mode::Installed)
}

//! Portable mode: everything the launcher writes stays next to the executable.
//!
//! A normal install keeps settings, logs and instances under the user's data
//! directory, which is the right default for a copied-in program but makes a
//! build on a USB stick or a temp folder leave things behind. With
//! `--portable`, or a `portable.txt` marker beside the executable, the launcher
//! roots every path at `./OneClient-data` instead.
//!
//! The choice is made before the settings are read, so a portable copy can
//! never pick up the paths of an installed launcher on the same machine.

use std::path::{Path, PathBuf};

/// Folder created next to the executable when portable mode is on.
pub const DATA_FOLDER: &str = "OneClient-data";
/// Marker file that turns portable mode on without any arguments.
pub const MARKER: &str = "portable.txt";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortableRoot {
    pub root: PathBuf,
    /// Where the setting came from, so the UI can explain itself
    pub source: Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Passed on the command line
    Flag,
    /// Found `portable.txt` beside the executable
    Marker,
}

/// Resolves the portable root for `exe`, if portable mode is on.
///
/// `flag` comes from the command line. A relative directory is used as-is
/// (so running from a terminal keeps the data under the working directory),
/// while the expected case - a double-clicked executable - lands next to the
/// binary itself.
#[must_use]
pub fn resolve(exe: &Path, flag: Option<&Path>) -> Option<PortableRoot> {
    if let Some(dir) = flag {
        return Some(PortableRoot {
            root: dir.to_path_buf(),
            source: Source::Flag,
        });
    }

    let exe_dir = exe.parent()?;
    exe_dir.join(MARKER).is_file().then(|| PortableRoot {
        root: exe_dir.join(DATA_FOLDER),
        source: Source::Marker,
    })
}

/// Whether the folder next to the executable can be written to.
///
/// A portable copy on read-only media (a mounted ISO, a locked USB stick, a
/// `Program Files` install) would otherwise fail on its first write with a
/// confusing error much later, so this is checked once at startup.
#[must_use]
pub fn is_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".write-probe");
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oneclient-portable-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn nothing_happens_without_the_flag_or_the_marker() {
        let dir = temp("off");
        assert_eq!(resolve(&dir.join("oneclient_app.exe"), None), None);
    }

    #[test]
    fn the_marker_beside_the_executable_turns_it_on() {
        let dir = temp("marker");
        std::fs::write(dir.join(MARKER), b"").unwrap();
        let root = resolve(&dir.join("oneclient_app.exe"), None).unwrap();
        assert_eq!(root.source, Source::Marker);
        assert_eq!(root.root, dir.join(DATA_FOLDER));
    }

    #[test]
    fn a_flag_wins_over_the_marker() {
        let dir = temp("flag");
        std::fs::write(dir.join(MARKER), b"").unwrap();
        let chosen = dir.join("elsewhere");
        let root = resolve(&dir.join("oneclient_app.exe"), Some(&chosen)).unwrap();
        assert_eq!(root.source, Source::Flag);
        assert_eq!(root.root, chosen);
    }

    #[test]
    fn a_writable_folder_is_detected_and_reported() {
        let dir = temp("writable");
        assert!(is_writable(&dir.join("data")));
        assert!(dir.join("data").is_dir());
    }
}

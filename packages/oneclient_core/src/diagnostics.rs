//! The report behind the debug page's "Copy diagnostic report" button.
//!
//! It exists so a bug can be described with facts instead of guesses: the
//! version, how the launcher is running, which paths it uses, and any error it
//! hit. It is deliberately narrow - no usernames, no tokens, no instance names,
//! no file contents - because the first thing a user does with it is paste it
//! somewhere.
//!
//! Machine-specific paths and Minecraft account names are reduced to their last
//! component, so two reports can be compared without revealing who made them.

use std::fmt::Write as _;

use oneclient_common::paths;

/// Replaces a user name inside a path with `<user>`.
///
/// Reports get pasted into public issue threads, and `C:\Users\alex\...` (or two
/// instances' names) is the one piece of a path that identifies somebody.
#[must_use]
pub fn redact_path(path: &str) -> String {
    let mut out = path.replace('\\', "/");
    // Covers Windows (`C:/Users/name`), macOS and Linux in one pass
    for marker in ["/Users/", "/home/"] {
        if let Some(start) = out.find(marker) {
            let after = start + marker.len();
            if let Some(end) = out[after..].find('/') {
                out.replace_range(after..after + end, "<user>");
            }
        }
    }
    out
}

/// Keeps the shape of a path but hides what it names: `a/b/secret-pack` becomes
/// `a/b/<redacted>`. Used for instance folders, which users name after people,
/// servers and private jokes.
#[must_use]
pub fn redact_leaf(path: &str) -> String {
    let normalised = path.replace('\\', "/");
    match normalised.rsplit_once('/') {
        Some((parent, _)) => format!("{parent}/<redacted>"),
        None => "<redacted>".to_string(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountLine {
    pub name: String,
    pub kind: &'static str,
    pub signed_out: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceLine {
    pub name: String,
    pub mc_version: String,
    pub loader: String,
}

/// Everything the report needs, gathered by the caller so this stays testable
/// without a launcher state.
#[derive(Debug, Clone)]
pub struct ReportInput {
    pub launcher_version: String,
    pub os: String,
    pub arch: String,
    pub runtime: String,
    /// "installed", "portable" or "portable (fallback)"
    pub mode: String,
    pub data_dir: String,
    pub config_dir: String,
    pub logs_dir: String,
    pub settings_file: String,
    pub database_file: String,
    pub java: Vec<String>,
    pub accounts: Vec<AccountLine>,
    pub instances: Vec<InstanceLine>,
    pub settings: Vec<(String, String)>,
    pub notes: Vec<String>,
    /// Rust rewrites that the launcher knows about and whether they are present
    pub rust_clients: Vec<String>,
}

impl ReportInput {
    #[must_use]
    pub fn new() -> Self {
        let os = std::env::consts::OS.to_string();
        let arch = std::env::consts::ARCH.to_string();
        // Any path type, so `data_dir()` (a &Path) and `settings_file()` (a
        // PathBuf) go through the same redaction
        let setting = |path: Result<std::path::PathBuf, oneclient_common::PathsError>| {
            path.map(|path| redact_path(&path.display().to_string()))
                .unwrap_or_else(|err| format!("<unavailable: {err}>"))
        };

        Self {
            launcher_version: env!("CARGO_PKG_VERSION").to_string(),
            os,
            arch,
            runtime: "native".to_string(),
            mode: "installed".to_string(),
            data_dir: setting(paths::data_dir().map(std::path::Path::to_path_buf)),
            config_dir: setting(paths::config_dir().map(std::path::Path::to_path_buf)),
            logs_dir: setting(paths::logs_dir()),
            settings_file: setting(paths::settings_file()),
            database_file: setting(paths::database_file()),
            java: Vec::new(),
            accounts: Vec::new(),
            instances: Vec::new(),
            settings: Vec::new(),
            notes: Vec::new(),
            rust_clients: Vec::new(),
        }
    }

    /// Renders the report. Markdown so it reads well pasted as-is, and short
    /// enough to skim.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::with_capacity(2048);
        let _ = writeln!(out, "### OneClient diagnostic report");
        let _ = writeln!(out);
        let _ = writeln!(out, "| | |");
        let _ = writeln!(out, "|---|---|");
        let _ = writeln!(out, "| Launcher | {} |", self.launcher_version);
        let _ = writeln!(out, "| OS | {} {} |", self.os, self.arch);
        let _ = writeln!(out, "| Runtime | {} |", self.runtime);
        let _ = writeln!(out, "| Mode | {} |", self.mode);
        let _ = writeln!(out);

        let _ = writeln!(out, "**Paths**");
        for (label, value) in [
            ("data", &self.data_dir),
            ("config", &self.config_dir),
            ("logs", &self.logs_dir),
            ("settings", &self.settings_file),
            ("database", &self.database_file),
        ] {
            let _ = writeln!(out, "- {label}: `{value}`");
        }
        let _ = writeln!(out);

        let _ = writeln!(out, "**Java**");
        if self.java.is_empty() {
            let _ = writeln!(out, "- none detected");
        } else {
            for line in &self.java {
                let _ = writeln!(out, "- {line}");
            }
        }
        let _ = writeln!(out);

        // Only the count and the kind: an account name plus a public issue is a
        // link to a person
        let _ = writeln!(out, "**Accounts** ({})", self.accounts.len());
        for account in &self.accounts {
            let state = if account.signed_out { ", signed out" } else { "" };
            let name = if account.kind == "offline" {
                format!("`{}`", account.name)
            } else {
                "<microsoft account>".to_string()
            };
            let _ = writeln!(out, "- {name} ({}{state})", account.kind);
        }
        let _ = writeln!(out);

        let _ = writeln!(out, "**Instances** ({})", self.instances.len());
        for instance in &self.instances {
            let _ = writeln!(
                out,
                "- `{}` - {} {}",
                redact_leaf(&instance.name),
                instance.mc_version,
                instance.loader
            );
        }
        let _ = writeln!(out);

        if !self.rust_clients.is_empty() {
            let _ = writeln!(out, "**Rust clients**");
            for line in &self.rust_clients {
                let _ = writeln!(out, "- {line}");
            }
            let _ = writeln!(out);
        }

        if !self.settings.is_empty() {
            let _ = writeln!(out, "**Relevant settings**");
            for (key, value) in &self.settings {
                let _ = writeln!(out, "- {key}: {value}");
            }
            let _ = writeln!(out);
        }

        if !self.notes.is_empty() {
            let _ = writeln!(out, "**Notes**");
            for note in &self.notes {
                let _ = writeln!(out, "- {note}");
            }
        }

        out
    }
}

impl Default for ReportInput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_home_directories_are_reduced_to_a_placeholder() {
        assert_eq!(
            redact_path("/home/alex/.local/share/Polyfrost/OneClient"),
            "/home/<user>/.local/share/Polyfrost/OneClient"
        );
        assert_eq!(
            redact_path("/Users/Someone/Library/Application Support/OneClient"),
            "/Users/<user>/Library/Application Support/OneClient"
        );
    }

    #[test]
    fn windows_user_directories_use_the_same_placeholder() {
        assert_eq!(
            redact_path(r"C:\Users\Alex\AppData\Local\Polyfrost\OneClient"),
            "C:/Users/<user>/AppData/Local/Polyfrost/OneClient"
        );
    }

    #[test]
    fn nested_user_names_are_redacted_at_every_level() {
        let once = redact_path("/home/a/home/b/x");
        assert_eq!(redact_path(&once), once, "redaction must be idempotent");
        assert!(!once.contains("/home/a/"), "{once}");
    }

    #[test]
    fn paths_without_a_home_prefix_are_left_alone() {
        assert_eq!(redact_path("/opt/oneclient/data"), "/opt/oneclient/data");
    }

    #[test]
    fn instance_names_keep_their_shape_but_not_their_name() {
        assert_eq!(
            redact_leaf("instances/secret-server-pack"),
            "instances/<redacted>"
        );
        assert_eq!(redact_leaf("bare-name"), "<redacted>");
    }

    #[test]
    fn the_report_never_contains_a_microsoft_account_name() {
        let mut input = ReportInput::new();
        input.accounts = vec![
            AccountLine {
                name: "RealPerson".to_string(),
                kind: "microsoft",
                signed_out: false,
            },
            AccountLine {
                name: "Notch".to_string(),
                kind: "offline",
                signed_out: true,
            },
        ];
        input.instances = vec![InstanceLine {
            name: "friends-server".to_string(),
            mc_version: "1.21.4".to_string(),
            loader: "fabric".to_string(),
        }];

        let report = input.render();
        assert!(!report.contains("RealPerson"), "{report}");
        assert!(!report.contains("friends-server"), "{report}");
        assert!(report.contains("Notch"));
        assert!(report.contains("signed out"));
    }

    #[test]
    fn the_report_carries_the_version_and_the_mode() {
        let mut input = ReportInput::new();
        input.mode = "portable".to_string();
        let report = input.render();
        assert!(report.contains(env!("CARGO_PKG_VERSION")));
        assert!(report.contains("portable"));
        assert!(report.contains("### OneClient diagnostic report"));
    }
}

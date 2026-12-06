# Portable mode

A normal OneClient install keeps everything it writes under the user's data
folder (`%LOCALAPPDATA%\Polyfrost\OneClient` on Windows,
`~/.local/share/Polyfrost/OneClient` on Linux, `~/Library/Application Support/...`
on macOS). Portable mode keeps it all in `OneClient-data` next to the
executable instead, so a copy on a USB stick, in a temp folder, or in a zip you
unpacked leaves nothing behind in the user profile.

## Turning it on

Either:

- run `oneclient_app.exe --portable`, or
- put an empty `portable.txt` beside `oneclient_app.exe` and just run it, or
- point it somewhere specific with `--portable=D:\Games\OneClient\data`.

The Windows release ships **`OneClient-Portable.bat`**, which does the first
one for you and creates the folder if it is missing.

## What ends up where

```
<folder with the exe>
├── OneClient-Portable.bat
├── oneclient_app.exe
├── Microsoft.VC143.CRT.*.dll     <- copied from target/crt by the CI job
└── OneClient-data/
    ├── settings.json
    ├── user_data.db
    ├── logs/                      <- what "Open log folder" shows
    ├── instances/                 <- clusters and their mods
    └── rust-clients/pomme/        <- an installed Rust client
```

Keeping the CRT DLLs beside the exe is what lets the portable copy start on a
machine without the Visual C++ redistributable installed. They are the same
Microsoft-signed files the installer bundles; the release attaches the renamed
exe and this script, and `target/crt` in the artifact zip has the DLLs.

## Details that matter

- **Resolved before anything else.** The root is chosen before the settings are
  read, so a portable copy never picks up the installed launcher's paths on the
  same machine.
- **Read-only folders fall back.** A stick that is locked, an ISO mount, or an
  install under `Program Files` gives a write-probe failure at startup, and the
  launcher stays on the standard data folder and says so on the Debug page
  instead of failing halfway through an install.
- **Migration is skipped.** `adopt_legacy_dir()` no longer moves the user's old
  launcher data into a pinned root: `paths::is_overridden()` is checked first.
- **One launcher per copy.** The single-instance socket lives in the portable
  folder too, so two portable copies on different sticks do not fight, while a
  portable copy and an installed one can run at the same time.
- **The Debug page says which mode is running**, with the resolved path.

## Debug page → Diagnostics

The same page has a **Diagnostics** section that builds a report you can copy
and paste:

```
### OneClient diagnostic report

| | |
|---|---|
| Launcher | 2.14.1 |
| OS | windows x86_64 |
| Mode | portable |

**Paths**
- data: `D:/Games/OneClient/OneClient-data`
...
**Accounts** (2)
- <microsoft account> (microsoft)
- `Steve` (offline, signed out)
**Instances** (3)
- `instances/<redacted>` - 1.21.4 fabric
```

It carries the version, OS, run mode, paths, Java runtimes, account *kinds* and
an instance count — no tokens, no Microsoft account names, no cluster display
names, no file contents. Home directories are reduced to `<user>` and instance
paths to `<redacted>`, because the first thing anyone does with the text is
paste it into a chat.

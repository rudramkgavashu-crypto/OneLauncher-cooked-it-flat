# Offline accounts before login — fork guide

This fork of Polyfrost/OneLauncher (OneClient) lets a user **add an
offline account before signing in to Microsoft** — or without ever
signing in. Upstream required a Microsoft account that owns Minecraft
to exist before offline mode could be used at all.

## What changed

### Backend — `packages/oneclient_auth`

| File | Change |
|---|---|
| `src/store.rs` | `insert_offline_account` no longer returns `OfflineRequiresMicrosoft`. A first-ever account becomes `default_user`, so onboarding can continue immediately. `default_account()` no longer rejects an offline default when no Microsoft account exists. |
| `src/service.rs` | `account_for_launch` no longer rejects offline accounts without a Microsoft account. Offline accounts launch with their offline UUID and empty token, exactly as upstream offline accounts already did after login. |
| `src/error.rs` | Removed the now-unused `AuthError::OfflineRequiresMicrosoft` variant. |
| `tests/offline.rs` | Updated: offline creation without Microsoft is allowed (and becomes default); a default offline account still resolves after the last Microsoft account is removed. |

Username rules are unchanged (upstream `validate_offline_username`):
3–16 characters, letters/digits/underscore. UUID is the vanilla
`MD5("OfflinePlayer:<name>")`, so skins/worlds match other launchers.

### UI — `packages/oneclient_app`

| File | Change |
|---|---|
| `src/view/onboarding/account.rs` | The account step now shows **Add offline** next to the Microsoft button, with the same username dialog used in Settings (live UUID preview, validation errors). Adding an offline account makes it the current account, which enables **Continue**. Onboarding subtitle updated accordingly. |
| `src/view/app/settings/accounts.rs` | The **Add offline** button is no longer disabled when no Microsoft account exists, and the "add a Microsoft account first" hint is gone. |
| `src/hooks/queries/auth.rs`, `mod.rs`, `queries/mod.rs` | Removed the now-unused `accounts_have_microsoft` helper and its re-exports. |
| `lang/en_us.json` | Updated onboarding subtitle; removed the obsolete `settings.accounts.microsoft_required` string. Other locales come from Crowdin. |

The control-center "Microsoft Account required" state also fixes
itself: it was reacting to `default_account()` erroring, which no
longer happens for standalone offline accounts.

## Behaviour

- **First run:** Welcome → … → Account step → **Add offline** →
  enter username → **Add account** → Continue is enabled.
  Microsoft sign-in remains available and fully unchanged.
- **Settings → Accounts:** offline accounts can be added at any time,
  with or without a Microsoft account, and set as default.
- **Launching:** an offline default account launches standalone —
  singleplayer, LAN, and servers with `online-mode=false` work.
  Servers with `online-mode=true` (e.g. Hypixel) still require a
  genuine Microsoft account; that is enforced by the server.
- **PolyPlus features** (friends/chat/parties, wardrobe/cloud sync)
  still require Microsoft sign-in — they are online services.
- **First download** of the game, Java, loaders and mods still needs
  an internet connection; offline refers to the account, not the
  initial setup.

## Get the Windows `.exe` without compiling (GitHub builds it)

This fork ships `.github/workflows/build-my-exe.yml`. GitHub's servers
compile the app and give you a downloadable installer — you never need
Rust installed locally.

1. **Fork** `Polyfrost/OneLauncher` on GitHub (Fork button, top-right).
2. Clone your fork and apply the patch (needs Git installed):
   ```bash
   git clone https://github.com/<you>/OneLauncher.git
   cd OneLauncher
   git apply offline-accounts.patch
   git add -A
   git commit -m "Add offline accounts before login"
   git push
   ```
3. Open your fork on GitHub → **Actions** tab (click
   *"I understand my workflows…"* / enable workflows if prompted).
   The push auto-starts **Build My Offline Launcher (.exe)**
   (first build takes ~20–40 minutes; later builds are faster).
4. When it finishes (green ✔): click the run → scroll to
   **Artifacts** → download
   `OneClient-Offline-Windows-x64-Installer` (a .zip).
5. Unzip it and run `oneclient_app_*-setup.exe`
   (unsigned build → SmartScreen: *More info → Run anyway*).
   The portable `oneclient_app.exe` artifact also runs by double-click.

Artifacts are kept for 30 days. To rebuild anytime:
**Actions → Build My Offline Launcher (.exe) → Run workflow.**

Upstream's own `OneClient Nightly (Unsigned)` workflow also runs on
push and uploads a raw `oneclient_app-windows-x86_64.exe` plus
macOS/Linux builds.

## Build & run locally (optional)

Requires Rust 1.97+ (see upstream README / `rustup`).

```bash
# Run the app
cargo run -p oneclient_app

# Run the auth tests (offline-account behaviour)
cargo test -p oneclient_auth --test offline

# Release binary
cargo build -p oneclient_app --release
```

Packaging (installers/AppImage/.deb/.dmg) uses `cargo-packager` as
upstream — see the *Packaging / Releasing* section of the README.

## Making it your own on GitHub

1. Fork `Polyfrost/OneLauncher` on GitHub (button at the top-right).
2. Clone your fork, apply `offline-accounts.patch` from this bundle:
   ```bash
   git clone https://github.com/<you>/OneLauncher.git
   cd OneLauncher
   git apply offline-accounts.patch
   ```
   (The workspace copy this patch was generated from already has the
   changes applied — `git diff` there shows the same patch.)
3. Rename your fork if you like: app display name and packaging
   metadata live in `packages/oneclient_app/Cargo.toml`
   (`[package.metadata.packager]`) and `src/constants.rs`.
4. Push to your fork; GitHub Actions can build release installers
   for Windows/macOS/Linux from the upstream workflows.

## Notes

- This is an independent modification of Polyfrost/OneLauncher,
  GPL-3.0-only like upstream. It is not endorsed by Polyfrost,
  Mojang or Microsoft, and does not bypass any server-side
  authentication: offline accounts only join servers that allow them.

# Offline accounts before login — fork guide

This fork of Polyfrost/OneLauncher (OneClient) lets a user **add an
offline account before signing in to Microsoft** — or without ever
signing in. Upstream required a Microsoft account that owns Minecraft
to exist before offline mode could be used at all.

## What changed

### Backend — `packages/oneclient_auth`

| File | Change |
|---|---|
| `src/store.rs` | `insert_offline_account` no longer returns `OfflineRequiresMicrosoft`. A first-ever account becomes `default_user`, so onboarding can continue immediately. `default_account()` no longer rejects an offline default when no Microsoft account exists. `list_accounts()` is now ordered (case-insensitive by username) instead of following `HashMap` order, which is randomised per process — account rows no longer shuffle between launches, and the implicit default (`first_account_id()`) is the same "first account" the lists show. |
| `src/service.rs` | `account_for_launch` no longer rejects offline accounts without a Microsoft account. Offline accounts launch with their offline UUID and empty token, exactly as upstream offline accounts already did after login. |
| `src/error.rs` | Removed the now-unused `AuthError::OfflineRequiresMicrosoft` variant. |
| `tests/offline.rs` | Updated for the new behaviour, plus a test that drives the real feature path: add an offline account to a store that has never seen a Microsoft sign-in, persist it, reload from disk, and resolve it through `AuthService::default_account_for_launch()`. |

Username rules are unchanged (upstream `validate_offline_username`):
3–16 characters, letters/digits/underscore. UUID is the vanilla
`MD5("OfflinePlayer:<name>")`, so skins/worlds match other launchers.

### UI — `packages/oneclient_app`

| File | Change |
|---|---|
| `src/components/offline_account_dialog.rs` | **New.** One "Add offline account" dialog shared by onboarding and Settings: name field, live UUID preview, duplicate/invalid-name hints, inline error, and Add disabled until the name is usable. Add locks from the press until the mutation settles, so the window between "added" and the account list refetching cannot produce a duplicate-username error. The error is only shown once this dialog has attempted something, so reopening it does not flash the previous attempt's failure. Has unit tests for the name rules and the form state machine. |
| `src/view/onboarding/account.rs` | The account step shows **Continue without signing in** next to the Microsoft button, opening the shared dialog. Adding an offline account makes it the current account, which enables **Continue**. Subtitle updated accordingly. (~130 lines of dialog/mutation plumbing removed.) |
| `src/view/app/settings/accounts.rs` | The **Add offline** button is no longer disabled when no Microsoft account exists, the "add a Microsoft account first" hint is gone, and the duplicated dialog/form state is replaced by the shared component. |
| `src/components/control_center.rs` | Dropped the unreachable "Microsoft Account required" state and its string. A signed-out account now shows as signed out and opens the switcher, instead of being treated as "no account". A failed account read is shown as loading, never as "sign in". |
| `src/hooks/queries/auth.rs`, `mod.rs`, `queries/mod.rs` | Removed the unused `accounts_have_microsoft` helper; added `use_mutation_ok`, `mutation_err_text` and the `AddOfflineAccountForm` reducer shared by the dialog. Offline adds now toast like Microsoft adds do. |
| `lang/en_us.json` | Updated onboarding subtitle and button, added the offline-dialog hints, removed the obsolete strings. Other locales come from Crowdin. |

## Behaviour

- **First run:** Welcome → … → Account step → **Continue without
  signing in** → enter username → **Add account** → Continue is
  enabled. Microsoft sign-in remains available and fully unchanged.
- **Settings → Accounts:** offline accounts can be added at any time,
  with or without a Microsoft account, and set as default. Adding one
  never silently changes which account launches; only the first-ever
  account becomes the default.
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

GitHub's servers compile the app and give you a downloadable
installer — you never need Rust installed locally.

1. **Fork** `Polyfrost/OneLauncher` on GitHub (Fork button, top-right).
2. Apply this fork's changes on top of the upstream commit you forked
   from. If you have this repository checked out, the whole change is
   one mergeable branch:
   ```bash
   git clone https://github.com/<you>/OneLauncher.git
   cd OneLauncher
   git remote add fork https://github.com/rudramkgavashu-crypto/OneLauncher-cooked-it-flat.git
   git fetch fork main
   git merge fork/main          # or: git cherry-pick <commit>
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
push and uploads `oneclient_app-windows-x86_64*` plus macOS/Linux
builds, so the fork-specific workflow is only needed if you want the
NSIS installer from a push.

## Build & run locally (optional)

Requires Rust 1.97+ (see upstream README / `rustup`).

```bash
# Run the app
cargo run -p oneclient_app

# Auth behaviour (offline accounts, ordering, the launch path)
cargo test -p oneclient_auth

# The shared offline dialog's name rules and form state machine
cargo test -p oneclient_app offline_account_dialog

# Release binary
cargo build -p oneclient_app --release
```

Packaging (installers/AppImage/.deb/.dmg) uses `cargo-packager` as
upstream — see the *Packaging / Releasing* section of the README.

## Making it your own on GitHub

1. Fork `Polyfrost/OneLauncher` on GitHub (button at the top-right).
2. Rename your fork if you like: app display name and packaging
   metadata live in `packages/oneclient_app/Cargo.toml`
   (`[package.metadata.packager]`) and `src/constants.rs`.
3. Push to your fork; GitHub Actions can build release installers
   for Windows/macOS/Linux from the upstream workflows.

## Notes

- This is an independent modification of Polyfrost/OneLauncher,
  GPL-3.0-only like upstream. It is not endorsed by Polyfrost,
  Mojang or Microsoft, and does not bypass any server-side
  authentication: offline accounts only join servers that allow them.

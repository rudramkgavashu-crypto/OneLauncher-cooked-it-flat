---
default: minor
---

# Rust-native Minecraft clients, and a lighter way to reach them

A new **Rust clients** page under Settings > Game collects the community
projects that rewrite Minecraft in Rust:

- **Pomme** can be installed from here. The launcher reads the project's
  newest stable release, downloads the archive for your system, checks it
  against the `sha256sums.txt` the project publishes, and only then unpacks it
  and marks the install. A mismatched download is discarded rather than left on
  disk, and an install that is already current shows no update button.
- **Horizon** ("Minecraft: Rust Edition") is offered as a link to its own site.
  It is closed-source and served from its own mirror, so there is no checksum
  the launcher could verify; downloading it here would mean running an
  unverified binary.

The page says what is installed, what version is current, and how big the
download is, and it degrades honestly: on systems no project builds for, or
when the release list cannot be read, it says so instead of failing silently.
An installed copy can be revealed in the file manager, and the page is also
reachable from the control center and from settings search.

Shared helpers: `oneclient_core::rust_clients` (release selection, checksum
matching, verified install) and `polyio::sha256_file`.

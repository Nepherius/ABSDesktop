# ABSDesktop

Native Linux desktop streaming client for **Audiobookshelf (audiobooks)** featuring a focused desktop library app paired with an **Ultra-Minimal Overlay HUD** for effortless playback control while working or gaming.

## Highlights

- **Single Rust Playback & Sync Core**: Native `libmpv` (`libmpv2`) multi-track audio engine, authenticated loopback HTTP stream & cover proxy (`127.0.0.1`), automatic JWT token refresh (`POST /auth/refresh`), and resilient 15s + event-driven progress sync with SQLite offline retry queuing.
- **Dual Authentication + OS Keyring**: Sign in with **Username & Password** (ABS v2.26+ JWT refresh + legacy token fallback) or a static **API Key**, stored in the Linux OS Keyring (Secret Service / KWallet) with a `0600` local fallback.
- **Ultra-Minimal Overlay HUD + Click-Through Ghost Mode**: Frameless, transparent, always-on-top, draggable, and resizable between a **Horizontal Strip** and **Vertical Card**, with configurable opacity, unhovered dimming, KDE Wayland / XWayland position persistence, and toggleable **Click-Through (Ghost) Mode** so clicks pass straight into games beneath it.
- **Global Hotkeys**: System-wide customizable hotkeys (`Alt+Shift+O` Overlay HUD, `Alt+Shift+G` Ghost Mode, `Alt+Shift+Space` Play/Pause, `Alt+Shift+Left/Right` Skip) plus native D-Bus **MPRIS2** media keys and KDE Plasma media widget integration.
- **Offline Audiobook Downloads**: Download multi-track or single-file audiobooks locally for zero-latency local playback and offline listening with automatic progress sync on reconnect.
- **Infinite Scroll Library & Focus Sync**: Automatic IntersectionObserver pagination for 1,000+ book libraries and multi-device progress refresh on window focus.
- **Signed In-App Auto-Updates**: Non-blocking startup checks against signed GitHub Releases (`latest.json`) plus manual update checks in Settings.
- **Cool Slate & Indigo Minimal Theme**: Instant Dark and Light theme toggle across both windows.

## System Prerequisites (Linux)

- `mpv` (`libmpv.so`)
- Tauri 2 Linux dependencies (`webkit2gtk-4.1`, `gtk3`, `libayatana-appindicator`, `librsvg`)
- Rust `1.77+` and Node.js `20.19+` / `22.13+`

## Development, Installation & Packaging

```bash
# Install dependencies
npm install

# Run full test, lint, and formatting suite (Vitest + Cargo Test + ESLint + Clippy + Prettier + Rustfmt)
npm run check

# Launch desktop app in dev mode (with Linux WebKitGTK environment sanitizer)
npm run tauri:dev

# Compile release binary and install ~/.local/bin/absdesktop + KDE .desktop launcher
npm run install:local

# Build Linux .deb, .rpm, and .AppImage bundles
npm run tauri:build:linux

# Build and install Arch Linux package via makepkg
npm run build:arch
```

## GitHub Releases & Auto-Update

Release workflows publish Linux desktop packages and signed updater artifacts from `v*` version tags. `npm version` automatically runs `scripts/sync-version.cjs` to synchronize the version across `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, and `packaging/arch/PKGBUILD`:

```bash
npm version patch
git push
git push --tags
```

Tag names use the `v` prefix (for example `v0.1.1`).

The GitHub Actions release workflow (`.github/workflows/release.yml`) builds and publishes:

- Linux Debian package (`.deb`)
- Linux RPM package (`.rpm`)
- Linux AppImage (`.AppImage`)
- Signed updater artifacts (`.sig` / `.AppImage.tar.gz`) and `latest.json`

Release builds require these GitHub Actions repository secrets:

- `TAURI_SIGNING_PRIVATE_KEY` (contents of `~/.tauri/absdesktop.key`)
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (leave empty if generated without a password)

ABSDesktop checks the latest GitHub release after startup (and on demand in **Settings → Application Updates**). AppImage installations download, verify, and install updates directly in-app; Arch Linux, Debian, and RPM installations upgrade through their package manager or a newly downloaded package.

## License

ABSDesktop is free software, licensed under the [GNU General Public License v3.0](LICENSE) (`GPL-3.0-only`).

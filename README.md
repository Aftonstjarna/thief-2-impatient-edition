# Thief II: The Metal Age — Remastered Installer (Windows & Linux)

A standalone, pure-Rust GUI + CLI installer that builds a fully patched, self-contained `fms/thief_2.kpf` package for **Thief: The Dark Project Remastered** using copyrighted *Thief II* game assets sourced directly from your own Thief II installation (stock Steam/GOG **or** T2Fix-patched).

No retail *Thief II* assets are bundled in this repository.

---

## Features

- **Cross-Platform GUI & CLI (Windows + Linux)**:
  - Launch with no arguments for a native GUI with folder pickers, install auto-detection (Steam & GOG), progress bar, and live log.
  - Pass `--cli` / flags for headless/scripted builds or `.kpf` verification (`--verify-only`).
- **Supports Stock & T2Fix Installs**: Automatically imports `RES/*.crf`, `miss*.mis`, `dark.gam`, `motiondb.bin`, `MOVIES/*.avi`, plus optional `cam_mod.ini` / `PATCH/` / `MODS/` / `dbmods/` layers.
- **Full Remastered Compatibility**:
  - Embeds ported 64-bit Squirrel scripts (`sq_scripts/T2_*.nut`) covering Missions 1–16 + `dark.gam` + T2Fix scripts.
  - Embeds deferred `DiffDestroy`/`DiffPermit` fixes (`90_fix_diffdestr.dml`) and T1 achievement isolation (`95_undo_t1_ach.dml`).
  - Upgrades `+Receptron` → `++Receptron` in `.dml` patches to prevent engine `ILinkQuery` leaks across mission restarts.
  - Converts `.dds` textures (including 32-bit uncompressed BGRA `.dds`) → lossless RGBA `.png`.
  - Converts `.avi` briefings/cutscenes → VP9/Opus `.webm` via `ffmpeg` (with built-in static `ffmpeg` downloader).
  - Unshadows Nightdive Remaster TrueType fonts, UI strings, book layouts, and HD 3D models (Tiers 1–2) and strips dead 32-bit `.osm`s / authoring junk / exact duplicates (Tier 3).

---

## Usage

### GUI Mode
Run the binary with no arguments:
```bash
./t2-re-impatient-installer
```
(Or double-click `t2-re-impatient-installer.exe` on Windows.)

### CLI Mode
```bash
# Auto-detect installs, download ffmpeg if missing, and build fms/thief_2.kpf:
./t2-re-impatient-installer --cli --download-ffmpeg

# Explicit paths:
./t2-re-impatient-installer --cli \
  --t2 "/path/to/Thief 2" \
  --remaster "/path/to/Thief The Dark Project Remastered" \
  --ffmpeg /usr/bin/ffmpeg

# Verify an existing thief_2.kpf:
./t2-re-impatient-installer --verify-only "/path/to/fms/thief_2.kpf"
```

---

## Building from Source

Requires Rust (`cargo` / `rustc`). Zero C `-dev` dependencies required:

```bash
cd t2-re-impatient-installer
cargo build --release
```

On Windows, cross-compilation from Linux is also supported via `cargo-xwin` or GitHub Actions ([`.github/workflows/release.yml`](.github/workflows/release.yml)).

---

## Legal & Trademarks

- **Requires legitimately owned copies** of *Thief II: The Metal Age* and *Thief: The Dark Project Remastered*. Zero retail game assets (models, textures, audio, missions, strings, or movies) are bundled in this repository; all game data is sourced locally from the user's own installation.
- **Not affiliated with or endorsed by** Looking Glass Studios, Eidos, Square Enix, Embracer Group, Nightdive Studios, or Atari. All trademarks belong to their respective owners.
- **License**: Installer code and clean-room Squirrel compatibility scripts are licensed under the [MIT License](LICENSE). Optional `ffmpeg` downloads fetch official LGPL static builds (`BtbN/FFmpeg-Builds`).

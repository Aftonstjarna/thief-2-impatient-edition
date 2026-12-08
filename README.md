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
  - Embeds deferred `DiffDestroy`/`DiffPermit` fixes (`90_fix_diffdestr.dml`), T1 achievement isolation (`95_undo_t1_ach.dml`), and mission DML/material fixes (*Eavesdropping* listening rooms, *Trail of Blood* blue water opacity/materials, and *Life of the Party* sky/fog).
  - Upgrades `+Receptron` → `++Receptron` in `.dml` patches to prevent engine `ILinkQuery` leaks across mission restarts.
  - Converts `.dds` textures (including uncompressed 24/32-bit RGB/BGRA and partial-block DXT1/3/5) → lossless RGBA `.png`.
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
cargo build --release
```

On Windows, cross-compilation from Linux is also supported via `cargo-xwin` or GitHub Actions ([`.github/workflows/release.yml`](.github/workflows/release.yml)).

---

## Changelog

### v1.0.0-beta.3
- **Broader DDS conversion** ([PR #1](https://github.com/Aftonstjarna/thief-2-impatient-edition/pull/1) by `@petergeneric`): Added support for uncompressed 24-bpp RGB DDS textures, post-decode cropping for DXT1/3/5 textures with non-multiple-of-4 dimensions, overflow guards, and unit tests.
- **Thief II campaign compatibility fixes** (ported from `Schnitzee/Thief2-Remastered-Nightdive` and verified against retail OSMs):
  - Added *Life of the Party* night sky/fog DML fix (`miss11`), *Trail of Blood* water bank opacity and animated blue water materials (`miss10` / `WATERHW`), and *Eavesdropping* listening-room DML + `StartingPoint` routing (`miss6`).
  - Added buffered Karras speech playback (`T2BufferSpeechSchema`, single-speaker Soulforge intro, no attack preemption), `T2RotateLever` for rotate-tweq torch sconces (`miss4`, `miss8`, `miss9`, `miss11`), archetype redirects for `TrapFlags == 0` traps, and direct-trap remapping in `generate_trapflags_dml` (`miss1`).
  - Improved `CamGrenade`/`CamReturn`, `SecurityDoor`/`InstantiateSuspicious`, `WorkerRobot`, `NoticesPlayerBumps`, `RobotSlayScript`, `CleanUpAttack`, `NumberButton`, `Odometer`, `DoubleButton`, `ConveyorBelt`, `SubDoorJoints`, `SlayFind`/`TrapFindSecret`, `TrapRevert`, `TrapNonFinalComplete`, `TrigOBBPlayer`, `TrigRoomObject`/`TrigRoomDeposit`, `PhysARContact`, `Clock`/`CrazyClock` (`Joint 4`/`Joint 5`), `VisitDecal`, `T2TrigQVar` (save/load subscription + exact decimal suffix modulus), `DewDropGhost`, `M13Goals`, `MrCavador`, `MachineSlot`, `RenewableResource`, and inventory carryover (`ExplosiveCharge`, `FrogEgg`).
- **Installer cleanup & hardening**: Split monolithic `build_thief2_kpf` and `parse_dark_db` into focused functions, hardened integer overflow guards, enabled `clippy::cognitive_complexity`, and simplified the GUI copy, status feedback, and `Advanced options` layout.

### v1.0.0-beta.2
- Fixed `Phantom` (*Trail of Blood*) visibility and fade-in/out lifecycle to match retail Thief II `gen.osm`: `PhantomBegin` teleports via `Route` or `AI_IdleOrgn`, enables `HasRefs`, and smoothly fades `RenderAlpha` `0.0` -> `0.5`; `PhantomEnd` fades `0.5` -> `0.0` and clears `HasRefs`.

### v1.0.0-beta.1
- Initial cross-platform Rust GUI + CLI release of **t2-re-impatient-installer** for Windows and Linux (`--cli`, `--verify-only`, Steam & GOG auto-detection, static `ffmpeg` download fallback).
- Full *Thief II: The Metal Age* asset pipeline: `RES/*.crf`, `miss1..16.mis`, `dark.gam`, `cam_mod.ini`/`PATCH`/`MODS`/`dbmods` support, `.dds` -> PNG texture conversion, VP9/Opus `.webm` cutscene transcoding, Remastered title logo badge + briefing artwork mission thumbnails, and Remaster Tier 1-3 asset unshadowing (`bj_body1.wav`, fonts, UI strings, HD models, `.osm` removal).
- Embedded 64-bit Squirrel campaign compatibility suite (`T2_Gen.nut`, `T2_Fixes.nut`, `T2_DiffFix.nut`, `T2_MissCommon.nut`, Missions 1-16 modules), `TrapFlags`-aware trap replacements, dynamic `92_fix_trapflags.dml` generation, water/gaslight/healing potion/instrument/camera/turret/switch/mine/corpse/clock fixes, `+Receptron` leak upgrade (`++Receptron`), `DiffDestroy` deferral, and T1 achievement isolation.

---

## Credits & Contributors

- **[@Schnitzee](https://github.com/Schnitzee)** — [Thief2-Remastered-Nightdive](https://github.com/Schnitzee/Thief2-Remastered-Nightdive): runtime testing, Squirrel script fixes, and mission DML/material patches adapted into this installer.
- **[@petergeneric](https://github.com/petergeneric)** — broader DDS texture conversion support (24-bpp RGB and partial DXT edge blocks, [PR #1](https://github.com/Aftonstjarna/thief-2-impatient-edition/pull/1)).

---

## AI Notice

This project, its compatibility scripts, and its documentation were created with AI assistance; the maintainer reviews and playtests all output.

---

## Legal & Trademarks

- **Requires legitimately owned copies** of *Thief II: The Metal Age* and *Thief: The Dark Project Remastered*. Zero retail game assets (models, textures, audio, missions, strings, or movies) are bundled in this repository; all game data is sourced locally from the user's own installation.
- **Not affiliated with or endorsed by** Looking Glass Studios, Eidos, Square Enix, Embracer Group, Nightdive Studios, or Atari. All trademarks belong to their respective owners.
- **License**: Installer code and clean-room Squirrel compatibility scripts are licensed under the [MIT License](LICENSE). Optional `ffmpeg` downloads fetch official LGPL static builds (`BtbN/FFmpeg-Builds`).

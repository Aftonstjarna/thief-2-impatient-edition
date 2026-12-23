# Thief II: The Metal Age — Remastered Installer (Windows & Linux)

A standalone, pure-Rust GUI + CLI installer that builds a fully patched, self-contained `fms/thief_2.kpf` package for the *Thief II* campaign and converts *Thief II* Fan Missions (FMs) into standalone `.kpf` packages for **Thief: The Dark Project Remastered** using copyrighted *Thief II* game assets sourced directly from your own Thief II installation (stock Steam/GOG **or** T2Fix-patched).

No retail *Thief II* assets are bundled in this repository.

> **AI Notice:** This project, its compatibility scripts, and its documentation were created with AI assistance; the maintainer reviews and playtests all output.

---

## Features

- **Cross-Platform GUI & CLI (Windows + Linux)**:
  - Launch with no arguments for a native GUI with folder pickers, install auto-detection (Steam & GOG), progress bar, and live log.
  - Pass `--cli` / flags for headless/scripted builds or `.kpf` verification (`--verify-only`).
- **Supports Stock & T2Fix Installs**: Automatically imports `RES/*.crf`, `miss*.mis`, `dark.gam`, `motiondb.bin`, `MOVIES/*.avi`, `DARKINST.CFG` `resname_base` layers (such as `RESPATCH`), plus optional `cam_mod.ini` / `PATCH/` / `MODS/` / `dbmods/` layers.
- **Thief II Fan Mission (FM) Conversion & Preflight Scanner (Beta)**:
  - Convert a single Thief II FM (`.zip` or extracted folder) or batch-convert an entire folder of FMs into standalone `.kpf` archives in GUI or CLI mode, optionally alongside the Thief II campaign build.
  - Run `--fm-scan` to inspect mission scripts, custom `.gam` files, `.dds`/`.avi` assets, and known third-party script dependencies before converting.
  - Automatically downloads and caches `tnhScript 3` (GPLv3, `whoopdedo/tnhscript`) on demand when an FM needs supported `tnhScript` scripts, and supports external Squirrel or 64-bit `*-windows-x86_64.dll` script packs (`--script-pack`, `--install-script-dlls`).
  - Handles FM language-subdirectory audio/string unshadowing and strips overridden vanilla Thief II dialogue and campaign movie subtitles so custom FM audio and subtitles play cleanly.
- **Full Remastered Compatibility**:
  - **Remastered Action Wheel & MCM Support (*Thief II* & *The Black Parade*)**: Installs a freestanding 64-bit script module (`t2wheel-windows-x86_64.dll`) and companion global mod (`mods/t2wheel.kpf`) that dynamically add *Thief II* weapons/tools and *The Black Parade* tools to Nightdive's native 3D action wheels (keyboard/mouse and gamepad) whenever those items exist in the active mission, while leaving vanilla *Thief I* wheels untouched. Also fixes dynamic Items Wheel per-item stack counts and 3D icon models across *Thief II*, *The Black Parade*, and *Thief: The Dark Project*, registers items automatically with `Weapon Wheel+` (`tfwheel.kpf`) when enabled, and includes an optional **Thief II: Impatient Edition** Mod Configuration Menu page (when `thief-mcm` is installed) for binding Mechanical Eye zoom controls (keyboard/mouse and gamepad).
  - Embeds ported 64-bit Squirrel scripts (`sq_scripts/T2_*.nut`) covering Missions 1–16 + `dark.gam` + T2Fix scripts.
  - Embeds deferred `DiffDestroy`/`DiffPermit` fixes (`90_fix_diffdestr.dml`), T1 achievement isolation (`95_undo_t1_ach.dml`), and mission DML/material fixes (*Eavesdropping* listening rooms, *Trail of Blood* blue water opacity/materials, and *Life of the Party* sky/fog).
  - Upgrades `+Receptron` → `++Receptron` in `.dml` patches to prevent engine `ILinkQuery` leaks across mission restarts.
  - Converts `.dds` textures (including uncompressed 24/32-bit RGB/BGRA and partial-block DXT1/3/5) → lossless RGBA `.png`, and composites *Thief II* automap room highlights cleanly onto their map page backgrounds to prevent rendering corruption.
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

You can select **Install Thief II campaign**, **Convert Thief II fan mission(s)** (single `.zip`, extracted FM folder, or a batch folder of FMs), or both in one run.

- **Linux / Steam Deck**: Download `t2-re-impatient-installer-linux-x86_64`, mark it executable (`chmod +x`), and run it directly. No Wine or Proton `WINEDLLOVERRIDES` are required for the installer or `t2wheel-windows-x86_64.dll`.
- **Action Wheels in *The Black Parade* and other FMs**: Running the installer also places `t2wheel-windows-x86_64.dll` and `mods/t2wheel.kpf` into your Remastered folder (or extract `t2wheel-<version>.zip` from the Releases page directly into the game folder). Open **Extras → Mods** and enable **Thief II & Black Parade Action Wheels** (`t2wheel.kpf`) to activate wheel support across *The Black Parade* and other fan missions.

### CLI Mode
```bash
# Auto-detect installs, download ffmpeg if missing, and build fms/thief_2.kpf:
./t2-re-impatient-installer --cli --download-ffmpeg

# Explicit paths:
./t2-re-impatient-installer --cli \
  --t2 "/path/to/Thief 2" \
  --remaster "/path/to/Thief The Dark Project Remastered" \
  --ffmpeg /usr/bin/ffmpeg

# Inspect an FM before converting:
./t2-re-impatient-installer --fm-scan "/path/to/MyFM.zip"

# Convert a single FM or a batch folder of FMs (downloads tnhScript 3 on demand if needed):
./t2-re-impatient-installer --cli --fm "/path/to/MyFM.zip" --download-ffmpeg --download-tnhscript

# Build the Thief II campaign and convert FM(s) in one run:
./t2-re-impatient-installer --cli --thief2 --fm "/path/to/fm_folder" --download-ffmpeg --download-tnhscript

# Supply an external Squirrel or 64-bit DLL script pack (pass --install-script-dlls for *-windows-x86_64.dll packs):
./t2-re-impatient-installer --cli --fm "/path/to/MyFM.zip" --script-pack "/path/to/pack"

# Verify an existing .kpf:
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

### v1.0.0-beta.9
- **HD switch slider orientation fix**: Inverted the HD `swchup.bin` slider axis so on/off positions match *Thief II*.
- **Cemetery gate & courier fix**: Locked `TheNote` in `Courier::OnBeginScript` so `ThePagan` can unlock the cemetery gate (*Trace the Courier*).
- **Consumable stack fix**: Stopped potion and flash mine stacks from double-consuming items in `T2_Gen.nut`.
- **GOG Remastered auto-detection**: Added GOG *Thief: The Dark Project Remastered* install detection via Windows GOG registry keys (`1477689565`) and common Windows/Linux install paths.

### v1.0.0-beta.8
- **Items Wheel stack count fix**: Fixed the Remastered dynamic Items Wheel showing the wrong or non-updating count when carrying multiple distinct stacks of items that share a base archetype (such as keys in *Eavesdropping*).
- **Items Wheel 3D icon & color fix**: Fixed the Remastered dynamic Items Wheel rendering the base archetype model instead of each carried item's actual model and color (such as colored keys and the *Shipping Label* in *Shipping ... and Receiving*). Works across *Thief II*, *The Black Parade*, and *Thief: The Dark Project*.
- **Mission 6 (*First City Bank and Trust*) & campaign room-entry objective fix**: Fixed room-entry objectives (such as *"Get inside the bank."*) failing to complete when colliding *Thief I* mission script modules shadowed `VictoryCheck`, and ported `ResetLockbox` and `HealingWaterFont` cleanly.
- **Moss Arrow spray & spread fix**: Fixed *Thief II* Moss Arrows spawning only a single lump without spraying spores or spreading into surrounding moss patches.
- **Mechanist Worker Bot alertness & noisemaker fixes**: Fixed Mechanist Worker Bots getting permanently capped below full alert after player bumps or noisemakers, restored noisemaker investigation, and fixed camera retraction when returning to low alert.

### v1.0.0-beta.7
- **Gas lamp flame fix**: Fixed *Thief II* gas lamps rendering as bright white, pink, and red squares under the Remastered visual pack by upgrading `GasFlame` to the Remastered blue flame sprite (`ND-flameprtB`) while preserving doused lamp state across saves.
- **Expert difficulty health & mission script loading fix**: Fixed *Eavesdropping* and other missions with mission-specific `dbmods` script directives failing to load required script modules (such as `convict`), restoring Expert difficulty max health (10 health shields) and mission completion checks.
- **Wall sconce switches & HD model orientation fix**: Fixed secret wall sconce levers (`TorchLever`, such as the drain-pipe switch in *Framed*) failing to trigger and rotated Remastered HD wall sconce models (`NEWT01`–`NEWT05`) 180° around Z so wall sconces face outward properly in *Thief II*.

### v1.0.0-beta.6
- **Invisibility Potion fix**: Fixed Invisibility Potions failing to hide Garrett from enemies by matching retail *Thief II* `InvisiPotion` and `Invisible` visibility and enemy-disengagement behavior.
- **Pre-mission shop loadout fix**: Fixed items bought before a mission (such as Slow-fall and Invisibility Potions) disappearing from inventory at mission start.
- **Automap room highlight fix**: Fixed corrupted yellow streaks on *Thief II* automap room highlights by compositing room highlights cleanly onto their map page backgrounds during conversion.
- **Warehouse bay doors & `RESPATCH` support**: Added `DARKINST.CFG` `resname_base` (e.g., `RESPATCH`) loading during conversion and fixed black/recessed warehouse bay doors in *Shipping ... and Receiving*.
- **Mechanical Eye zoom keybinds in MCM**: Added a **Thief II: Impatient Edition** page to the in-game Mod Configuration Menu (`t2wheel.kpf`, when `thief-mcm` is installed) for binding Mechanical Eye Zoom In, Zoom Out, and Zoom Reset on keyboard/mouse and gamepad.

### v1.0.0-beta.5
- **Remastered Action Wheel support for *Thief II* and *The Black Parade***:
  - Installs a native 64-bit script module (`t2wheel-windows-x86_64.dll`) and companion global mod (`mods/t2wheel.kpf`) that dynamically add *Thief II* weapons/tools (`Vine Arrow`, `Flare`, `Flash Mine`, `Invisibility Potion`, `Slow-fall Potion`, `Scouting Orb`, `Frogbeast Egg`, `Explosive Charge`, `Healing Fruit`) and *The Black Parade* tools (`Smoke Bomb`, `Disruption Bomb`, `Spirit Potion`, `Strength Potion`) to Nightdive's native 3D action wheels (keyboard/mouse and gamepad) whenever those items exist in the active mission, leaving vanilla *Thief I* wheels untouched.
  - Registers *Thief II* and *The Black Parade* items into `Weapon Wheel+` (`tfwheel.kpf`) automatically when enabled, and works on both Windows and Linux/Steam Proton with no `WINEDLLOVERRIDES` required.
- **Mission 1 (*Running Interference*) fixes**:
  - Fixed the bird call whistle failing to play its sound and Basso's intro sequence getting stuck when converting T2Fix installs.
  - Fixed electric light switches (`DoubleButton`) failing to toggle lights properly.
  - Fixed Harp and Piano interactions not playing their instrument sounds.
- **Audio & script stability fixes**:
  - Fixed sound playback calls that passed extra arguments to `Sound.PlaySchemaAtObject` / `Sound.PlaySchemaAmbient`, and isolated `LastUse` cooldown state between `Instrument` and `WhistleCall`.

### v1.0.0-beta.4
- **Thief II Fan Mission (FM) converter & preflight scanner (Beta)**: Added single-FM and batch-folder conversion in both GUI and CLI (`--fm`), preflight compatibility scanning (`--fm-scan`), and combined Thief II campaign + FM builds (`--thief2` + `--fm`).
- **On-demand `tnhScript 3` & external script packs**: Automatically downloads and caches `tnhScript 3` (GPLv3, `whoopdedo/tnhscript`) when needed (`--download-tnhscript` or GUI toggle), and adds `--script-pack` / `--install-script-dlls` for external Squirrel and 64-bit native script packs.
- **FM dialogue, subtitle, and script compatibility**: Unshadows FM voice, audio, and string replacements against base Thief II and Remastered language folders; removes vanilla Thief II campaign movie subtitles and overridden dialogue entries so base-game subtitles do not play over custom FM dialogue; fixes case-insensitive `TrapMetaProp` link parameters, `T2_Gen` Squirrel script loading order, and adds `TrapFrobber` / `WelcomeRoom` support.
- **Base-game Mission Select fix**: Stops writing `starting_mission` into generated `fm.cfg` files and strips `starting_mission` / `starting_mission_id` from FM configs so returning to *The Dark Project* no longer forces Mission Select into Keeper Training.
- **Linux file picker fix**: Switched Linux file/folder dialogs to the `xdg-portal` + `async-std` backend, fixing GUI crashes when opening file pickers.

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
- **[@IanGleeson](https://github.com/IanGleeson)** — [Taffer's Mods](https://github.com/IanGleeson/taffer-thief-mods) (`Weapon Wheel+` `::TPWheelRegistry` public registration API used for optional `tfwheel.kpf` integration).

---

## AI Notice

This project, its compatibility scripts, and its documentation were created with AI assistance; the maintainer reviews and playtests all output.

---

## Legal & Trademarks

- **Requires legitimately owned copies** of *Thief II: The Metal Age* and *Thief: The Dark Project Remastered*. Zero retail game assets (models, textures, audio, missions, strings, or movies) are bundled in this repository; all game data is sourced locally from the user's own installation.
- **Not affiliated with or endorsed by** Looking Glass Studios, Eidos, Square Enix, Embracer Group, Nightdive Studios, or Atari. All trademarks belong to their respective owners.
- **License**: Installer code and clean-room Squirrel compatibility scripts are licensed under the [MIT License](LICENSE). Optional `ffmpeg` downloads fetch official LGPL static builds (`BtbN/FFmpeg-Builds`), and optional on-demand `tnhScript 3` downloads fetch `whoopdedo/tnhscript` (GPLv3).

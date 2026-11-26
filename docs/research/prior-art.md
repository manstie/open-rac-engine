# Prior art, references and licences

This is a snapshot from 2026-10-11. Most of the R&C projects listed here are only weeks
old and change daily, so re-check them before you rely on any detail. Entries marked ✔
were confirmed this session through the GitHub API or the project's README. Everything
else comes from web research and has not been re-checked.

**Licence rule for this repo (GPL-3.0-or-later since 2026-10-15; MIT before):**
- Code under a licence GPLv3 can absorb may be reused, keeping its copyright and licence
  notice in the file header and listed below: permissive licences (MIT, ISC, BSD,
  Apache-2.0, zlib, AFL-2.0), GPL-3.0, GPL-2.0-or-later, and LGPL.
- GPL-2.0-only code and code with no licence are reference only. Read them to learn facts,
  then write our own implementation. Never translate their code line by line.
- Never commit decompiled game code, game data or Sony SDK code, whatever licence label a
  project puts on it.

**Acknowledgements:** the README's Acknowledgements lists only the projects we have taken
facts or code from. Every project is noted here, but it goes into the README only when we
first take something from it.

## Ports and decompilations of the games

| Project | What it is | Target | Licence | Status |
|---|---|---|---|---|
| **ReRAC** ✔ [re-rac/rerac](https://github.com/re-rac/rerac) | A native PC port of R&C1 written in **Rust on Bevy** (0.19). Crates for formats, game logic, engine and extractor, plus `cargo xtask`. Format specs in `docs/formats/` were written from Wrench's behaviour without copying its code. Its `moby_rac1.md` (vertex IDs, the vertex cache, the VU0 skinning slots, normals and texture switches) was the reference for our moby mesh decoder on 2026-10-13, and its `moby_skinning_lighting.md` (the metal packets' vertex layout and what R&C1's code does with them) for our metal packets on 2026-10-15; our code is our own, and every rule was checked on UYA's data (`moby-format.md`, "Mesh", "Metal packets"). | One disc: R&C1 NTSC-U SCUS-97199 v1.00 | **ISC** ✔ | Created 2026-09-26 ✔. "All levels load and render", not playable start to finish ✔. Only macOS on Apple Silicon has been tested ✔. Has a launcher repo and a Discord. |
| **rac-rs** ✔ [AsobiCodes/rac-rs](https://github.com/AsobiCodes/rac-rs) | A PC port of R&C1 in Rust. Setup statically recompiles the user's disc into Rust that runs on its own EE core. Graphics, sound, movies, input and the PC features are native code on raw `wgpu` (Vulkan, DX12) with WGSL shaders, not on Bevy. **Its optional modern graphics are what we want from it** (see "rac-rs's graphical enhancements" below). | R&C1 PAL v1.00 SCES-50916 and NTSC-U v1.00 SCUS-97199 ✔. The owner's NTSC-U disc is that one; their PAL disc is v2.00, which rac-rs doesn't support | **GPL-3.0-or-later** ✔ (NOTICE.md; its DLSS files are excepted) | Created 2026-10-14 ✔. v0.5 plays start to credits on Windows and Linux ✔. About 220 stars ✔ (2026-11-05). |
| **OpenRAC** ✔ [OpenRAC/OpenRAC](https://github.com/OpenRAC/OpenRAC) | A hub for matching decomps of all four games, plus a planned OpenGOAL-style native port (C++20, OpenGL 4.1, SDL3, no emulation) | All four games | NOASSERTION ✔ (GPL-3.0-or-later) | Created 2026-10-03 ✔. Port design in `docs/port`: 989snd replaced at its API, no IOP model, rendering hooks at `VU1_sendChain`, `VU1_syncChain` and `sceGsSyncV`. Cross-game docs in `docs/engine/`. |
| **rac1-decomp** ✔ [OpenRAC/rac1-decomp](https://github.com/OpenRAC/rac1-decomp) | Matching decompilation of R&C1 | **SCES_509.16 PAL v2.00 with SHA-1 `79956931…`, which is exactly the user's disc** ✔ | GPL-3.0 ✔ (MIT before 2026-10-07) | About 78% of code matched (decomp.dev). Covers the boot ELF and all 19 overlays. Has `config/names.tsv` and `symbol_addrs.txt`. |
| **Lombyte** ✔ [lombyte-project/Lombyte](https://github.com/lombyte-project/Lombyte) | Matching decompilation of R&C1. Its long-term goal is a native Rust port. | SCUS-97199: its `config/us/checksum.sha1` gives `SCUS_971.99` SHA-1 `72fd1de3…`, **which is exactly the user's disc** ✔ (2026-10-15) | GPL-3.0 ✔ | About 70% |
| OpenRAC/rac2-gc-decomp | GC decompilation | SCUS-97268 v1.01 ✔ (`docs/REGIONS.md`). The user's GC USA disc is v2.00 (Greatest Hits), a different build | MIT | 1–3% |
| platypet2217-star/RAC2Decomp | Functional, non-matching GC decompilation done in Ghidra | GC PAL SCES-51607 | MIT | Unknown |
| OpenRAC/rac3-uya-decomp | UYA decompilation | SCUS-97353 | Tooling GPL-3.0 | The boot pieces rebuild byte-identically; overlays barely started |
| OpenRAC/rac-deadlocked-decomp | DL decompilation | SCUS-97465 | MIT | About 0.5% |
| enzonami/Pipe | UYA extractor, viewer and repacker, written in Rust | SCUS-97353 | MIT | Unknown |

Decompilation progress on decomp.dev, as reported: R&C1 PAL 78.5% (16% fully linked),
R&C1 US 72%, UYA 6.9%, GC 2.8%, DL 0.5%. No decompilation targets R&C3 PAL or Gladiator PAL.

No retail or prototype EE executable is known to keep its symbol tables, so names come
only from the decompilation projects.

### rac-rs's graphical enhancements

Checked on 2026-11-05 from rac-rs's README, NOTICE.md and file tree through the GitHub API
✔. None of its code has been read yet.

rac-rs's Graphics page puts optional modern graphics over the PS2 look. Each has quality
levels, and a Classic setting keeps the original look. They are: enhanced lighting with
volumetric fog, 3D clouds and shining stars, global illumination, ambient occlusion,
dynamic shadows, clear reflective water with waves and tides, vegetation, animated fire
that lights the scene, rising volumetric smoke, fur on Ratchet, shiny metal, sun rays,
frame smoothing and a sharp HUD. It also has FSR and DLSS upscaling, and reads PCSX2
texture packs as they are. Its fire, smoke and metal may help the demo's effects.

- **Where it lives:** `rac-rs/src/engine/viewer/` has one module per effect, with its WGSL
  beside it:
  - `volfog`, `volclouds` and `volsmoke`;
  - `sunshadow` and `shadowvol`;
  - `waterfx`, `vegfx` and `furfx`;
  - `firefx`, `firesim`, `firebook` and `groundfire`;
  - `metalfx` and the other `metal*` modules;
  - `star`, `starfield`, `skyvis` and `sunrecv`;
  - `smooth`, `hudsharp` and `upscale/`.

  Texture packs are in `src/engine/texpack/`, with PCSX2's texture naming in `gsname.rs`.
  Dynamic lights are in `src/engine/dynlight.rs`.
- **How it differs from us:** rac-rs draws what the recompiled game sends the GS (`gscap`
  and `gsfull`, with VU1 in Rust) on raw `wgpu`, and adds its effects to that. We draw
  decoded assets in Bevy. So its shaders and techniques carry over, since Bevy's WESL
  shaders are a superset of WGSL, but its hooks into the frame don't. Each effect has to
  become a Bevy material, render-graph node or post-process pass.
- **Compare with Bevy first:** Bevy 0.20 already has volumetric fog, SSAO, SSR, contact
  shadows, an atmosphere, TAA, SMAA and DLSS (`bevy_pbr`, `bevy_anti_alias`). Weigh rac-rs's
  version of each against Bevy's before porting it. The game-specific effects are where
  rac-rs helps most: water, fire, smoke, fur, metal, vegetation, the sky and stars, the
  HUD, and PCSX2 texture packs.
- **Licence:** GPL-3.0-or-later, so its code may be reused if its notice stays in the file
  header and the reuse is listed here, as with Wrench. These parts are exceptions:
  - Its DLSS bridge (`ngx_abi`, `rac_ngx.dll`) is under NVIDIA's licence, with a GPL
    section 7 exception of rac-rs's own. Leave it out.
  - Its FSR files are AMD's, under MIT.
  - Its level readers that began as ports of rac1-decomp's MIT Python tools also carry
    rac1-decomp's notice.
- **Off limits:** the README says rac-rs rewrites original functions in Rust "where a fix,
  a PC feature or speed needs it". `rac-rs/src/rac1/game/` and `rac-rs/src/rac1/retail/`
  look like where those rewrites live. Treat them as decompiled game code and never copy
  them. Check where baked data such as `viewer/firebook/firebook.r8g8.z` (6 MB) comes from
  before taking any of it.
- **Tuned for R&C1:** rac-rs's effects are tuned for R&C1's levels; ours are UYA's and
  DL's.

### rac-rs's runtime

Checked on 2026-11-05 from the file tree and the headers of the files named here, through
the GitHub API ✔. Their bodies haven't been read.

rac-rs runs R&C1's own code. Running the games is outside this project's scope (PLAN §1),
so this is for reference. Its parts:

- **The recompiler** is a Python script that setup runs, `tools/recgen_iso.py`. It reads the
  boot ELF and each level's overlay records from the user's ISO and writes one Rust
  function per game function. Control flow is structured where the graph allows and a
  `loop { match pc }` where it doesn't.
  - The functions come from a list of entry and end addresses per level
    (`tools/fn_bounds.tsv`). A coverage run picks which get compiled, and anything else
    runs in the interpreter.
  - Setup downloads a Rust toolchain to build the generated crates, which takes 10–30
    minutes and about 6 GB of memory.
- **The EE core** is the `oracle/` crate:
  - an R5900 interpreter that the generated code shares (`core/src/cpu.rs`, `fpu.rs`,
    `vu.rs`: integer, MMI, FPU, VU0 macro mode);
  - memory and DMA (`mem.rs`), VIF and VU (`vif.rs`, `vu.rs`, `vu0aot.rs`);
  - a high-level kernel (`hle.rs`), with `cold.rs` booting the ELF from the ISO with no
    BIOS and no savestate;
  - the memory card (`mc.rs`), the SPU2 (`spu2.rs`) and the IOP's 989snd driver
    (`snd989/`, with tests).
- **Game-specific parts:** the addresses of the SDK functions it hooks, its stub and boot
  hook rules (`stubs.txt`, `cold_hooks.txt`) and constants such as the vblank counter. For
  GC PAL it has begun a second profile, `oracle/src/rc2/`, which finds the same SDK
  functions at GC's addresses by matching masked code (`ver::Addrs`).
- **Drawing** has two paths:
  - The default draws the game's state natively on `wgpu` from the level's decoded assets
    (`rac-rs/src/engine/viewer/`), as OpenGOAL does.
  - `--gsfull` (`rac-rs/src/engine/gsfull/`) runs VIF1, VU1 and a software GS. VU1 has an
    interpreter, and `tools/vu/vu1gen.py` translates the disc's microprograms to Rust. This
    shows a game's whole picture with no renderer written for it. GC uses it for the HUD
    and effects over its world.
- **What would carry to UYA:** the CPU core, the kernel, VIF, VU, GS and SPU2 models, and
  probably 989snd, once their R&C1 addresses become a UYA profile as `rc2/` is for GC.
  UYA's function list, level loader and game hooks would be new.
- **Off limits**, besides `src/rac1/game/` and `src/rac1/retail/` (above):
  - `oracle/src/hs_hands/` holds rewrites of R&C1's hottest functions, generated from the
    game's code, so it is game code.
  - The PGO profiles in `pgo/` come from running the game.
- **Check before taking:** `snd989/` reimplements Sony's 989snd from its IOP module (its
  comments cite the module's addresses), as OpenGOAL's port did from Jak's. Find out how it
  was written before taking any of it, and prefer our OpenGOAL port where the two overlap.
- **Scale:** its comments mention its 137th development session ("dev s137"). R&C1 has
  decompilations at 72–78% to check against; UYA's is at about 7%.

## Modding tools and format references

- **Wrench** ✔ [chaoticgd/wrench](https://github.com/chaoticgd/wrench)
  - Licence: GPL-3.0 ✔. `src/memmap.c` is BSD-2.
  - Version: v0.6, released 2026-10-04.
  - **Supports all six of the user's serials** checked on 2026-10-11 (the NTSC-U R&C1 and GC
    discs came later and are unchecked).
  - Main tool: `wrenchbuild unpack|pack -g rac|gc|uya|dl -r us|eu|...`.
  - Docs worth reading for facts: `file_loading.md`, `level_core.md`, `gameplay.md`,
    `renderers.md`, `moby_renderer.md`, `tfrag_renderer.md`, `shrub_renderer.md`,
    `collision.md`, `textures.md` and `asset_reference.md`.
  - Source worth reading for facts: `src/iso/table_of_contents.*`,
    `src/iso/wad_identifier.cpp`, `src/engine/compression.cpp`, `src/core/elf.cpp`,
    `src/core/release.cpp` and `src/wrenchbuild/level/*`.
  - Known bugs:
    - Repacked DL and Gladiator ISOs hang when a level loads (#313, #329).
    - Repacked R&C1 ISOs have texture and collision glitches (#288).
    - When unpacking R&C1, Wrench reads only `gameplay_ntsc`.
  - It is the best tool for cross-checking our own extractor's output locally.
- **Replanetizer** ([RatchetModding/Replanetizer](https://github.com/RatchetModding/Replanetizer))
  - Licence: GPL-3.0.
  - It edits levels from the PS3 HD versions.
  - Its gameplay layouts are the PS2 ones converted to big-endian, which makes it useful
    for field names and meanings.
  - Its render formats are re-encoded and differ from the PS2.
- **Horizon** ([Horizon-Private-Server](https://github.com/Horizon-Private-Server))
  - Licence: MIT. It revives online play for UYA and DL.
  - **libdl** ✔ ([Dnawrkshp/libdl](https://github.com/Dnawrkshp/libdl), MIT ✔) targets DL
    NTSC-U SCUS-97465 only.
    - Headers: `Moby` (about 400 moby IDs), `Player`, `HeroPlayerConstants`, `GadgetDef`.
    - It also lists function addresses. Its fixed addresses for the resident program
      (library code, the network library high in memory, globals) hold in single player
      too; its `_inGame` and `_inLobby` ones are multiplayer overlays. They seeded
      `re/SCUS-97465/symbols.toml` on 2026-10-15, and through matching code, the other
      three releases' (`engine-notes.md`, "Code layout and overlays").
    - Its `Player.SkinMoby` and skin and wrench class IDs led to DL's skins on 2026-10-15
      (`moby-format.md`, "DL's skins"); everything used was checked in the game's code
      and data.
  - **libuya** (`horizon-uya-patch/libuya`, MIT) builds for both UYA NTSC and PAL.
    - It defines `MobyClass` and `Moby`.
      - Its `MobyClass` and `MobySeq` layouts were the starting point for
        `moby-format.md` (2026-10-13). Everything used was re-checked against UYA NTSC's
        data. Its `Moby` animation fields don't match UYA's single-player hero.
    - It lists per-map overlay addresses.
    - **Its addresses are the multiplayer program's**, which is linked differently from
      single player: none of its data addresses is used by single-player code, and its
      library functions sit 0x32D0 to 0x57D38 higher than in single player
      (`engine-notes.md`, "Code layout and overlays"). Using them needs a multiplayer
      memory image, or matching each function's code into single player.
- **Lists of memory addresses:** Programie/RCMemory covers PAL R&C1–3 in PCSX2 format. It
  has no licence, so we take single addresses from it as facts and re-verify them (its R&C3
  hero position, 0x1A4C60, checked out on 2026-10-11).
  There is also the "Ratchet & Clank Series Addresses" spreadsheet and CreepNT/MobyViewer.
  RaCMAN covers only the PS3 and RPCS3 versions.
- **Index of community links:** [rac-modding-resources](https://github.com/RatchetModding) (CC0).

## Emulators and runtimes (for HLE and correctness reference)

- **PCSX2** ([PCSX2/pcsx2](https://github.com/PCSX2/pcsx2))
  - Licence: GPL-3.0+. Version: v2.8.2, released 2026-09-04.
  - Its debugger can import symbols (ELF, `.mdebug`/STABS, SNDLL, `.sym`) through CCC. It
    supports conditional breakpoints, memory search and function hashing, which helps tell
    overlays apart.
  - **PINE IPC:**
    - Enable it under Settings → Advanced. It listens on a Unix socket at
      `$XDG_RUNTIME_DIR/pcsx2.sock`, slot 28011.
    - It can read and write 8, 16, 32 and 64-bit values in EE memory, batched, and can
      save and load states.
    - A Rust client exists: `pine-ipc` (MIT). We wrote our own small client in
      `tools/pine-probe` instead, from the protocol facts in PCSX2's `PINE.cpp`, because we
      need raw batched reads and the protocol is tiny.
    - PINE reads run on PCSX2's own thread while the game keeps running, so a batch is not
      a consistent snapshot. `pine-probe capture` works around this.
  - **Input recordings** (`.p2m2`) and **savestates** (`.p2s`, zip with Zstandard members)
    are read by `tools/pine-probe` from format facts in PCSX2's `Recording/` and
    `SIO/Memcard/` sources (GPL, facts only).
  - **GameDB:** all eight R&C serials need `EETimingHack`. There are also GS fixes, listed
    in [engine-notes.md](engine-notes.md#rendering).
  - **Patches:** widescreen patches exist for every serial except the R&C1 NTSC-U one, which
    is broken. 60 fps split-screen patches exist for UYA and DL.
- **Play!** ([jpd002/Play-](https://github.com/jpd002/Play-))
  - Licence: BSD-2-Clause, permissive.
  - It emulates the BIOS at a high level and reimplements the IOP kernel and modules in C++
    (`Source/iop/`).
  - It is the best permissively licensed reference for high-level emulation of the IOP
    kernel and SIF RPC.
- **DobieStation**
  - Licence: GPL-3.0. Inactive since 2021.
  - A compact C++ codebase covering the EE, VU, IOP and a software GS.
- **PS2SDK**
  - Licence: AFL-2.0.
  - Open reimplementations of the IOP modules (sifman, sifcmd, padman, mcserv, libsd, …).
    Use it for RPC protocols and import tables.
- **ps2tek**
  - <https://psi-rockin.github.io/ps2tek/>. It has no licence file: read it, but don't
    copy from it.
  - A hardware reference covering the EE, GS, DMAC, VIF/VU, IPU, IOP, SIF and BIOS.
- **Rust PS2 emulators:** nothing mature exists, only toy projects.

## Static recompilation and native-port precedents

- **PS2Recomp** ✔ ([ran-j/PS2Recomp](https://github.com/ran-j/PS2Recomp))
  - Licence: GPL-3.0 ✔. About 3.4k stars ✔.
  - It translates R5900 code into literal C++.
  - The runtime includes VU1 and VIF interpreters, a software GS and an R3000 IOP
    interpreter.
  - Its README says "Performance is very bad for VU and GS". No game is publicly confirmed
    playable.
- **ico-recomp** (nathanialf/ico-recomp)
  - Licence: **MIT**. Archived on 2026-10-07.
  - **Rust** crates: `r5900-decode`, `vu-decode`, `ee-emit`, `vu-emit`, `ee-interp`,
    `vu-interp`, `ingest` and `recomp-cli`. The generated C is gitignored and tied to the
    input disc by SHA-1.
  - Its 5 VU1 programs are statically recompiled.
  - The ICO PAL disc boots, renders and plays with sound.
  - **We can reuse these crates.**
- **ps2-web-recomp** (snuri00)
  - Licence: MIT.
  - It turns EE code into WebAssembly and compiles VU1 programs ahead of time to SIMD C++.
  - It emulates the GS at a low level in WebGPU compute.
- **N64Recomp** (MIT) and Zelda64Recomp; **XenonRecomp** (MIT) and Unleashed Recompiled
  - Both use the same legal model: building needs the user's own game files to generate
    code, and the repo contains no game code.
  - Releases don't contain game assets, and the game data is supplied at runtime.
- **OpenGOAL** ([open-goal/jak-project](https://github.com/open-goal/jak-project)): licence
  **ISC**. The closest precedent overall.
  - **Extraction:** an extractor and decompiler run on the user's ISO and convert the data
    to PC formats. Hand-written assembly goes through Mips2C.
  - **Rendering:**
    - The DMA chain is intercepted at sync points and split into buckets, each handled by a
      native C++ renderer (tfrag, tie, shrub, merc, generic, sky, …).
    - It does not emulate the GS.
  - **Sound:** **989snd is reimplemented in C++ (`game/sound/989snd`)**. This is our port
    source for audio.
    - **Reused (2026-10-23):** `crates/rac_audio` ports its sound-effect half to Rust: the
      SFX block handler and its grains (`sfxblock`, `blocksound_handler`), the SPU voice
      with its ADSR envelope, Gaussian interpolation and ADPCM (`spu`, `adsr`), the volume
      and pitch helpers, and the pitch, pan and interpolation tables. Each file keeps the
      OpenGOAL Team's and Ziemas's ISC notice. The bank reader in `rac_formats::sound` is
      our own, after the same layout. Music (MIDI) and streams aren't ported.
  - **Frame rate:** it generalises frame-rate scaling (`time-adjust-ratio`).
  - Jak 1 was released in 2022. Jak 3 entered beta on 2026-04-01.
- **Dark Cloud (Chronicle)**: a complete decompilation plus a native SDL3/Vulkan port. It
  runs a fixed 60 Hz logic tick and interpolates rendering.

## Tooling

| Tool | Licence | Notes |
|---|---|---|
| Ghidra 12.1 + [ghidra-emotionengine-reloaded](https://github.com/chaoticgd/ghidra-emotionengine-reloaded) v2.1.38 | Apache-2.0 | Supports MMI, VU0 macro mode and STABS, and can import PCSX2 savestates. No VU micro-mode support. |
| CCC (chaoticgd/ccc) | MIT | Parses STABS/`.mdebug` symbol tables. PCSX2 includes it. |
| rabbitizer | MIT | MIPS disassembler with a pure-Rust 2.0 alpha. Decodes the R5900, **including MMI and VU0 macro** instructions, but not VU micro mode. |
| splat, spimdisasm, objdiff, decomp.me | MIT / Apache | Standard decompilation tooling. decomp.me has SN EE GCC 2.95.3 v1.14 and v1.36. |
| m2c | GPL-3.0 | MIPS-to-C decompiler with a `mipsee` target. |
| Cranelift 0.136 | Apache-2.0 with LLVM exception | `cranelift-jit` and `cranelift-object` (for compiling ahead of time). The gecko GameCube/Wii emulator (GPL) is a precedent for using it this way. |
| `ps2-memcard` / `ps2mc` crates | various | Read PS2 memory-card images, for importing PCSX2 saves. |
| `objdiff-core` | MIT/Apache | Function diffing, for differential testing. |
| `ggrs` 0.13 | MIT/Apache | GGPO-style peer-to-peer netcode over UDP. Supports rollback, and lockstep with prediction turned off. It doesn't depend on Bevy. Our co-op's rollback, driven by `rac_net` (PLAN §4.2). |
| `bevy_ggrs` 0.22, `lightyear` 0.30, `bevy_replicon` 0.44 | MIT/Apache | Bevy networking crates, all still on Bevy 0.19 as of 2026-10-11. |
| [sm64coopdx](https://github.com/coop-deluxe/sm64coopdx) | None at its root, and built on the SM64 decompilation: **reference only** | Online co-op for up to 16 players in *Super Mario 64*'s PC port. Read 2026-11-26 for its design, which `rac_sync` follows in its own code (PLAN §5, 2026-11-26): each player sends its whole Mario state every frame with its stick and buttons (`packet_player.c`); each object is simulated by the player nearest it in the area, ownership moving as players move (`sync_object.c`); one-off events go as reliable, ordered packets; over plain sockets the host relays every guest's packets to the others (`requireServerBroadcast`), while its CoopNet mode meets peers through the developers' lobby server; a hit from a remote player is checked against the local Mario of one ping ago (`lag_compensation.c`); packets go only to players in the same level and area. |
| `igd-next` 0.18 | MIT | UPnP port mapping, so direct-IP hosts can open a port automatically (PLAN D8). Used by `rac_link::upnp`, with its blocking client, which brings `attohttpc` (MPL-2.0, which GPLv3 can absorb). |
| `socket2` 0.6 | MIT/Apache | Opens co-op's IPv6 socket for IPv6 alone, which std can't set before binding, so it leaves the IPv4 port to its own socket (PLAN D8). Used by `rac_link::link`. PCP and NAT-PMP (`rac_link::pcp`) are our own, from RFC 6887 and RFC 6886. |

## Reuse summary for this repo

| Reuse, keeping its notices | Reference only (read, never copy) | Never commit |
|---|---|---|
| ReRAC (ISC), OpenGOAL (ISC), Play! (BSD-2), ico-recomp crates (MIT), libdl and libuya (MIT), Pipe (MIT), rabbitizer (MIT), CCC (MIT), pine-ipc (MIT), Cranelift (Apache), ggrs (MIT/Apache), igd-next (MIT), PS2SDK (AFL-2.0), rac-modding-resources (CC0); Wrench, Replanetizer, PCSX2, DobieStation, PS2Recomp, m2c, and the tooling of OpenRAC, rac1-decomp and Lombyte (all GPL-3.0), rac-rs's engine and shaders (GPL-3.0-or-later, without its DLSS bridge), paraLLEl-GS (LGPL) | ps2tek, RCMemory and sm64coopdx (no licence), any GPL-2.0-only code, Sony's manuals | Decompiled game code (whatever its label, so the decompiled sources of rac1-decomp, Lombyte and OpenRAC's decompilations, and rac-rs's rewrites of the game's functions, its `hs_hands` included), game data or anything extracted from it, Sony SDK code or NDA material |

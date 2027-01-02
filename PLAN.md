# Open Ratchet & Clank Engine: project plan

The source of truth for **scope, decisions, status and next steps**.

- [README.md](README.md) summarises the goals (section 1) for visitors; keep it in step.
- Working rules and commands: [CLAUDE.md](CLAUDE.md).
- Findings, each labelled with how it was verified, are in [docs/research/](docs/research/):
  - [hero-controller.md](docs/research/hero-controller.md): how Ratchet moves (RE.3).
  - [camera.md](docs/research/camera.md): how the camera follows him (RE.4).
  - [weapons.md](docs/research/weapons.md): his weapons, their table, levels and mods (RE.7).
  - [effects.md](docs/research/effects.md): particles, effect textures, beams, lights
    and the guns' effects (P3.18).
  - [coop.md](docs/research/coop.md): Deadlocked's two-player campaign (RE.10).
  - [enemies.md](docs/research/enemies.md): UYA's enemies, class by class (RE.11).
  - [moby-format.md](docs/research/moby-format.md): moby skeletons, animation and meshes
    (P3.7).
  - [gameplay-format.md](docs/research/gameplay-format.md): levels' gameplay files (P3.10).
  - [disc-layout.md](docs/research/disc-layout.md): the discs, their TOCs and level data.
  - [engine-notes.md](docs/research/engine-notes.md): the engine.
  - [prior-art.md](docs/research/prior-art.md): other projects, tools and their licences.
- How the kit's co-op works, and the rules simulation code follows for it:
  [docs/netcode.md](docs/netcode.md).
- The reverse-engineering setup, and the catalogue of savestates, recordings and traces:
  [docs/re-setup.md](docs/re-setup.md).

Task IDs (`P1.5`, `RE.3`) are stable; use them in commits. Markers: `[x]` done, `[~]` started,
`[ ]` not started. An `In progress (<date>)` sub-bullet means a session is working on the
task now; notes on problems met stay with their task (CLAUDE.md, "Mark your work in
PLAN.md").

---

## 0. Status

The project is a **character controller for UYA and Deadlocked**, in Rust, as Bevy
plugins for game mash-ups, with a demo app around it.

- **The hero** (P1.5) is UYA's controller with what DL does better (P1.20, D7), its
  numbers UYA's or DL's by the disc loaded. He has the follow, lock-strafe and
  first-person cameras, lock-on, the free look's aim assist and the blends between them
  (P1.7), melee for both games (P1.8), and UYA's Hypershot, swinging from and pulled to
  its targets and powering Dynamo platforms, with its models from the disc (P1.23), and
  the Gravity Boots, walking magnetic floors whichever way they face, the camera turning
  with him, the Refractor, catching beams and sending them on, and the Hydro-Pack on his
  back in the water (P1.24).
- **The guns** (P1.9): all twenty of UYA's at every level, with mods, aim assist and the
  quick-select ring, and four of DL's ten (`--guns dl`); UYA's pickups, crates, vendor
  and bolt bank (P1.10), the vendor's screen as UYA's, with its frame, words, fonts,
  pictures and icons from the disc (P3.19); a HUD on UYA's timings with the crosshairs, lock-on reticle and
  Flux scope (P1.12). Their effects and sounds are placeholders made in code, or the
  game's own with a UYA disc (P1.13, P3.13, P3.18).
- **The rig** (P1.17) has UYA's hero's skeleton. He wears the open blocky model or, from
  the user's discs, 15 UYA suits, 21 UYA multiplayer skins or 17 DL skins, and plays
  Ratchet's real animations with a UYA disc.
- **Co-op** (P1.18, P1.21): by IP or join code, by the host's choice of model:
  rollback through `ggrs` for two, or state sync after sm64coopdx's (`rac_sync`) for two
  to eight, each player in colours of their own, joining a game under way; each checked
  headless on the whole demo.
- **The demo app:** menus with every control rebindable (P1.3, P1.12), a greybox level
  (P1.4) with an arena of enemies (P1.11), and input recording and replay. CI passes on
  Windows and Linux; `release.yml` builds packages, none published yet (P7.1, P7.2).
- **Reverse engineering:** the hero's movement (RE.3) and camera (RE.4) are read in UYA's
  and DL's code and checked against traces; UYA's weapons are read (RE.7) and DL's begun;
  DL's two-player campaign is read (RE.10).

**Next actions, in order:**
1. P1.18's next step, the owner's: co-op on two machines, over a LAN and then the
   internet by join code, with the router's port mapping (D8). Nothing else is left in
   it.
2. P1.21, co-op for up to eight: the owner's run of a state-sync game on two machines,
   then what is left of syncing the demo (things spawned during play, hits on another
   peer's things).
3. P1.20, the UYA controller: RE.6's next step, a UYA take of the air entries (flips
   from a jump, the long jump from a run jump, the glide) replayed through the kit.
4. P1.9's review lists how far UYA's guns are from the game and the next to fix (the
   agents' arms' pitch while walking). P1.10 has what is left in its task.
5. P1.16, the kit in an unrelated Bevy app: the sandbox example, the dependency check in
   CI and the public API's documentation. Then DL's other six guns (P1.9).
6. UYA's enemies: their code read class by class (RE.11), each one built in the demo with
   its own AI (P1.22), and their models, shots and animations imported from the disc
   (P3.20). Veldin's are done, its allied rangers among them, Florana's thrower, stinger,
   plant and boss, the Aquatos sewers' five (crawlers, lurker, dropper), the Crash
   Site's heavy (0x1C08), sparker (0x1BDC) and trooper (0x1625, on foot and flying),
   Marcadia's bruiser (0x16E5), Koros's drone (0x16CA), Obani Gemini's flying sparker
   (0x1B6C) and arcer (0x1BF6), Metropolis's marauder (0x1B39), Koros's strider (0x1699),
   and Qwark's Hideout's gnome (0x1C13) and hover guard (0x1AB8). Next, the most placed of
   what `enemies.md`'s "What is left to read" lists: 0x1A85 on Annihilation Nation (level 7).
7. At lower priority: RE.3's moves read in code but untraced (lock-on first), the rest of
   RE.2, and the disc layer's P2.3 and P2.4.

---

## 1. Goals

| ID | Goal | Done when |
|---|---|---|
| **G1** | **A character controller for UYA and Deadlocked** in Rust: the hero's moves, camera, melee and guns, as UYA's hero controller with what DL does better, its numbers those of the game on the disc loaded (D7), as Bevy plugins that other projects and game mash-ups can reuse. It runs on a placeholder rig built from primitive shapes, with a standalone demo level. With the user's own UYA or DL disc, the demo wears Ratchet's real models and animations and plays the guns' own sounds and effects, read at start-up. | The demo is playable for 5–10 minutes on Windows and Linux with no game data. The kit crates work in an unrelated Bevy app (P1.16) and depend on no disc crate. Each move's measured movement matches the game it is taken from within agreed tolerances (RE.6). |
| **G3** | Controller and keyboard+mouse support, with **key remapping**. | Every action can be remapped and the bindings persist. Gamepad and KB+M both work in menus and gameplay. |
| **G4** | **Direct-IP online co-op** in the kit, for two to eight players (the host's setting), by rollback or by state sync (§5, 2026-11-26). | Two PCs connect by IP or join code and play the demo together (P1.18), and up to eight do (P1.21). |

**Non-goals:**
- Running or remastering the original games; R&C1 and Going Commando.
- Competitive online multiplayer, matchmaking or hosted servers. Co-op connects the
  players directly, with no servers of our own (D8).
- Shipping any game data.
- macOS, mobile or web. They aren't ruled out, just not targeted.

## 2. Ground rules

CLAUDE.md has them ("Legal rules", "Workspace conventions"): no game data in the repo, so
what the demo takes from a disc is read at start-up and never stored (§5, 2026-10-13);
GPL-3.0-or-later; a deterministic 60 Hz simulation; and a hero kit that never depends on
the disc crates.

## 3. What we know (summary)

The details and evidence are in `docs/research/`.

- **Discs:** UYA NTSC-U (SCUS-97353) and DL NTSC-U (SCUS-97465) are the references. R&C3
  PAL (SCES-52456) and Gladiator PAL (SCES-53285) are their PAL builds, which the app reads
  wherever their data is the same (P2.10). The data is reached through each game's table
  of contents at LBA 1001 and compressed with Insomniac's "WAD" LZ codec
  (`disc-layout.md`).
- **Engine:** C++, built with SN ProDG GCC 2.95.3. A resident core is joined by a code
  overlay per level that holds nearly the whole game program, the hero's included, so his
  code is read from savestates taken in a level (`docs/re-setup.md`).
- **Hero movement:** UYA and DL tune the hero in per-second units at 60 Hz, and each PAL
  release is a conversion that keeps real-time behaviour (RE.8). The two games share
  their movement code and differ in a handful of values and rules (`hero-controller.md`,
  "Differences between the games").
- **Prior art** (`prior-art.md`): Horizon's `libuya` and `libdl` (MIT) for the hero's
  structs, constants and names; Wrench (GPL) for the formats; OpenGOAL (ISC), whose
  989snd sound effects `rac_audio` ports; `ggrs` (MIT/Apache) for netcode; ReRAC (ISC)
  for the moby mesh.

## 4. Architecture

### 4.1 Crates

All crates live in `crates/`. Libraries are prefixed `rac_*`; the binary is `openrac`.

```
The hero kit: ISO-free, reusable in any Bevy app; never depends on the disc crates
  rac_sim      fixed 60 Hz clock, system order, render interpolation, seeded RNG,
               rollback snapshots
  rac_input    actions, bindings, remapping, per-tick input snapshots (G3)
  rac_hero     kinematic controller, its movement profile, camera, melee
  rac_rig      the hero's skeleton, the models it wears, procedural poses and clips
  rac_combat   health and damage, weapons, projectiles, pickups, quick-select, vendor
  rac_link     co-op connections for either model: UDP link, handshake, join codes,
               STUN and hole punching, port mapping (G4, D8)
  rac_net      rollback sessions over ggrs, desync checks (G4)
  rac_sync     state-sync sessions: owners send state, the host relays (G4)
  rac_demo     greybox demo level, demo enemies, HUD, the guns' effects and sounds

Disc imports: read the user's disc at start-up                                (no Bevy)
  rac_iso      ISO9660, disc identification, sector reads
  rac_formats  WAD codec, packed ELFs, level cores, mobys, textures, sound banks,
               gameplay files
  rac_audio    989snd sound effects, ported from OpenGOAL
  rac_tool     the CLI `openrac-tool`, for reverse engineering and checks

App
  openrac      the demo: menus, settings, co-op sessions, and what it reads from a disc,
               handed to the kit as kit types (§5, 2026-10-13)
```

Reverse-engineering tools that never ship live in `tools/` (`pine-probe`, `ghidra/`).

### 4.2 Co-op and networking

- **Topology:** a host and its guests, two to eight players in all, and no servers of our
  own (D8). One hosts on a UDP port and the others join by `IP:port` or join code. The
  host's router is asked to forward the port (PCP, NAT-PMP or UPnP IGD); where it won't,
  the players swap join codes holding each peer's public addresses, learned from public
  STUN servers, and punch through their NATs. All of this is `rac_link`'s, whichever
  model runs the session.
- **Models** (§5, 2026-11-26), on the same connection:
  - **Rollback** (`rac_net`): like GGPO, every peer simulates everything
    deterministically and only inputs cross the network, with rollback through `ggrs`
    (§5, 2026-11-04). Exact, but each peer waits on the slowest; two players so far.
  - **State sync** (`rac_sync`): like sm64coopdx, each thing belongs to one peer (its
    player's, the host's, or the nearest player's), which sends its state with its
    player's input; the others take it. The host relays between guests, so only it must
    be reachable. No input delay, no stalls and joining mid-game, but peers agree only
    as closely as the latest update.
  - How each works, and the rules simulation code follows for them: `docs/netcode.md`.
- **Safety nets:** a handshake checks the build and the rules (movement profile, guns, gun
  level); per-tick state checksums detect desyncs.
- **Mechanics:** the demo's co-op is two heroes in one world. DL's own co-op rules (shared
  bolts and XP, respawn by the partner, the tether, the team moves) are read (RE.10) but
  not in the kit.

## 5. Decisions

### Open, needing the owner

- **Effects' colours** (P1.9): the kit adds them in linear light, the PS2 in gamma, so a
  layer at alpha a is about 1/a^1.2 too bright over black (6.7× for the Hydra's glows) and
  too pale over a bright floor. Matching it means adding effects in gamma space
  (`effects.md`, "Importing them", "Colours").
- **The Tempest's bolts** (P1.9): at V5 the game's bolt code misses the Tempest's class
  (0x1B4F), so its bolts strike with the Shield Charger's damage (`weapons.md`, "At V5 the
  class test misses"). The kit keeps half the gun's; whether to copy the quirk is open.
- **Whether the guns follow D7** (P1.9): one arsenal holding both games' guns, or each
  game's guns kept apart as now (`--guns dl`; §5, 2026-10-31).

### Made

| Date | Decision |
|---|---|
| 2026-10-11 | Pipelines compile **synchronously** (`RenderPlugin::synchronous_pipeline_compilation`). Bevy's parallel compilation crashed 8 runs of 8 on NVIDIA driver 595.91.07 / RTX 4070 SUPER; synchronous gave 18 clean runs of 18. Revisit under P1.15. |
| 2026-10-11 | Savestates and traces come from **private headless PCSX2 instances** (`boot.sh`, `replay.sh`, `warp.sh`) with copies of the owner's memory cards and settings, never from the owner's live instance. Their memory may be written (`pine-probe poke`, the level-change request) to grant an item or reach a level; the catalogue in `docs/re-setup.md` records it. |
| 2026-10-12 | The kit's movement is in **per-second units with the NTSC-U values, simulated at 60 Hz** (RE.8: NTSC-U is the native tuning, PAL a conversion). |
| 2026-10-12 | The kit crate **`rac_sim`** holds the 60 Hz clock, the `SimSet` order, `SimTick`, interpolated `SimTransform` and `SimRng` (PCG32). The workspace turns Bevy's default features off so kit crates ask only for what they use; `openrac` turns them back on. |
| 2026-10-12 | Settings are **TOML** (`settings.toml` in the platform config directory). `PlayerInput` is a fixed encoding (the move stick in PS2 counts, the look in binary-angle units, held and pressed bits), 12 bytes since the look stick joined it (2026-10-17); input recordings are `.orin` files of them. |
| 2026-10-12 | Hero collision uses **`parry3d` 0.31** behind the kit's own `CollisionWorld`. The hero's origin is at his feet; his capsule is libdl's (radius 0.45, sphere centres 0.7/0.5 and 1.05), floating over a ground probe. |
| 2026-10-12 | `rac_input` maps pad sticks from **circle to square**, and keys send full counts on both axes: the games expect a PS2 stick's square range. |
| 2026-10-12 | Hero surfaces carry a **`Material`** (solid, wall-jump, no-grab, hazard, deadly) after the games' collision materials. Health is a `Health` component beside the controller, which only reports hazard contact and whether a hit is fatal. |
| 2026-10-12 | Rules the games time by **animation frame** assume one animation frame per tick until a trace says otherwise. Presses are **buffered** as in the games: each counts once, within its move's window. |
| 2026-10-12 | **Moves the games grant as items** (charge boots, heli-pack and thruster-pack moves, glide, grind boots, gadgets) are per-hero ability flags, which each game sets from its own items and saves. The demo turns every flag on. |
| 2026-10-13 | **The open model** is a blocky, flat-shaded gold Ratchet with Clank and the wrench, made in code with UYA's hero as the visual reference: an acceptable placeholder for the public repository. It lives in the kit crate **`rac_rig`**, so `rac_hero` stays free of rendering, and follows UYA's joint layout so animations from the user's disc can drive it. |
| 2026-10-13 | **Game data reaches the kit only at run time, through kit types.** `openrac` reads the user's disc at start-up and hands `rac_rig` clips and models on the rig's joints. The kit never reads a disc, and nothing read is stored. The disc folder is `source/` by default (`--discs`). |
| 2026-10-13 | **The hero's model is selectable:** the open model or one imported from the user's discs. Every model wears the rig's skeleton. An import is offered only when its bones line up: each rig joint has a source joint descending from the rig parent's, and the other source joints fold into their nearest such ancestor. Clips carry offsets from the source's rest pose, so each model keeps its proportions. Joints whose frame matters follow UYA's convention (`model::wrench_points`). Chosen in the menus (saved in `settings.toml`) or with `--model`. |
| 2026-10-13 | **parry3d's `enhanced-determinism` stays off.** It turns on glam's `scalar-math`, which drops `Vec4`'s 16-byte alignment that Bevy's GPU mesh buffers rely on (the app quit on a wgpu validation error). `rac_hero` depends on `glamx` for its `libm` feature, so parry's scalar maths still avoid each platform's C library; `openrac` asserts the alignment at compile time. Determinism relies on building x86-64 without FMA. |
| 2026-10-15 | **D8:** Connectivity goes as far as it can without servers of our own: direct IP; automatic port mapping (UPnP IGD via `igd-next`, NAT-PMP, PCP); IPv6 where both peers have it; and UDP hole punching, with each peer's public address (learned from public STUN servers) carried in join codes the two players swap themselves. No master, rendezvous or relay servers. Two peers both behind symmetric NATs may still need a forwarded port. |
| 2026-10-15 | **The rig's skeleton is UYA's hero's whole skeleton** (111 joints in his order, then Clank's and the wrench's), so clips drive the face and fingers joint for joint. Poses carry a scale per joint, which its children take on as in the games; a model bound to joints turned at rest says so (`ModelData::turns`). A rig joint a source skeleton lacks may sit between two it has. Which clip plays, and how fast, follows the game's own rules (`rac_rig/src/play.rs`); a game hands the rig its rules for fidgets with its clips. |
| 2026-10-15 | **The repository is GPL-3.0-or-later, replacing MIT**, the hero kit included, so projects reusing the kit must be GPL-compatible. Code under licences GPLv3 can absorb (permissive, GPL-3.0, GPL-2.0-or-later, LGPL) may be reused with its notices kept and listed in `prior-art.md`; GPL-2.0-only and unlicensed code stay reference only, and decompiled game code is never committed. GPLv2 was ruled out because several dependencies (parry3d, winit, cpal) are Apache-2.0 only. Copies of the MIT commits that were already pushed stay MIT. |
| 2026-10-15 | **Lock-on is gamepad only:** with a mouse the player aims. `rac_input` ignores keyboard and mouse bindings for `Action::LockOn`; its default is UYA's, both triggers together. |
| 2026-10-17 | **The look stick reaches the simulation as stick counts** (`PlayerInput::look_stick`; `.orin` version 2, version 1 files still load), so each camera applies its game's own response: the follow camera's linear turn and springing tilt, the free look's squared (UYA) or linear (DL) speeds and quick turn. The mouse stays a direct turn in every camera, and the follow camera keeps the tilt the mouse sets. The camera setting (third person, lock-strafe, first person) is a player option on `FollowCamera` whose default is the movement profile's. |
| 2026-10-20 | **What the games carry on the hero as mobys of their own are attachments** (UYA's Clank and heli-pack): a model part on a skeleton of its own, riding a rig joint with its place and turn but not its scale, as the games normalise the joint before placing a moby. Their clips hold each joint's whole transform, and the game hands the rig its rules for choosing them (`BackAnimations`), as for fidgets. The open model keeps its own Clank on the rig's Clank joints. |
| 2026-10-22 | **The free look's aim assist is the stick's**, as lock-on is the gamepad's (2026-10-15): once the mouse turns the view the assist stops until the stick turns it again. **The quick-select ring plays as UYA's with QUICK SELECT PAUSE off**: it opens over the running world and holds the hero's input after 15 ticks, so co-op stays in step. |
| 2026-10-23 | **The guns' sounds and effects go by the game's numbers, with placeholders made in code.** The kit cues sounds from `GunEvent`s and `Arsenal::sustain` and draws effects from recipes naming the game's effect textures and particle types; its placeholders are synthesized and painted at start-up, so no audio or art ships. With the user's disc the app claims the cues it plays (`SoundClaims`) and puts the disc's textures and shot models in place of the placeholders. **Sound is mixed by the game, not by Bevy's spatial audio** (which fades with the square of each ear's distance): the kit and the app each render a stereo stream (`rac_demo::sfx::SoundStream`) with UYA's falloff from the camera and pan round it; the disc's sounds play through `rac_audio`. |
| 2026-10-31 | **Help messages are named by the kit and worded by the app**: the kit asks for one by a key (`rac_combat::pickups::Help`) when the game would, once a world, and the HUD shows it on the game's timing. The demo words them itself; the game's own texts may take their place from the user's disc later, as its sounds and textures do. |
| 2026-10-31 | **A gun's muzzle comes from numbers, not from the rig's pose.** The game follows the posed hand, but the kit's rig runs per frame (`Update`), differs with or without a disc, and isn't part of the deterministic simulation rollback needs, so the simulation doesn't read it. The weapons file carries where the hand is by what he is doing (`Hands`, measured from the game) and each gun's point, within about 0.1 u of the game's standing and 0.3 u walking (`weapons.md`, "The muzzle"). |
| 2026-10-31 | **DL's guns are chosen on their own, by `--guns dl`, while only some are in.** DL's numbers keep UYA's twenty guns, so a movement test doesn't lose them; how the guns are chosen once all ten are in and have looks is open (§5, Open). |
| 2026-11-01 | **The demo keeps Bevy's default tonemapper.** The PS2 has no tone curve and clamps each channel, while Bevy's default pales saturated colours (V5's violet ring shows periwinkle). Comparisons with the game use `--plain-colours`: `ReinhardLuminance`, which keeps the violet and the floor, and a sandy floor. `None` is the game's colours but blows out the demo's floor, as the kit's lights aren't calibrated for it (`effects.md`, "The Quantum Whip's cutting wave"). |
| 2026-11-03 | **The effects' lights are drawn as the game's, not with Bevy's lights.** Each is a sphere that multiplies what the depth prepass shows within its radius by 1 + colour × (1 − distance / radius), as the game's code (0x4A3D80) and footage show, so the demo's 3D cameras get a depth prepass. Bevy's point lights fall off as 1/d² and lit only a spot by the gun (`effects.md`, "How the lights fall off"). |
| 2026-11-03 | **Rebinding swaps.** A binding put in a slot is taken from any other control read in the same place (play or menus; Space can jump and choose), which gets the slot's old binding instead, or loses it if the slot was empty. Pause and the menu actions keep a binding on each kind of device, and each movement key its key, so the player can't lock themselves out; such a change is refused. Esc always calls off listening, so it can't be bound once taken off Pause and Back (Reset gives it back). |
| 2026-11-03 | **The display settings:** one size for the HUD and the menus (Bevy's `UiScale`; the sights keep to the view, as the game sizes them by the screen); a graphics API chosen in the menus is used from the next start only if the machine has a GPU for it (a software adapter doesn't count), or else wgpu chooses, so a wrong choice can't stop the game starting; key names are learned from what the keys type and saved. |
| 2026-11-03 | **Release packages are built on GitHub from a `v*` tag into a draft release**, which the owner checks and publishes (`release.yml`, P7.1). Windows links the C runtime in and, in release builds, opens no console window; Linux builds on the oldest supported Ubuntu runner, for the oldest glibc. **CI caches with `Swatinem/rust-cache`, not `cargo-chef`**, which only helps Docker builds. |
| 2026-11-04 | **Rollback is the kit's own, over `ggrs` without `bevy_ggrs`** (which lags Bevy). A session swaps Bevy's `FixedMainScheduleOrder` for a driver that runs the usual tick schedules when `ggrs` asks, so no system moves. Snapshots clone the components and resources each kit plugin registers, for entities with a `SimId`, numbered in spawn order so it is the same on every peer; simulation code sorts by `SimId`, never `Entity`. The simulation removes entities with `retire()`, which in a session disables them so a rollback brings them back under the same `Entity`. Simulation messages are read with `SimMessageReader`, whose unread messages are part of the snapshot. The tick runs on the single-threaded executor, so systems with no order between them run in the same order on every peer. Presentation on the tick (effects, shot models) skips resimulated ticks and stays out of snapshots (`docs/netcode.md`). |
| 2026-11-26 | **Co-op takes two to four players, the host's setting, by either of two models on one connection.** `rac_link` holds what both need (the link, its channels, the handshake, join codes, STUN, port mapping); `rac_net` runs rollback over it, and `rac_sync` state sync after sm64coopdx: each thing with an `Authority` belongs to one peer (its player's, the host's, or the nearest player's), which sends its synced components with its player's input every tick; the others replace theirs with them, and keep simulating everything between updates, so simulation code needn't change for it. Guests send to the host, which relays to the others. Eight is `rac_input::MAX_PLAYERS`, for state sync, at the owner's asking the same day (it was four); rollback, two so far, is planned to four at most, as beyond that it stalls too often. Each player has colours of their own (`RigLook::for_player`: gold, silver, red, blue, green, purple, teal, pink), and players 5 to 8 start in a row behind 1 to 4. |
| 2026-11-26 | **The co-op model and the number of players are the host's settings** (P1.21): the Co-op page's "Co-op by" (rollback or state sync) and "Players" (2 to 4; rollback takes two until it relays), saved in `settings.toml` (`[coop]`) and overridden by `--coop` and `--players`. Guests take the host's model from its welcome, whatever their own settings say. Rollback stays the default. |
| 2026-11-04 | **Co-op in the demo:** the host is player 1, the guest player 2; they must run the same build with the same movement profile, guns and gun level (a digest in the handshake), and each keeps their own camera setting, sent in the handshake. During a session the pause menu doesn't stop the game and sends neutral input, and Camera can't change. A peer that leaves is dropped and the other plays on alone. UDP port 26450 by default. |
| 2026-11-30 | **D7: one hero controller, UYA's, with what DL does better; its numbers follow the disc.** The controller has one set of rules: UYA's, with DL's where they play better (chained rails ride on into the next rail). Every move DL has, UYA has too. No setting or profile turns a move on or off: the level and the hero's items do (the wall jump on walls marked `Material::WallJump`, zip lines and rails where the level has them, the 2026-10-12 ability flags). The profile is numbers only (jump heights, speeds, timings, the camera's), each commented with its game and address, one RON file per game, chosen by the disc given: DL's with a DL or Gladiator disc alone, otherwise UYA's. A project reusing the kit passes its own. Where DL's code differs from UYA's: a bug is left out and a move DL lacks is put in (the hero is UYA's); a choice is an option, a profile field holding UYA's whichever disc's numbers are played (`HeroProfile::with_options_of`), which a project can flip. The camera setting is the player's option. |
| 2026-11-27 | **One vendor, UYA's.** The kit has UYA's vendor (P1.10, P3.19) and no other; DL's vendor isn't read or built. |
| 2026-11-28 | **State sync: a thing retired on any peer is retired on every peer**, not only on its owner's word (P1.21; `netcode.md`, "State sync"). The peer of the player who broke a crate sees the break most surely, as their hero and shots are exact there; waiting for the owner would leave the crate standing wherever the owner's copy of the shot missed. Receivers wait 20 ticks first, so their own simulation's break, with its blast and pickups, usually comes before. |
| 2026-12-09 | **RE.6 doesn't replay Deadlocked's move takes.** The feel tests replay UYA's; DL's traces stay unreplayed, and DL's numbers keep the checks they have (`deadlocked.rs`). |

## 6. Roadmap

The reverse-engineering track (RE) runs alongside the kit's work.

### Phase 0: Foundations

- [x] **P0.1–P0.13** The toolchain, workspace and app (`--exit-after-frames`, the `dev`
  feature); the ignores for `source/` and `cache/`; the first look at the discs; prior
  art; the NVIDIA workaround (§5); CI on Linux and Windows (P0.7); the discs'
  hashes against redump.org; `CONTRIBUTING.md`; the data-hygiene guard (P0.12:
  `tools/check-data-hygiene.sh`, its CI job and `.githooks/pre-commit`); and the relicence
  to GPL-3.0-or-later (P0.13).
  - Uncached, a CI run takes 21 minutes on Linux and 36 on Windows, nearly all of it
    compiling the test binaries. Optional, not done: a Linux smoke run under `xvfb-run`
    with lavapipe (`openrac --exit-after-frames 60`).

### Track RE: Reverse engineering

**Order:** UYA NTSC-U and DL NTSC-U, then their PAL builds where the app reads them.

- [x] **RE.1** Tools and setup (`docs/re-setup.md`): PCSX2 2.8 with PINE, Ghidra 12.1 with
  ghidra-emotionengine-reloaded, and `tools/ghidra/` to import and analyse a savestate,
  decompile chosen functions into `cache/`, and apply `symbols.toml`.
- [~] **RE.2** Machine-readable knowledge base (`re/README.md`):
  - Done: `re/<serial>/hero.toml` (the hero struct, verified fields and a frame counter,
    read by `pine-probe`) and `symbols.toml` (each symbol with a confidence and source,
    checked by `pine-probe`'s tests) for UYA NTSC-U, R&C3 PAL, DL NTSC-U and Gladiator
    PAL. Seeded from libdl (MIT, attributed): DL NTSC-U's resident library functions and
    globals (100 symbols), and the library functions found by matching code in the other
    three (37, 37 and 53; method in `engine-notes.md`, "Code layout and overlays").
  - libuya's addresses are for UYA's multiplayer program, which is linked differently
    from single player, so none could be copied.
  - To do: libuya's addresses, from a savestate in a local multiplayer map; a
    code-matching tool in `tools/` in place of the seeds' throwaway script, to map the PAL
    builds' level overlays and carry libuya's names into single player.
- [~] **RE.3** **Hero controller** (`hero-controller.md`; addresses in
  `re/<serial>/symbols.toml`). Feeds P1.5.
  - Read in code and checked against traces, in both games where both have it: the stick
    at part tilt, walking and the sharp-turn skid, every jump type with its entry rules,
    air control, the double jump, glide, the heli and long jumps, flips, the crouch and its
    turn, falling and the 0.43 u step limit, the wall jump, ledges and the shimmy, the
    slope limit, getting hit, dying, falling out of the level and the respawn, melee,
    swimming, zip lines, strafing, the animation each state plays, the
    moves that need items, and DL's differences from UYA ("Deadlocked's moves",
    "Deadlocked's ledges"). DL's smaller items are read too, so `dl.ron` has nothing left
    "not read in DL".
  - The charge boots are read in DL's code only. UYA has them too, given later in the
    game; the research took the missing charge state in Veldin's hero code to mean UYA
    had none, so `uya.ron` carries DL's numbers (`hero-controller.md`, "Charge boots").
    To do: read UYA's charge state from a savestate in a level after the boots are given.
  - Read in code only, not traced: grinding and the grind's jumps (no UYA level can be
    grinded, and a rail written into Veldin crashes PCSX2), lock-on (it needs a gun none of
    our savestates holds), wading, moving platforms, the walk's start and stop
    thresholds, changing strafe sides, and DL's hits, swimming, strafing and grinding
    (`hero-controller.md` has each).
  - DL's trace rows are read part way through the hero's update: the animation frame is a
    tick ahead of the state and motion, and the timer one behind what the transitions
    see; UYA's rows come after the whole update (`re-setup.md`, "Rows read mid-update";
    `hero-controller.md`, "Reading the traces").
  - Open: where DL's chained rails put him on the new rail (they keep the segment index;
    the kit starts at the new rail's start; "Deadlocked's grinding"); the grind's own step
    cap, which only DL's 28 u/s after a descent reaches; what sets a rail's gap for the
    aimed jump (presumably a level object none of our images has; "Jumping a gap").
  - Next step, at low priority: trace lock-on on UYA NTSC with a gun granted as
    `uyantsc-veldin-fire.sh` grants one, then the others as savestates with a rail,
    shallow water or a moving platform turn up.
- [x] **RE.4** **Camera** (`camera.md`). Feeds P1.7.
  - UYA NTSC: the follow camera with its height modes, obstacles and collision; lock-on's
    steering; the camera manager, level cameras, blends, camera volumes, the fixed-point,
    path and 0x11 cameras; the look, lock-strafe, first person and the strafing a gun
    forces; the right stick at part tilt. All read in code, and all but lock-on, the orbit
    blend and 0x11 checked against traces (`camera.md`, "Traces").
  - DL NTSC: the follow camera (UYA's, 6 u back, no push-back), lock-strafe and first
    person, read in code and traced, the stick at part tilt included.
  - Open, at low priority (`camera.md`, "Next steps" 6): a 1° unexplained in the follow
    camera's tilt, the vertical invert's default, the first-person gun placement, the
    camera-only collision groups, DL's aim assist and special follow branches, and the
    untraced vertical modes.
  - For captures: the camera blocks move with each level's build, so find them per level;
    captures slow the game and some samples come out torn, which simulations must skip;
    a take that writes the camera setting must also clear the free look's flag bit 0, as
    `hero_camera_set` does.
- [~] **RE.5** **`tools/pine-probe`**: per-frame capture driven by a layout, savestate
  and recording readers, CSV export, `replay.sh` (a recording on Xvfb), `boot.sh` (a
  disc with the keyboard as controller 1, driven by xdotool, its sticks part-tilted with
  `AXIS_SCALE`), `warp.sh` (any level), `peek`, `poke`, `load-state` and `save-state`.
  Extend it as moves need.
- [~] **RE.6** **Feel-matching harness:** `rac_hero/tests/feel.rs`, `moves.rs`,
  `strafe.rs` and `deadlocked.rs` check the controller against figures from our traces.
  - Done: `feel_trace.rs` replays UYA's three move takes (`uyantsc-veldin-moves-{1,2,3}`,
    their CSVs in `source/`) episode by episode on a flat floor and checks each move's
    apex and path, and its states frame for frame where the floor allows; the jumps,
    double jump, glide, heli jump, run jump, jump attack, combo, look and strafe flips
    match to 0.002 u and the frame, landings included (`hero-controller.md`, "Replaying
    the game's takes"). It found that a state's own update starts the frame after its
    entry (`HeroMotion::update_lag`), a landing the frame after touchdown
    (`HeroMotion::landing`), the jump attack's hold one tick longer, a jump landing with
    the stick behind him walking on from rest, and a jump landing only once its move
    reaches the ground (`motor::AIR_LANDING_REACH`). A jump finishes in its own state on
    the ground (`HeroState::Landed`: the landed count, the re-jump, 0x502C58's exits),
    its 11 frames there matching the takes, and the rig plays its landing through it.
    Letting go of the walk brakes until he faces the move angle (`stop_within_degrees`).
    Every episode on the flat now matches the game's states frame for frame.
  - Not done: the flips', the long jump's (from a run jump) and the glide's entries still
    update on their entry tick, with no take to check a change against; take 3 and the
    long jump leave the flat floor ("Replaying the game's takes", "What doesn't yet").
    DL's takes aren't replayed (§5, 2026-12-09).
  - Next step: a UYA take of the air entries on flat ground, scripted as
    `uyantsc-veldin-moves-{1,2,3}.sh` are (a flip pressed from a standing and a run jump
    while strafing, a crouch early in a run jump for the long jump, the glide held from
    a double jump), exported to CSV and added to `feel_trace.rs`'s `EXPECTED`; then each
    entry's first update moved to the tick after it (`HeroMotion::update_lag`) where the
    take shows it.
  - Parry's GJK lost precision against boxes hundreds of units across: at some sizes a
    landing sweep stopped 0.045 u inside the floor and the hero never landed.
    `ParryWorld` now cuts each box to the query's reach (`Body::near` in `collision.rs`).
- [~] **RE.7** **Weapons and combat** (`weapons.md`; addresses in
  `re/SCUS-97353/symbols.toml`). Feeds P1.8–P1.10.
  - Done for UYA NTSC-U, in code: the weapon table (0xF0-byte rows per item and level)
    with every gun's numbers, owning, ammo, levelling, XP and the Mega levels; the mods;
    switching and firing; aim assist; the damage queue; all twenty guns' firing and
    shots, their V5 variants included; the hero's side of firing and how he holds each
    gun; ammo pickups, crates, the vendor, the bolt bank, the quick-select ring and the
    HUD; the guns' aim indicators; and the effects engine the guns draw with
    (`effects.md`). The hero's side of firing is traced, its turn spring exact to 10⁻⁸
    ("Checked in traces").
  - The weapon table is static data in each level's overlay and moves per level, so its
    numbers come from savestate images.
  - Earlier readers mistook 0x4C46A8 for a sight test (it asks the table of who was sent
    at what) and read 0x40CCA0's −π/8 about his left axis as 90° to a side. Check other
    readings of those two functions when a gun looks wrong.
  - Open in UYA: what the damage-record flags mean, the rest of the agent's update, the
    Plasma Storm's arc, the Decimator's and Lava Gun's V5 (`weapons.md`, "Next steps" 2
    and 4); placed pickups' rounds, multiplayer's ring; projectiles in
    traces (spawned mobys a fixed layout can't follow); whether another build fills the
    acid entry the Nitro Launcher's blast (item 0x77) lacks.
  - DL, begun 2026-10-31 (`weapons.md`, "Deadlocked's guns"): the gadget table (0xB0-byte
    `GadgetDef`), its levels and the mods' numbers, and four guns' code. Not read: the
    other six guns.
  - Next step: DL's guns, in the order of `weapons.md`'s next steps 5; at lower priority,
    the rest of the hero's side of firing in traces (next steps 1).
- [x] **RE.8** **Timing across regions** (`hero-controller.md`, "Frames and regions"):
  answered for UYA and DL from both regions' code and checked with NTSC traces. Constants
  are per second, tuned at 60 Hz; R&C3 PAL folds them with 1/50, Gladiator scales them at
  run time, and frame counts are cut to about 5/6.
- [x] **RE.10** **Gladiator's co-op mechanics** (`coop.md`; names in
  `re/SCUS-97465/symbols.toml` and `re/SCES-53285/symbols.toml`): read in DL NTSC-U's code
  and checked in play on DreadZone Station's and Catacrom Four's co-op builds; Gladiator
  PAL is the same code with 50 Hz frame counts. Who player 2 is; what the players share
  (bolts, XP, maximum health, one gadget box); death and the 6 s respawn by the partner,
  with no revive and a restart when both are dead; ammo pickups at ×2.4; kills' XP; the
  split screen; the team moves (L3: ×4 damage; R3: a shield only for show in co-op); and
  the tether (class 0x247B: over 40 u apart for 10 s kills both). Only minor values are
  unread (`coop.md`, "Not read yet / next steps"), none needed unless the kit takes up
  DL's co-op rules (section 4.2).
  - A co-op savestate won't leave its pause menu while port 2 is empty. Each DL level's
    build moves globals as well as code; `tools/ghidra/match-function.py` carries
    addresses across builds.
- [~] **RE.11** **UYA's enemies** (`enemies.md`; addresses in
  `re/SCUS-97353/symbols.toml`). Feeds P1.22 and P3.20. Per enemy class, read in its update
  function (`class_update_table`, from a savestate in its level): its states and what moves
  it between them, its senses (sight, hearing, leash), movement and turning, each attack
  and its shot (speed, arc, homing, damage, knockback), hit points and how it takes hits
  (hit reactions, stuns, the guns' mods: shock, freeze, morph, infect), death, drops (bolts,
  nanotech, XP), and the animation, sound and effect each state calls. Check them against
  traces as RE.3 did.
  - Order: Veldin's first, then level by level. A level's classes are listed from a
    savestate's moby array (`enemies.md`, "How they were found"); the disc's moby lists
    would need UYA's in `Gameplay` (P3.10 reads DL's only).
  - Done: the shared enemy code (states, animation, timers, the walker, targets, hits
    and reactions, the death list), and class 5821, Veldin's grunt: its set-up,
    sub-modes, states, swing, drop from a dropship, hit reactions and death, with its
    numbers on Veldin. Enough for P1.22 to build it.
  - Not done for the grunt: where its sounds and effects are cued (not in its update),
    the path code (0x455E98 and others), the health block's slow loss, and a trace.
  - Next step: a trace of Veldin's two grunts near the start of `uyantsc-veldin-play.p2s`
    chasing and swinging at the hero (a Haiku capture: their position, yaw, +0x20,
    +0x43 and frame each frame), to check the walker's speeds and the swing's frames 6
    to 10; then their sounds (the class's sound table, `moby-format.md`), then class
    5860.
  - Done: class 5860, Veldin's gunner (`enemies.md`, "Class 5860"): the grunt's kin with
    a gun on its point 1 (class 0x1AA2) that it aims and fires at 5–7 u, its shot (class
    0x1B3C, 20 u/s for 20 frames), its lunge, step back and hop, and its numbers.
  - Done: class 6306, Veldin's beamer (`enemies.md`, "Class 6306"): big, hurting with its
    body as it walks, winding up and casting a beam from each hand (class 0x1939) within
    10 u; Veldin's variant (+0x3C0) aims them 4 u under the hero, so on flat ground they
    strike the floor short of him. Its numbers, states, beam and death.
  - Done: class 6317, Veldin's flyer (`enemies.md`, "Class 6317"): hovering, chasing to
    12 u, four slow shots (class 0x18F6) from its points 1 and 0 in turn, hovering between;
    flying a route it drops grunts. Its walker flies level (flag 4, not 0x400). Not
    traced. Its shot's damage (+0x44, 0) and hover height (+0x398, −1, off) are Veldin's own
    pvars: nothing in its code or its wait to spawn (`spawn_wait`) sets them.
  - Veldin's other classes sorted (`enemies.md`, the classes table): enemies are those that
    call `enemy_find_target`; 6886 (0x1AE6) is the rangers and 7693 (0x1E0D) a breakable.
  - Done: class 6577 (0x19B1), Veldin's gunboat (`enemies.md`, "Class 6577"): a hovering
    craft carrying a gunner and grunts on its points, holding its route's height and
    facing across it and sliding along it toward its target, firing 330-frame sweeps of
    shots (class 0x1B33, 35 u/s, its update read) or a burst of eleven within 10 u;
    dropping in, guarded by a level flag (class 0xF6E). And class 6836 (0x1AB4), its kin on
    the same model, firing without pause from its route. Not traced, but its riders are, by
    writing memory on a private instance: carried, their own update doesn't run, so on
    Veldin they are passengers (`enemies.md`, "The riders").
  - Done: class 6476 (0x194C), the dropship's pilot (`enemies.md`, "Class 6476"): it
    takes a dropship (class 0x1A90) from a pool, flies it along its paths, drops a group's
    troops at each stop through their spawner interface, and leaves; it is triggered by a
    flag, a group's or a moby's end, or a gunboat's death. Veldin's first brings two
    beamers, and none fire.
  - Done: the dropship itself (class 0x1A90; `enemies.md`, "The dropship"): its update,
    its vehicle description (health 100, two turrets and guns, three drop points on point
    8) and death; the cargo goes through each cargo class's own interface 2 (the beamer's
    and the grunt's drop-outs read), not class 0x19E1, whose update is a level-wide
    controller of fades, camera and music.
  - Done: classes 6776 and 7303 (0x1A78, 0x1C87; `enemies.md`, "Classes 6776 and 7303"):
    flocks of shootable, harmless craft (a pod and a fighter) on looped level paths at
    50 u/s, weaving and bobbing, hidden while the camera is in a level area; one hit downs
    one. Their leader moves the group; `area_contains` (0x453210) is the level's area test.
  - Done: classes 6886 and 7032 (0x1AE6, 0x1B78), Veldin's rangers and their brains
    (`enemies.md`, "Class 6886" and "Class 7032"): allies (team 1), a pair of legs with a
    top half of its own (class 0x19C1) that only plays states, driven by a brain that
    carries out orders from class 0x1B77's mobies. Not traced.
  - The dropship's shot (0x3CCE70) waits until a level's dropships fire.
  - Florana's enemies (`enemies.md`, "Florana's enemies"; addresses in
    `re/SCUS-97353/symbols-florana.toml`, as its level code sits elsewhere than Veldin's):
    classes 0x16AD (53), 0x16CB (2), 0x16FA (4) and 0x19DB (47) call its
    `enemy_find_target` (0x42AB48).
  - Done: class 5805 (0x16AD), Florana's thrower (`enemies.md`, "Class 5805"): sitting
    or wandering until it sees prey, running at 7 u/s, throwing its blade (class 0x175C)
    within 10 u, the blade homing in by a share of its angle a frame and swinging back to
    its hand, stepping aside meanwhile, and swinging the blade within 3 u. Its numbers on
    Florana and its points on the model. Not read: its paths, jumps and zip lines, the
    guard and groups it waits on, the trail's drawing. Not traced.
  - Done: class 6619 (0x19DB), Florana's stinger (`enemies.md`, "Class 6619"): a wasp
    bobbing 0.5 u over the ground round its home, flying at its prey on a curve (its
    chase's heading turned 15–35° off its prey's bearing), stopping within 1.3 u to strike
    with its tail (a 0.5 u ball at its point 0), backing off 4–5 u and coming again;
    fighting, it eases its height to the hero's middle; one hit kills it. Its numbers on
    Florana and its points on the model. Not read: its lean, its group's alert beyond
    setting the flag, its level areas and paths, its pieces. Not traced.
    - It is drawn at 4× its class's scale while its sequences scale its root by 3.5; its
      strike only reaches its prey without the root's scale, so the game seems to drop it
      (inferred; `enemies.md`, "Its size").
  - Done: class 5882 (0x16FA), Florana's plant (`enemies.md`, "Class 5882"): buried
    and out of reach until it sees prey within 16 u, then rising; prey 9 u or more away
    it shoots (class 0x18A5, 30 u/s, from its head at frame 8 of its spit), nearer it
    lashes its head down (balls of 1.75 and 1.5 u at its points 1 and 2); it recovers,
    turns and goes again; with no prey it sways 580–600 frames, then rests. Rooted: it
    never moves. Its numbers on Florana and its points on the model. Not read: the
    reaction block's sequences, its death sequence 0x10, the effect at its roots. Not
    traced.
  - Done: class 5835 (0x16CB), Florana's boss (`enemies.md`, "Class 5835"): three stages by
    his health, the second and third starting with a leap to his perch and a wave called in;
    his run, walk, cut, dodges by the hero's swing, thrown blade (class 0x1743) and taunt.
    His numbers on Florana and his points on the model. Not read: his cutscenes, what sets
    his sights, which guns classes 0x18BE and 0x184F are. Not traced.
    - The decompiler couldn't recover his sub-modes' jump table: `tools/ghidra/SwitchAt.java`
      gives it one (`docs/re-setup.md`).
  - The Aquatos sewers' enemies (`enemies.md`, "The Aquatos sewers' enemies"; addresses
    in `re/SCUS-97353/symbols-sewers.toml`): classes 0x199F (39), 0x19C2 (16), 0x1B5D
    (321), 0x1B5E (236) and 0x1B5F (120) call its `enemy_find_target` (0x41D298).
  - Done: classes 7005–7007 (0x1B5D–0x1B5F), the sewers' crawlers (`enemies.md`,
    "Classes 7005–7007"): three sizes on one code, each with its own block of numbers;
    waiting for a spawner and growing in, idling or wandering 4–8 u round home, chasing
    and lunging in (a rush of six walker steps a frame through frames 11–18 while more
    than 1.75 u away, then a 1.1 u ball at its mouth); the two smaller die from any hit by
    tumbling away and bursting into what they meet, the largest takes four. Their points
    on the models. Not read: the group alert, the spawners, the reaction block. Not traced.
  - Done: classes 6559 and 6594 (0x199F, 0x19C2), the sewers' lurker and dropper
    (`enemies.md`, "Classes 6559 and 6594"): hidden until triggered (level areas, watched
    mobies), out through a cover or dropping in from above, along their routes lobbing
    5-blob volleys (class 0x1A98, under 30 u/s², at 1.5× the distance a second) every 60
    frames or within 6 u, or without a route swiping within 4 u; home when the prey
    leaves their area. Their numbers and points on the models. Not read: the path walker,
    the reaction block beyond the hit, pvar +0x234. Not traced.
  - The Crash Site's enemies (`enemies.md`, "The Crash Site's enemies"; addresses in
    `re/SCUS-97353/symbols-crash.toml`): classes 0x1625 (67), 0x1BDC (39) and 0x1C08 (8)
    call its `enemy_find_target` (0x42D5F8). Every level's moby array is found through the
    core's pointer at 0x1A57D8.
  - Done: class 7176 (0x1C08), the Crash Site's heavy (`enemies.md`, "Class 7176"): a
    hovering robot running in along its path, closing to 25 u, aiming, then firing its two
    guns in turn for 240 frames (class 0xD1B, a line moving 20–50 u/s for 50 frames, 40
    damage on the Crash Site), lowering them and closing in again; the largest rooted,
    turning where they stand; losing prey it stands alert 580–600 frames. Its numbers and
    its guns' points on the model. Not read: its cover points (state 6) in full, its
    teleport, its guns' pitch. Not traced.
  - Done: class 7132 (0x1BDC), the Crash Site's sparker (`enemies.md`, "Class 7132"):
    wandering round its home, walking up to 1.8 u, charging 41 frames, then a zap from
    each hand (class 0x1B6F, 1.5× the way to its prey, at most 2.75 u, 30 damage), backing
    off home and coming again. Its numbers and its hands' points on the model. Not read:
    its paths, flying (other levels), group alert. Not traced.
  - `enemy_react` (0x42A068) picks a hit's sequence from the model's tagged sequences and
    gives a flinch no reaction (`enemies.md`, "The Crash Site's enemies"); the heavy's hit
    sequence is 6, not 0 as first inferred.
  - Done: class 5669 (0x1625), the Crash Site's trooper (`enemies.md`, "Class 5669"): legs
    with a top half of its own (class 0x1610) that aims apart from them; it holds a place,
    firing bursts of five standing, crouched or from cover, fires three at a time as it
    runs, and swings within 3 u; 24 of the 67 always fly on a jetpack and none takes off
    or lands. Not read: its hidden states, and its wall-walking beyond an outline. Not
    traced. All of the Crash Site's classes are read.
  - The models carry their own launches for hits (`enemies.md`, "Launches the models
    carry"): the reaction block's numbers, which the kit used for every kind, are only the
    fallback. The kit takes the models' now; a flinch gets no reaction from any kind, drift
    eases to 1 u/s, not 2, and a landed body brakes. Not read: the record's byte +0x01, and
    class 0x1F02's (the beamer's model).
  - Marcadia's enemies (`enemies.md`, "Marcadia's enemies"; addresses in
    `re/SCUS-97353/symbols-marcadia.toml`): beside Veldin's kinds, two of its own.
  - Done: class 5861 (0x16E5), the bruiser (`enemies.md`, "Class 5861"), the most placed of
    all (301 on nine levels): it closes to 15 u, walks four shots along the ground at its
    prey, fires four at it while its mates wait their turn, raises its gun and roars, and
    swipes within 2.5 u. Its numbers, and its gun's and swipe's points on the model. Not
    read: its eight pieces (class 0x1BAF), walking on walls, state 0x1D. Not traced.
  - Done: class 6802 (0x1A92), the trench rangers (`enemies.md`, "Class 6802"): eight
    allies firing over cover, their shots harmless and their health refilled as placed.
    Not read: class 0x19E1, which holds them back. Not traced.
  - PCSX2 started by `boot.sh` or `replay.sh` opened on the owner's Wayland desktop.
    Unsetting `WAYLAND_DISPLAY` didn't stop it (Qt then tries `wayland-0`); both set
    `QT_QPA_PLATFORM=xcb` now, and `boot.sh`'s window was seen on the virtual display.
  - Koros's enemies (`enemies.md`, "Koros's enemies"; addresses in
    `re/SCUS-97353/symbols-koros.toml`).
  - Done: class 5834 (0x16CA), Koros's drone (`enemies.md`, "Class 5834"): in along a path,
    then drifting and firing without a pause, its shots hurting its own kind too, a hidden
    one coming in as each dies. Traced: its path, drift and fire. Not read: its pieces, its
    second path. Read but not traced: the reserves, a hit, losing its prey.
  - Obani Gemini's enemies (`enemies.md`, "Obani Gemini's enemies"; addresses in
    `re/SCUS-97353/symbols-gemini.toml`), on round ground: heights there are distances from an
    asteroid's middle.
  - Done: class 7020 (0x1B6C), the flying sparker (`enemies.md`, "Class 7020"): the Crash
    Site's sparker in the air, hanging still until it sees prey, then coming level with it.
    Not traced.
  - The Command Center's enemies (`enemies.md`, "The Command Center's enemies"; addresses in
    `re/SCUS-97353/symbols-command.toml`).
  - Done: class 6969 (0x1B39), the marauder (`enemies.md`, "Class 6969"), 66 on levels 13,
    16, 18, 22 and 26: a jetpack until enough hits knock it off, then on foot, going between
    places and firing long bolts from each. Its places are a level area's cuboids
    (`gameplay-format.md`, "Level areas"). Not read: its sub-mode 2, its teleports, its
    jetpack's flight. Not traced.
  - Done: class 7158 (0x1BF6), Obani Gemini's arcer (`enemies.md`, "Class 7158"), 18 on
    level 11: standing, patrolling or wandering, then between its places, charging and
    sending an arc along the ground. Not traced.
  - Done: class 5785 (0x1699), Koros's strider (`enemies.md`, "Class 5785"), 5 on Koros
    and 1 on level 6: legs under a turret, going to spots near its path, firing two guns in
    bursts or sending up missiles that come down on marks round its prey. Not read: its
    jets' look, its lights and smoke. Not traced.
  - The strider's muzzles came out wrong twice: `moby_joint_matrix` and
    `moby_point_position` take a class's point numbers, not its joints', and a model's
    `.glb` (`openrac-tool moby --glb`) faces +z, so its right is −x. The disc points test
    caught the second; give every class measured from a `.glb` a check there.
  - 0x1BED and 0x1BA0 gave nothing new: the first is a harmless satellite, the second the
    grunt in another model (`enemies.md`). What is left is in `enemies.md`, "What is left to
    read", found from the discs' pvars without an image of each level.
  - Done: Qwark's Hideout's two (`enemies.md`, "Qwark's Hideout's enemies"; addresses in
    `re/SCUS-97353/symbols-hideout.toml`): class 7187 (0x1C13), the gnome, 60 on level 19, and
    class 6840 (0x1AB8), the hover guard, 45. Not read: the gnomes' spawner. Not traced.

### Phase 1: The hero kit and its demo (G1, G3, G4)

Crates: `rac_sim`, `rac_input`, `rac_hero`, `rac_rig`, `rac_combat`, `rac_net` and
`rac_demo`, wired up in `openrac`.

- [x] **P1.1** App flow (`openrac`: `flow.rs`, `menu.rs`, `settings.rs`): `AppState`
  Boot → MainMenu → InGame with a `Pause` sub-state, the game clock running only in game;
  a focus-list menu; `settings.toml` (missing files are created, broken ones kept and
  ignored); the cache directory is `./cache` in dev builds.
- [x] **P1.2** Simulation clock and determinism (`rac_sim`): `FixedUpdate` at 60 Hz with
  `SimSet` Input → World → Hero → Particles → Camera, interpolated `SimTransform`,
  `SimRng`, Bevy's `libm` feature, and input record and replay. Cross-OS hash checks are
  P1.19.
- [x] **P1.3** Input layer (`rac_input`, G3):
  - Done: actions with UYA's pad layout and KB+M defaults (WASD, mouse look and aim, right
    mouse to look round, Left Shift to strafe), dead zones, sensitivity, invert and
    swapped sticks saved in the settings file, the 12-byte `PlayerInput` (§5), `ActionState`
    for menus, the `.orin` codec, two-button chords and gamepad-only lock-on (§5,
    2026-10-15). Rebinding (`rac_input/src/rebind.rs`; §5, 2026-11-03): two slots per
    device, swaps, clearing, reset, and `BindingCapture` for the next key, button, wheel
    notch or chord. Keys named as the layout has them (`openrac/src/menu/names.rs`):
    learned as pressed, and the rest guessed from the common layouts that agree with the
    presses so far. Saved settings that predate an action get its defaults.
  - Checked on a real gamepad: rebinding, and the stick's feel in play.
  - Known gap: a layout not in `LAYOUTS` (`names.rs`) gets names only for the keys
    pressed, since the OS reports a key's name only on a press.
- [x] **P1.4** Greybox level (`rac_demo`), as data tagged by purpose (`Surface`): ramps,
  stairs, ledge blocks, a wall-jump shaft to a high platform, a gap course, a moving
  platform, a turntable, a grind rail, a broken rail to jump across, a rail circuit of two
  lanes 3 u apart to switch between, a zip line, a pool, a melee yard, a hazard pad,
  checkpoints and the enemies' arena (P1.11).
  - The circuit's lanes are closed loops. At a lap's seam the hero rides on by DL's rule
    (`grind.chain`, P1.20); UYA's own hero would drop off the rail's end and get back on
    8 ticks later.
- [x] **P1.5** Kinematic hero controller (`rac_hero`), the UYA and DL move sets from RE.3.
  - **Design:** a pure step function over (state, input, camera yaw, profile, collision)
    (`controller::step`), so tests drive it without an app. Collision goes through
    `CollisionWorld` (sweeps, rays, a `Material` per body, rails, water) with a
    brute-force `parry3d` backend. The capsule floats 0.25 u over a ground probe, so steps
    up to 0.25 u need no code.
  - **Profiles:** each game's numbers are a RON profile, each value's source in a comment:
    `assets/uya.ron` (the default) and `assets/dl.ron`, chosen by the disc (P1.20).
  - **Done:** idle, walk (turn springs, the stop, the sharp-turn skid), wading, crouch
    (its entry speed and turn); standing, run, long and heli jumps, flips (strafe and
    crouch), the double jump, glide, falls, air control and landings; moving and
    turning platforms, with the moby flags' carry (`Carry`) and the carry off them; the
    wall jump; ledges; hits, hazards (with their own animation), death, falling out of the
    level, checkpoints and the respawn's fade; the charge boots and their bounce (DL's
    numbers in both profiles until UYA's are read, RE.3); the ability flags; grinding, with the grind jump, the switch jump between rails and the
    jump across a rail's gap (`RailGap`, held over to the take-off); swimming; zip lines;
    strafing and lock-on; melee (P1.8). DL's own ledges, hits, stick, strafe sides
    and grinding are its numbers and options in `dl.ron` (P1.20). Tests:
    `rac_hero/tests/` and `rac_demo/tests/greybox_moves.rs`.
  - Simplifications are marked [simplified] in `hero-controller.md` under each move;
    where the two games' rules differ, P1.20 says which the hero follows; research still
    open is RE.3's.
- [x] **P1.7** The hero's camera (`rac_hero/src/camera/`, the profile's `camera` section),
  from RE.4 (`camera.md`, "In the kit"):
  - **The follow camera** (third person): UYA's drag camera with its height modes,
    springs, push-back, the stick's turn and tilt, lock-on, strafing, the aim's 90-tick
    blend, the clearance point, the arm sweep, the camera-end sphere, the pull-in and the
    resets. DL's is the same 6 u back, so it has no push-back.
  - **The free-look camera** for the lock-strafe and first-person settings and the
    third-person look: UYA's squared and DL's linear stick, the quick turn, the limits, the
    eye's spring and jump hold, and the free look's aim assist (§5, 2026-10-22). The
    setting is `FollowCamera::setting` (UYA third person, DL lock-strafe by default),
    chosen in the menus or with `--camera`.
  - **Blends** between the cameras, and **`CameraVolume`**.
  - **Simplified or left out:** the kit also sweeps the camera from the pivot so it never
    ends behind a wall; the platform carry, the swim and critter rules, volume steering
    and fields of view, and the modes for states the kit lacks (jets, rocket jumps, jump
    pads, the bounce's mode 11) aren't modelled; the camera setting isn't in input
    recordings.
  - Not done: a replay of RE.4's traces through the kit camera, to check it end to end
    (`camera.md`, "Next steps").
- [x] **P1.8** Melee (`rac_hero/src/controller/melee.rs`, the profile's `melee` section,
  and `rac_combat`): the wrench combo, jump attack, throw, grind attack and the clank off
  walls, for UYA and DL, with hurtboxes, hit points, one hit per attack, knockback and
  flash; with a gun in hand he waits for the wrench (`wrench_draw_ticks`). The demo has a
  melee yard.
  - The rig cross-fades each attack in from the pose before, as `hero_anim_set` does
    (`hero-controller.md`, "Animation frames"); not yet compared with footage. DL's
    attacks don't creep, and whether DL cross-fades the pose isn't read, so they change
    pose by the rig's own ease.
  - Not modelled: DL's Scorpion Flail (state 145, read: `hero-controller.md`, "The
    Scorpion Flail"; with DL's guns), UYA's states 77 and 114, and the giant-Clank mode.
  - The grind attack's wrench line is computed from the disc's animations, as UYA's grind
    can't be traced (RE.3).
  - Open in DL: Triangle and R2 keeping an attack from starting; hero +0x4AC, which keeps
    the combo from starting; the throw button's camera rule (the kit throws with crouch);
    one trace of the double-jump attack starting later than the code's frame-16 rule
    gives (`hero-controller.md`, "Deadlocked's melee"). Next: read the double jump's own
    transitions for what holds a press back, then +0x4AC's writers.
- [~] **P1.9** Weapons (`rac_combat`), following RE.7. UYA's rules are in `weapons.md`;
  what the kit has of them, and its placeholders, in its "In the kit".
  - **Done:** all twenty UYA guns in `assets/uya_weapons.ron` with every level's numbers
    (matching the game at all eight levels, checked by script against EE memory), the
    mods and a fire mode each; the `Arsenal` (owning, levels, switching), the guns' aim
    assist and the view's aim point, the damage queue, shock, acid and XP from kills;
    `GunEvent`s naming each gun's effects for sounds and visuals; in `rac_hero`,
    `GunHand`, the raised arm and what a gun changes in his moves; the quick-select ring
    (§5, 2026-10-22). With a UYA disc he holds each gun's own model by level, in one hand
    or both as UYA's hold layers have it, and the guns play their own sequences. Their
    effects are P3.18's.
  - **Against the game at V5** (`effects.md`, "The twenty guns against the game at V5 and
    V3"): fourteen guns close and six partial (the Liquid Nitrogen Gun, Infecto-Bomb,
    Agents of Dread, Ultrashield, Rynocirator and Megaturret Glove); the table says what
    is left for each. Also open:
    - From V5 the agents' arms' pitch while walking or running isn't modelled, nor the
      gun's at V2–V4 (`effects.md`, "Its barrels' arms at V5").
    - Not drawn: the Eruptor's dome of 23, masked discs of 71 and 72 and quads of 54; the
      Shock Cannon's charging sprites and glare; the N90's bullet model (0x1881), left out
      until its blend is read (`shot_models.rs`). Not seen on screen: the Ultrashield's
      hit rings. Not compared with the game's footage: the rift's close. Not followed: the
      Lava Gun's hold sway and the waist's pitch.
    - In first person the other guns bend from his facing, where the game's fire
      direction is the camera's (0x50F410); only points within 4 u and pitches past 80°
      differ.
    - The Miniturret's tracers lack the game's bright heads: they need a tapering,
      fading `Streak`.
    - The whip: the swing's turn of links 1, 2 and 5 (read, but it tangles the kit's
      rope; trace the links' yaw, +0xF8, through a combo in PCSX2), its scorches and its
      light.
    - The Tempest's 2 u damage ball where its arcs meet a wall, each frame from V5
      (0x3220F8); the kit draws the smoke and ember there but does no damage.
    - The V4 duck on screen and its bangles; the rift's spirals of 71, orbiting sparks
      and 0x13 spray; the blob shadow (0x444070); the Nitro guns' and Infecto-Bomb's
      landing marker and the marker's conditions; a duck's first random speed; an
      appearing agent's opacity.
    - Not checked: V1, V2, V4 and V6–V8 on screen, and the sounds by ear. The Shield
      Charger hangs the game on Veldin at V3 and V5, so its V5 is judged from one frozen
      frame.
  - The game's footage shows its 16:9 view at 4:3, everything 0.75 as wide as it is
    (UYA's savestates have the 16:9 option on): widths measured in it are × 4/3
    (`re-setup.md`, "Gotchas").
  - **DL's guns** (`weapons.md`, "Deadlocked's guns"; §5, 2026-10-31): the Dual Vipers,
    Magma Cannon (the `Cone` fire mode), The Arbiter and Fusion Rifle in `Armory::dl`.
    Not done: the other six, the mods in the kit, DL's sounds, looks and models, and its
    rules and hands (still UYA's).
  - The agents' jets' colour waits on §5's "Effects' colours".
  - **Next step:** the agents' arms' pitch while walking. For DL: the B6's blast at the end
    of 0x40F3E0's state 4, then `weapons.md`'s next steps 5.
- [~] **P1.10** Pickups and economy (`rac_combat::pickups`, `assets/pickups.ron`), on
  UYA's rules (`weapons.md`, "Ammo pickups, crates and the vendor" and "In the kit"):
  - Done: ammo pickups; bolt, ammo, nanotech, explosive and doubler crates, with the
    doubler's x2 on the HUD and its help message (§5, 2026-10-31); the vendor's menu over
    the running world (`VendorMenu`), with gun and Mega prices; the bolt bank and its
    debris cap; UYA's help measure (`rac_hero::HelpMeasure`); their sounds, placeholders
    or the disc's (`openrac/src/gun_sounds.rs`). The demo has each in the yard. Rounds and
    prices are the game's. The vendor is UYA's (`vendor.rs`): it wakes and sleeps by the
    hero's distance, prompts him within 4 u while he faces it, holds quick select's ring
    off while it prompts, and opens his menu on Triangle once its screen has faded; the
    demo's is a pedestal with a screen that fades as the game's does, and its HUD words
    the prompt at the top in the middle, as UYA's. What it sells follows the world's
    `VendorShop`: the stock by levels played (Veldin's table in `pickups.ron`), challenge
    mode, the former Gadgetron employee's 9/10, the GC list (a vendor of kind
    `GoingCommando`) with the guns a GC save made free, and items sold early (the Holo
    Shield Glove's story flag); the app sets the shop, and the demo's has every level
    played.
  - Not done: the bank's drops scaled by bolts per active minute (its gate 0x1D6714 by
    the killed moby's +0xB0 isn't understood), the challenge multiplier and the XP bank
    (0x142698); every moby slot taken as free in the debris cap [simplified]; expired
    bolts banked [placeholder]; the hero's armor (UYA scales his damage by it, 1.0 to
    0.2); the help measure's areas; Triangle closing a help message, and voiced help. The
    vendor's read-the-memory-card rows: the app sets the shop instead [simplified]. The
    kit has UYA's vendor only (§5, 2026-11-27).
  - Next step: move the enemies' bolt and nanotech drops and the hero's `Bolts`
    (`rac_demo/src/drops.rs`) here.
- [x] **P1.11** Demo enemies (`rac_demo/src/enemy/`, `assets/enemies.ron`), the demo's
  own, every number a placeholder sized against the hero's: a melee charger and a ranged
  shooter over one pure step (`enemy::brain::step`), with idle, patrol, aggro, attack,
  hurt and death, sight and hearing, leashes and respawns. Health and damage go through
  `rac_combat`; they drop bolts and nanotech (`drops.rs`); infected, they fight each other
  (`FoeHits`). Tests: `rac_demo/tests/enemies.rs`.
  - Enemies run after `SimSet::World` and before `SimSet::Hero`: inside `World`, their
    reads of the combat messages would be unordered against the systems that write them,
    and the order could differ between peers.
  - To do: their sounds (P1.13), health and bolts on the HUD (P1.12), and tuning by play.
    The kit's 8-tick recovery from a gun's hit (`CombatTuning::gun_recovery_ticks`, a
    placeholder) swallows the Hydra's bolt, which strikes 6 ticks after its hit, so in
    play half of it is lost; the game leaves that to each enemy's code.
- [~] **P1.12** UI and HUD, PC first:
  - Done: the HUD (`rac_demo::hud`, `assets/hud.ron`): health, bolts, the gun panel, the
    level-up notice and the ring per player, on UYA's show-and-fade timings; the guns' aim
    indicators (`hud/sights.rs`): the lock-on reticle, each gun's crosshair, the target
    marks and the Flux scope with its zoom, with the disc's textures or placeholders. The
    menus (`openrac/src/menu/`): Options from the main and pause menus, with the mouse and
    sticks, display (window mode, resolution, vsync, frame-rate cap, field of view, HUD
    and menu size, graphics API; §5, 2026-11-03) and volume, and the controls page, every
    control's bindings on the keyboard and mouse and on the gamepad. Seen running on Xvfb.
  - Not done: L3's show-all (no binding); the scope drawn through the frame's alpha as
    the game does; a music volume (no music yet). What the Flux's zoom drives through the
    four floats it lerps at 0x1DF720 is open (`weapons.md`, "Aim indicators").
  - Not seen: borderless, fullscreen and its video modes (Xvfb has no window manager and
    one mode); the volume heard; the lock-on reticle (gamepad only).
  - `warn!` before `App::new` is lost, as Bevy's log isn't up yet: `settings::
    load_or_create`'s warning (a broken settings file) and the movement profile's
    fallback in `main` still are.
  - Next step: try the window modes, fullscreen resolutions and a gamepad's rebinding on
    the owner's desktop.
- [~] **P1.13** Sound effects and music, cued by events: placeholders made in code, or the
  game's own sounds with a UYA disc.
  - Done: the guns' sounds (`rac_demo::sfx`, cued from `GunEvent`s and
    `Arsenal::sustain`), synthesized from `rac_demo/assets/sounds.ron` on the kit's own
    stereo stream with UYA's falloff and pan (§5, 2026-10-23); with the disc, 18 guns' and
    the shots' own sounds (`openrac/src/gun_sounds.rs`, P3.13); the Spitting Hydra's hold,
    marks and fizzle; the pickups' (P1.10).
  - Not done: nobody has listened yet (off-screen runs use ALSA's null device); the
    wrench's, the hero's and the enemies' sounds; music; shots' sounds cued from their own
    classes, as `rac_demo::sfx` cues by gun (so the agents' guns send none, and a bolt's
    strike and the shield's landing play their gun's impact cue); the sounds not played
    (`effects.md`, "In the kit and the app").
  - Next step: listen in the app with the disc (the arena replays `-agents`, `-rift`,
    `-whip`, `-qwack`), then the bounces' events.
- [ ] **P1.14** Platform checks:
  - Windows: pick the default backend. Today wgpu prefers Vulkan over DX12 whenever both
    exist. Test both, then set the default accordingly. The Options menu's Graphics API
    already chooses (P1.12): the chosen backend if it has a GPU, or else wgpu's.
  - Linux: Vulkan.
  - Gamepad hotplug on both.
  - Performance: at least 60 fps at 1080p on a mid-range GPU.
- [ ] **P1.15** Pipeline compilation:
  - Prewarm the pipelines behind a loading screen, so that synchronous compilation never
    causes stutter during gameplay.
  - After each NVIDIA driver or wgpu update, re-test Bevy's default parallel compilation:
    run `openrac --exit-after-frames 120` ten times. If it passes every time, drop the
    workaround.
- [~] **P1.16** Make the kit ready for mash-ups (G1's test):
  - Done: the controller sees collision only through `rac_hero::CollisionWorld`; kit
    crates enable only the Bevy features they need; configuration comes from RON.
  - To do: make the system that gathers `Collider`s independent of the parry backend; a
    CI check on `cargo tree` that the kit depends on no disc crate; document the public
    API; `examples/hero_sandbox.rs`, the kit in a plain Bevy app.
- [~] **P1.17** The hero's rig and models (`rac_rig`, `openrac/src/hero_model.rs`; §5,
  2026-10-13, 2026-10-15 and 2026-10-20):
  - Done: the rig's skeleton is UYA's hero's 111 joints, face and fingers included, plus
    Clank's and the wrench's, with a scale per joint; models may be bound to joints
    turned at rest (`ModelData::turns`). The open model (gold for player 1, silver for
    player 2) has procedural poses for every hero state, with two-bone IK putting the
    wrench on the controller's swing line and the fist held as UYA's idle holds it
    (`moby-format.md`, "How the idle holds it"). The rig wears any model skinned to its
    skeleton (`RigModels`, `ModelData`, `SkeletonMap`), with attachments on skeletons of
    their own (`AttachmentData`, `BackAnimations`). From the user's discs `openrac`
    imports 15 UYA suits with Clank and the heli-pack on the back, played by UYA's back
    rules (`moby-format.md`, "Clank and the heli-pack on the hero's back"); UYA's 21
    multiplayer skins (`MP_SKINS`); and 17 DL skins with their armors' bangles. With a UYA
    disc the hero plays Ratchet's real animations, chosen and timed as UYA's code does
    (`rac_rig/src/play.rs`; `hero-controller.md`, "Idle fidgets", "Landings", "The walk's
    animation"), and holds the guns by their hold layers (P1.9).
  - Read, not yet worn: DL's wrench (class 0x23FA, `Core::read_dl`,
    `Core::moby_textures`).
  - UYA's wrench stretches in the swings as the game's: it is an attachment on its own 16
    joints playing its class's sequences 3–5, 10, 12 and 13 with the attacks, frame for
    frame (`WrenchAnimations`, `hero_anims::wrench_animations`; `moby-format.md`, "The
    wrench's own swings"); the thrown copy flies as its rest mesh. It used to be baked in
    sequence 1 on the hand, so it stayed 0.45 m from the fist where the game's reaches
    1.8–2.6 m. Not yet seen on screen: next step, replay
    `kitdemo-arena-wrench-combo.orin` with `--every-tick --model uya` and look at swing
    3's frames.
  - To do: DL's wrench on the skins in its sequence 1 (DL classes' sequences don't read as
    UYA's do yet: read them first, P3.7); DL's firing poses (its gadget table names each
    weapon's firing sequence: `moby-format.md`, "DL's skins"); Clank's blink and glow
    (UYA 0x4DCC10) and the head look's hold on it, which needs a head look in the rig; the
    Suck Cannon's own sequence 2 while it pulls and 0x441FB8 as it lets go (`weapons.md`,
    "The gun's own animation"): read 0x441FB8, then give it `GunMotion::sustain`.
  - The strafe's twist is one angle eased beside the pose (`pose::Animator::ease`), as
    slerping joint by joint spun the body a full turn; UYA's own two twist springs
    (`hero-controller.md`, "Strafing") aren't used yet.
- [~] **P1.18** Direct-IP co-op in the demo (`rac_net`, section 4.2; §5, 2026-11-04):
  - Done: rollback of the kit's simulation (`rac_sim::rollback`: snapshots, `SimId`,
    `retire`, `SimMessageReader`), every kit crate's state registered; `rac_net`'s `ggrs`
    driver, UDP link and handshake; STUN, join codes and hole punching on IPv4 and IPv6
    (D8); the host's port mapped by PCP, NAT-PMP or UPnP IGD (`--no-port-mapping`
    doesn't); `--host`, `--join`, `--input-delay`, `--sync-test` and a status line
    (`openrac/src/coop.rs`), and the main menu's Co-op page (`menu/coop.rs`); effects,
    sounds and the HUD showing what resimulated ticks write once (`rac_sim::ShownReader`);
    both heroes, player 2 in silver; a peer that leaves is dropped and the game plays on.
  - Verified (`docs/netcode.md`, "How it was checked"): `rac_net`'s tests (the sync test,
    two peers on a slow, lossy memory network, NAT traversal behind cone NATs, PCP and
    NAT-PMP against fake routers); the whole demo headless with two scripted heroes under
    the sync test and as two peers (`rac_demo/tests/rollback.rs`); the app's `--sync-test`
    for 1500 ticks; a host and a guest on one machine, the guest joining by the host's
    code from the command line and from the Co-op pages.
  - Not done (`docs/netcode.md`, "Known gaps"): runs on two machines, over a LAN and the
    internet; a mapping asked of a real router (it changes the router's forwarding, so it
    waits for the owner's run; the owner's router answers neither PCP nor NAT-PMP, so
    there it is UPnP's); an IPv6 pinhole by PCP; renewing mappings past their two hours.
  - Next step: the owner's runs on two machines, over a LAN and then the internet (Co-op,
    Host a game on one; the code it shows sent over, copied, and Join with the copied code
    on the other; if the guest can't reach the host, the guest's code pasted into the host
    with Ctrl+V), checking the host's log says its router forwards the port ("the router
    at … forwards UDP from … (UPnP)") and that leaving gives it back with no warning. Then
    the task is done.
- [ ] **P1.19** Determinism tests:
  - Replaying recorded inputs twice must give identical state hashes.
  - CI runs the same replays on Linux and on Windows and compares the hashes across the two
    operating systems.
- [~] **P1.20** The UYA hero controller with DL's good parts, its numbers by the disc
  (D7).
  - **Done:** no move is switched per game: the crouch and its flips, the long and heli
    jumps, the strafe's flips, the wall jump, zip lines, the dive and lock-on are in the
    controller whichever profile is used (tests in `deadlocked.rs`, `moves.rs`,
    `strafe.rs`). The app picks the profile from the discs found (`hero_numbers` in
    `openrac/src/main.rs`); `--moves`, the Moves button and the setting are gone.
  - **Done, DL's differences:** where its code is buggy or lacks a move, the hero is
    UYA's with either disc's numbers: the strafe's thirds, the ledge's lip, the grind
    jump onto another rail, the throw mid-combo, the grind attack, and a jump out of an
    attack with crouch held as a jump from a crouch (long or heli with Clank on his
    back, standing without: `crouch_jump_kind`). Where it is a choice, the field is an
    option: `dl.ron` keeps DL's, and the app plays DL's numbers with UYA's options
    (`HeroProfile::dl_numbers`; `with_options_of` lists them). What the game times by
    the hero's animations follows UYA's frames with DL's numbers too, as the rig plays
    UYA's animations: the melee (keeping DL's damages), the ledge's grab, shimmy and
    climb, the hit's fall and the death (`with_animation_frames_of`).
    `hero-controller.md`, "In the kit: a profile of numbers per game", has the list.
  - DL's shimmy step (1.5 ×) relied on its lip bug, the wall eating most of each step;
    `dl.ron` has 0.513 ×, which keeps DL's traced 0.60 u a cycle with the lip walked
    out. The hero shimmies by UYA's animation with either disc.
  - **Rules:** UYA's moves and rules, with chained rails riding on as DL's do. Every move
    is always in the controller; the level and the hero's items decide where it can be
    used.
  - **Numbers:** `assets/uya.ron` and `assets/dl.ron` hold each game's, picked by the disc
    the app finds; UYA's with none.
  - **Done, co-op with different discs:** the welcome names the host's numbers (UYA's or
    DL's, `Numbers` in `openrac/src/coop.rs`), and a guest whose own differ takes them and
    spawns the level again before it plays, by rollback or state sync; the handshake's
    digest leaves the named profiles out (a profile that is neither is still hashed).
    Checked with two instances off-screen, a DL-only host and a UYA guest, both models.
    - The guest's respawn despawned entities that systems earlier in the frame still had
      commands queued for (the camera's depth prepass), and Bevy panicked; `connect` runs
      in `First` now, when no command is pending.
  - **Done, the pad where the moves clash:** UYA moves the buttons itself while its camera
    option is lock-strafe or first person (`pad_button_for`): R1's job to R2, L1's to L2,
    and L1 jumps, which is DL's lock-strafe layout but for DL firing on R1.
    `rac_input::PadLayout` does it to the pad's bindings, set by `rac_hero` from the
    local player's camera; the controls page says so (`camera.md`, "The setting and the
    hero's camera mode").
  - **To do:**
    1. RE.6's feel tests check each move against the game its rule comes from, with that
       game's numbers: UYA's move takes are replayed, the jumps' landing on the ground
       included (RE.6); next a take of the air entries. DL's takes aren't replayed (§5,
       2026-12-09).
  - Open in the research: where DL's chained rails put him on the new rail (RE.3; the
    kit starts him at the rail's start).
- [~] **P1.21** Two to eight players, by rollback or by state sync (§5, 2026-11-26;
  section 4.2; `docs/netcode.md`, "State sync").
  - Done: `rac_link` split from `rac_net` (the link's channels, the handshake, join
    codes, STUN, port mapping); the handshake's host welcomes guests into slots 1 to 7,
    while the game runs too (`Host::with_players`; two by default, as before).
    `rac_sync`: ownership (`Authority`, `Avatar`, `Owned`), synced components
    (`SyncApp`; `SimTransform` always; `sync_part_of` for a controller's essentials),
    the host's relay and roster, joining mid-game, timeouts, state split over packets,
    updates refused where the receiver's thing of that number has another authority;
    tested on a small simulation over the memory network (`rac_sync/tests/sessions.rs`).
    The demo (`rac_demo/src/sync.rs`): heroes their player's, enemies the nearest
    player's, dummies and crates the host's; heroes' and enemies' controller state,
    health and hit points sent; absent players' heroes hidden. The app: the host's
    settings (§5, 2026-11-26) on the Co-op page and the command line; a state-sync host
    plays at once and shows its code until its game is full; a guest takes the host's
    model, and spawns the level again if its slot isn't player 2 of two
    (`rac_demo::respawn_demo`); every level numbers its entities from the start
    (`flow.rs`). Up to eight players (`MAX_PLAYERS`), each in colours of their own, 5 to
    8 starting behind 1 to 4 (`rac_demo::hero_spawn`); things whose state hasn't
    changed are sent every 30 ticks, not every tick. Checked headless on the whole demo
    with three peers and with eight (`rac_demo/tests/sync.rs`). Retiring across peers
    (`rac_sim::Retiring`; `netcode.md`, "State sync", "Retiring"): a thing retired on any
    peer goes on every peer after a grace of 20 ticks, and the host sends the list with
    each roster, so a crate broken before a player joined is gone for them too. Heroes of
    players not playing are `Absent`, and enemies and their shots leave them be.
  - Measured: with eight players walking, the host sent 437 kB in a second, mostly
    enemies relayed to every guest (`docs/netcode.md`, "What it costs").
  - Problem met: the heroes' and enemies' controllers keep their place in their own
    state and write `SimTransform` from it every tick, so a received transform was put
    back; their state's essentials are sent instead (`sync_part_of`).
  - Problem met: `SimIds` weren't reset between levels, so a peer that had played a
    level before numbered things differently; `start_level` resets them.
  - Problem met: off-screen, a guest spawning the level again took 4 s to its first
    tick (pipelines compile synchronously), and the host dropped it after 3 s unheard;
    a player just welcomed now has 15 s to be first heard from
    (`SyncSettings::join_timeout_ticks`). Then a host and two guests, the second
    joining as player 3 of 3, played two minutes on one machine with no errors.
  - To do, state sync: sending each guest only what is near its hero (interest
    management), the next saving in the host's upload; network ids for things spawned
    during play (shots, pickups, nanotech orbs; the arena has no waves, its enemies are
    the level's and respawn in place), which no peer syncs yet, so each peer's are its
    own and a player joining sees none of those already lying about; a hit on another
    peer's thing that doesn't retire it sent to its owner; smoothing corrections.
  - To do, rollback for more than two: `ggrs` sessions with a remote player per guest,
    whose inputs guests can't send each other directly relayed by the host through
    `rac_link`, up to four; the whole demo's sync test with four heroes, timed.
  - Next step: the owner's run on two or three machines (Co-op, "Co-op by" State sync,
    Players 3, Host a game; the others Join with the code), watching heroes, enemies and
    crates, breaking crates before and after a guest joins; then network ids for things
    spawned during play. The likely way: the spawner names what it spawns (a crate's
    number and the pickup's place among its contents, a hero's slot and his shot's
    count), so every peer's simulation, which spawns them anyway, names them alike, and
    the owner's updates and retirements find them.
- **Done when:**
  - The demo plays for 5–10 minutes with gamepad and KB+M, on Windows and Linux.
  - Remapped bindings persist.
  - Two players can co-op by IP.
  - The kit runs inside the sandbox example.
  - The RE.6 tolerances pass.
  - No game data is used.

- [~] **P1.22** **UYA's enemies in the demo** (`rac_demo/src/enemy/`), each class with
  its own AI as RE.11 reads it, in the way P1.5 copies the hero's controller. The rules
  are our code, the numbers go in RON per class, and the code comments name the game
  functions they come from. The kit stays ISO-free, so without a disc each enemy runs the
  same AI under a placeholder look (`enemy::looks`), and with a disc it wears the class's
  own (P3.20).
  - Each class is a brain on the step P1.11 already has, with its own states and attacks.
    Hits, health, mods and drops go through `rac_combat` and `drops.rs`. Each class's
    shots are kit shots with their effects in `effects.ron`, and its sounds are cued by
    event (P1.13).
  - Determinism and co-op as for everything else in the simulation: a `SimId` per enemy
    and per shot, state registered with `RollbackApp`, and the nearest player's
    `Authority` under state sync (P1.21).
  - Placed in the demo's arena by a roster in RON. Once UYA's classes cover melee and
    ranged attacks, P1.11's charger and shooter go (one of each).
  - Tests on synthetic data per class (`rac_demo/tests/enemies.rs`), plus a sync test with
    enemies in play.
  - Done: class 5821, Veldin's grunt (`enemy/grunt.rs`, `EnemyKind::Grunt`, its numbers
    in `enemies.ron`'s `grunt`): calm, alerted, fighting and reacting; its wander round
    home, the chase on the game's walker, the swing's hit on its frames, the hop back and
    taunt, a hit's grade and flight, its death; synced by state sync with its mind
    (`WireEnemy::grunt`). Three stand in the open east of the arena (x 48–54, z 18–30),
    clear of its cover and the floor's edge. Tests: `rac_demo/tests/grunt.rs`.
  - Done: class 5860, Veldin's gunner (`EnemyKind::Gunner`, `enemies.ron`'s `gunner`), on
    the grunt's brain with rules of its own: its lunge (`swing.lunge`), step back
    (`step_back`), no taunt, giving up at once, and its gun (`gun`): aimed at 0.6 speed
    within 7 u, one shot of 20 u/s for 20 ticks, lowered at the fire's 0.5. Two stand
    behind the grunts (x 60). Seen on Xvfb with the disc (`kitdemo-arena-grunts.orin`, from
    the start): grunts and gunners notice the hero, close in and fight.
  - Not done for the grunt: its reaction sequences below a kill (10, a placeholder),
    its XP and drops (placeholders); the group's alert on a death, triggers, hiding until
    spawned, paths and jump links, and its sounds.
  - Not done for the gunner: its shot's look (class 0x1B3C's trails and glows; it wears
    the shooter's ball), what its shot does on a hit (push placeholders), the class's
    hit reactions below a kill (sequence 0 from its block), the group alert, the drop-in,
    paths, and its sounds.
  - Done: class 6306, Veldin's beamer (`EnemyKind::Beamer`, `enemies.ron`'s `beamer`), on
    the grunt's brain: its walk's body hits (`stomp`), its wind-up and a cast of two beams
    (`gun` with `again_tick`, no `lower`, `beam`), giving up 1 in 30 a tick but not while
    casting (`fires_through`). Beams are tethered `EnemyShot`s (`shot::step_beam`), drawn as
    green cylinders. Two stand east of the gunners (x 70). Seen on Xvfb with the disc
    (`kitdemo-arena-beamers.orin`).
  - Not done for the beamer: the beam's look (0x3A8998) and sparks, the hurt each frame a beam crosses (once a beam
    here), the path home on giving up (it walks straight), staying put (+0x3A8), the
    group's turns, level points and paths, its death's pieces and explosion, and its sounds.
  - Done: class 6317, Veldin's flyer (`EnemyKind::Flyer`, `enemies.ron`'s `flyer`), on the
    grunt's brain: flight (`flight`: no gravity, steering level, `brain::glide`, a hover
    height eased over the ground when set; Veldin's holds its height), the attack from 12 u
    of four shots one each time round its sequence from its two sides, turning on its prey
    (`gun` with no `aim`, `volley`, `turns_firing`, `at_feet`), the hover after
    (`gun.hover`), and flying home on giving up (`goes_home`). Two fly 5 u up north-west of
    the start (−50, 20 and −62, 28). Seen on Xvfb with the disc
    (`kitdemo-arena-flyers.orin`).
  - Not done for the flyer: its shot hurts for 1, a stand-in (Veldin's pvar is 0, so
    harmless); the shot's sparks and burst, routes, the drop of
    grunts, level points, the group's alert, the bob and sway, its death's pieces and
    explosion, and its sounds.
  - The beamer walks home on giving up too (`goes_home`, then sequence 1).
  - Done: class 6577, Veldin's gunboat (`EnemyKind::Gunboat`, `enemies.ron`'s `gunboat`),
    on the grunt's brain and the flyer's flight with its own thinking (`grunt.turret`,
    `enemy/gunboat.rs`): turning to its prey, the 330-tick sweep over the ground short of
    and past where its prey stood, the burst of eleven within 10 u, and on a route of two
    points (its spawn's patrol) facing across it and sliding along it toward its prey. One
    flies 5 u up on a 16 u route north-west of the start (x −30 to −14, z 36), facing the
    start. Seen on Xvfb with the disc (`kitdemo-arena-gunboat.orin`).
  - Not done for the gunboat: its turret reach (a placeholder), leading
    the hero in a burst (the kit's heroes carry no velocity), the shot's look and push
    (class 0x1B33: 3 along its way in a burst, 1.5 in a sweep, 0.5 up), the drop-in, the level guard, the hit of 500 it gives itself, its glows, death's
    pieces and explosion, and its sounds.
  - It first faced along its route: `gunboat_init`'s facing is a cross product with up
    (0x40BF20), so it faces across it, the route along its left (+0xD0).
  - Done: class 6836, the gunboat's kin, as the picket (`EnemyKind::Picket`,
    `enemies.ron`'s `picket`, `grunt.picket`, `enemy/picket.rs`): on the grunt's brain and
    the flyer's flight, it holds its place and yaw and, while it has prey, fires every 5
    ticks the way it faces, its gun pitched down to its prey's distance. One flies 5 u up
    west of the gunboat's route (−42, 36), facing the start. Seen on Xvfb with the disc
    (`kitdemo-arena-picket.orin`).
  - Not done for the picket: its route and slide (Veldin's has none), its riders, its
    spawner, the shot's look, its death's pieces and
    explosion, and its sounds.
  - Done: the gunboat's riders, as the game has them a look only (`RiderModel`,
    `enemy_models.rs`'s `RIDERS`): with the disc, a gunner on its point 1 looping sequence
    5 and grunts on points 2 to 5 looping sequence 0, going with it; a disc test checks
    the points against the trace. Without the disc it carries none.
  - Done: the classes' balls and muzzles where their models' points are, measured on the
    disc (`enemies.md`, "Where the attacks' points are"), held where the point is halfway
    through rather than moving with it; a disc test checks `enemies.ron` against the
    models. The beamer's feet are at its sides, so its stomp hurts only a hero beside or
    under it, and Veldin's beamer's beams, aimed 4 u low from its hands, land short of a
    hero 5 u or more away.
  - Done: class 6476's dropship (`EnemyKind::Dropship`, `enemies.ron`'s `dropship`,
    `grunt.dropship`, `enemy/dropship.rs`), class 0x1A90's body on the grunt's brain and
    the flyer's flight. Parked out of play at home until a hero comes within 20 u of its
    stop with some of its group (`EnemySpawn::group`) waiting, it flies its patrol in at
    the game's speeds and turns, stops, lets the group out one at a time from its three
    drop points on the game's timings, and flies back to park; a hit grade 2 or more plays
    its hit sequence. The cargo waits out of play (`EnemyState::Waiting`, no hurtbox) and
    falls out with its class's launch, gravity and growth (`grunt.drop`, the grunt's and
    the beamer's), lands, and fights. One parks past the floor's west edge with two grunts
    and a beamer for a stop 4 u over (−68, −10). Tests: `rac_demo/tests/dropship.rs`; a
    disc test checks the drop points against the model. Seen on Xvfb with the disc
    (`kitdemo-dropship.orin`).
  - Not done for the dropship: what sends it (the game's level flags and group counts;
    the kit's is a hero near its stop), paths of the game's kind (its route's own easing,
    several stops), its pitch and banking (it bobs), its guns (Veldin's never fire), the
    exhausts, its death's pieces and explosion, and its sounds. Under state sync, a peer
    whose own dropship hasn't let a member out gives it no hurtbox when the owner's update
    does.
  - Done: the flocks (`EnemyKind::Pod` and `Fighter`, classes 6776 and 7303; `grunt.flock`,
    `enemy/flock.rs`): each member keeps to its spawn's patrol as a loop at the game's
    50 u/s, weaving along it and bobbing 1 u by the game's numbers, facing along the loop
    and banking into its turns (`looks`); one hit downs it, and it comes back after 600
    ticks (the kit's). Two pods and a fighter circle 25 u round the start, 12 u up. With
    the disc they wear their classes' models (the pod's is rigid: drawn unskinned).
    Tests: `rac_demo/tests/flock.rs`. Seen on Xvfb with the disc (`kitdemo-flock.orin`).
    - Each moving member costs a state-sync game with eight players about 78 kB/s of the
      host's upload; five pushed `eight_players_play_the_demo_by_state_sync` over its
      2 MB/s, so the demo has three. Still open: a cheaper way to sync things whose
      motion follows from their own state.
  - Not done for the flocks: hiding in the level's area, their effects and trails, their
    explosions and pieces, the game's group leader (each member here works out its own
    place), and their sounds.
  - Done: class 5805, Florana's thrower (`EnemyKind::Thrower`, `enemies.ron`'s
    `thrower`, `grunt.throw`, `enemy/thrower.rs`), on the grunt's brain: it sits
    (`grunt.sits`) until it sees prey, runs at it at 7 u/s, and within 10 u and 15° with
    nothing between throws its blade, held in its mind (`GruntMind::blade`): 25 u/s,
    turning a share of its angle a tick toward its prey, hurting each hero once a throw,
    then swinging back round to be caught. Meanwhile it steps aside; within 3 u it swings
    the blade instead (`swing.across`). Two sit inside the rail circuit's oval (62, −34
    and −46). Tests: `rac_demo/tests/thrower.rs`; a disc test checks the hand and the
    swing against the model. Seen on Xvfb with the disc (`kitdemo-circuit-switch.orin`):
    they wake as the hero grinds past, and their blades fly out and hit him on the rail.
    - The minds of the kinds without a gun, flock or blade carried them anyway, and every
      enemy's mind is sent every tick (its counters move); the two throwers pushed the
      eight-player sync test to 2.53 MB/s. Those parts are `Option`s now (none for the
      kinds without), and it sends 1.70 MB/s.
  - Not done for the thrower: waiting on its guard or group, its group's alert, its paths,
    hops, jumps and zip lines, its head and body turning to watch the blade, the blade's
    trail and copies, a Refractor stopping the blade (it isn't a shot), the blade's first
    way (its hand joint's axis; the kit's is its facing), and its sounds.
  - Done: class 6619, Florana's stinger (`EnemyKind::Stinger`, `enemies.ron`'s
    `stinger`, `grunt.sting`, `enemy/stinger.rs`), on the grunt's brain with flight: it
    rises to 0.5 u over the ground as it starts and bobs there, wanders round home without
    end, chases at 7 u/s on its angle (`GruntMind::sting`), strikes from 1.3 u stopped and
    turning (the grunt's `swing` ball), backs off (`GruntState::BackOff`), and fighting
    eases its height to its prey's middle. Three fly south of the rail circuit (x 56–68,
    z −86 to −90). Tests: `rac_demo/tests/stinger.rs`; a disc test checks the sting's
    point. Seen on Xvfb with the disc (`kitdemo-stinger.orin`): they come at the hero,
    strike, back off and kill him.
    - With them the eight-player sync test sent 1.93 MB/s against its 2 MB/s, every
      enemy's mind going to every guest every tick; things more than 30 u from every
      player are now sent every 6th tick (`SyncSettings::far`), and it sends 0.78 MB/s.
  - Not done for the stinger: its group's alert, its hold on its height while the hero
    is in the air (0x1A4F40), its lean, its pieces and sound on death, a hit's reactions
    under a gun's effect (sub-mode 3), its level areas and paths.
  - Done: class 5882, Florana's plant (`EnemyKind::Plant`, `enemies.ron`'s `plant`,
    `grunt.plant`, `enemy/plant.rs`), on the grunt's brain in place of its states: buried
    (`GruntState::Buried`, out of sight and reach) until it sees prey, it rises
    (`GruntState::Rise`) and, rooted, shoots prey 9 u or more away and lashes down at
    nearer prey, recovering and turning between; with none it sways, then rests up. A hit
    doesn't move it. Two stand west of the stingers (36, −84 and 26, −92). Tests:
    `rac_demo/tests/plant.rs`; a disc test checks its head and the lash's points. Seen on
    Xvfb with the disc (`kitdemo-plant.orin`): it rises as the hero passes, bends its head
    down at him and kills him.
  - Not done for the plant: its group's alert, the dirt it throws up rising, the effect
    at its roots, its shot's burst after 240 frames and splash, its sounds; the lash's
    balls only hurt where the head comes down (frames 5–9), not on its way over.
  - Done: classes 7005–7007, the sewers' crawlers (`EnemyKind::CrawlerSmall`,
    `CrawlerMid`, `CrawlerBig`, `grunt.crawler`, `enemy/crawler.rs`), on the grunt's brain
    in place of its states: idle until it sees prey, chasing and lunging in, wandering
    round home after losing it; the two smaller tumble from a killing hit and burst into
    the enemies they meet, the largest reacts and comes on. Six stand in a nest in the
    open south-west (round −40, −62). Tests: `rac_demo/tests/crawler.rs`; a disc test
    checks each size's lunge point. Seen on Xvfb with the disc (`kitdemo-crawler.orin`):
    the nearest small one comes at the hero, stops at his body and lunges, knocking him
    back.
  - Not done for the crawlers: walking on walls and ceilings, the spawners and growing
    in, the group alert, their level areas for sight (stand-in distances), sounds and
    particles; the game's collision keeps them out of the hero, the kit stops them at his
    body (stand-in).
  - Done: classes 6559 and 6594, the sewers' lurker and dropper (`EnemyKind::Lurker`,
    `Dropper`, `grunt.lurker`, `enemy/lurker.rs`), on the grunt's brain in place of its
    states: hidden (`GruntState::Buried`) until prey is within 16 u, out at the home end of
    its route or falling in, walking the route and lobbing volleys of blobs (enemy shots
    now take a gravity, `ShotDef::gravity`), or without a route swiping with two balls;
    a hit stops it, losing its prey it goes home. The lurker stands west of the crawlers'
    nest on a route, the dropper west of the pool without one. Tests:
    `rac_demo/tests/lurker.rs`; a disc test checks their swipes' and mouths' points. Seen
    on Xvfb with the disc (`kitdemo-lurker.orin`): the lurker comes out, lobs and kills
    the hero with one blob (13 to his 10); the dropper, swapped into the lurker's place
    for one run, fell in, came at him and swiped.
  - Done: class 7176, the Crash Site's heavy (`EnemyKind::Heavy`, `HeavyRooted`,
    `grunt.heavy`, `enemy/heavy.rs`), on the grunt's brain in place of its states: calm
    until prey is within 32 u, running in along its route, closing to 25 u, aiming and
    firing its guns in turn for 240 ticks, lowering them; the rooted kind only turns; a hit
    stops it; losing prey it stands alert, then calm. Both stand in the open north-west.
    Tests: `rac_demo/tests/heavy.rs`; a disc test checks its guns' points. Seen on Xvfb
    with both moved 30 u from the start for one run: they turn and fire, and the first
    shot kills the hero (40 to his 10).
  - Not done for the heavy: its cover points, teleport, level areas (stand-in sights), the
    guns' pitch (shots aimed 0.5 u over the feet instead, stand-in), the call to its group,
    its explosion, sounds.
  - Done: class 7132, the Crash Site's sparker (`EnemyKind::Sparker`, `grunt.sparker`,
    `enemy/sparker.rs`): wandering and idling round its home, walking up to its prey,
    charging, zapping from both hands (the kit's still beam), backing off home; a flinch
    doesn't stop it. Two wander east of the heavies.
    Tests: `rac_demo/tests/sparker.rs`; the disc points test checks its hands. Seen on
    Xvfb with both moved 10 u from the start for one run: they walk up and strike, and
    the hero dies (30 a zap to his 10); the zap's looks weren't caught on a frame.
  - Done: class 5669, the Crash Site's trooper (`EnemyKind::Trooper`, `grunt.trooper`,
    `enemy/trooper.rs`): along its route firing to the side, then holding its end; bursts
    of five standing or crouched; ducking behind a low wall; a swing for near prey; thrown
    by a big hit, it runs back. Its top half is a second set of sequences and a turn
    (`TopMind`). Two stand in the north-west, one behind a wall. Tests:
    `rac_demo/tests/trooper.rs`; the disc points test checks its waist and muzzle.
  - Done: the trooper flying (`EnemyKind::TrooperFlying`, `trooper::Jet`): through the air
    along its route, firing as it goes, then hovering at its end firing bursts, with no
    cover or swing; a big hit drops it and it flies back up. One hovers over the heavies.
  - Done: class 5835, Florana's boss (`EnemyKind::Boss`, `grunt.boss`, `enemy/boss.rs`):
    opening with his blade, running and walking at his prey, cutting twice up close,
    dodging the wrench by its swing (`HeroView::swing`), and at each third of his health
    leaping to his perch and calling a wave (`Outcome::wakes`, `grunt::wake`). He stands in
    the open south-east with five of Florana's in two waves, fewer than the game's four
    and twelve. Tests: `rac_demo/tests/boss.rs`; the disc points test checks his cut and
    his throw. Seen on Xvfb with him moved near the start for one run: he runs to his perch,
    his wave appears, he leaps and hangs there by one hand; his cut, throw and dodges
    weren't in that run.
  - Not done for the boss: something over his perch to hang from (he hangs in the air),
    his cutscenes and lines, health bar, looking at the hero, what
    sets his sights (stand-in: the thrower's), the two classes that hurt him less, his
    group's alert, the blade's trail, sounds.
  - Done: classes 6886 and 7032, Veldin's rangers, the heroes' allies (`EnemyKind::Ranger`
    and `RangerCover`, `grunt.ranger`, `enemy/ranger.rs`): they fight what comes near their
    post and walk back to it, two running at their prey and one firing from cover, south of
    the sparkers. The kit has sides for them (`EnemyDef::ally`): enemies hunt allies as
    well as heroes, preferring heroes, and the heroes' weapons pass allies by
    (`enemy::InReach`). Tests: `rac_demo/tests/ranger.rs`; the disc points test checks
    their waist and muzzle. Seen on Xvfb with them and a sparker moved near the start for
    one run: two run at it and fire, the third crouches; the bolts' streaks, hits and the
    walk back weren't caught.
  - Infected heavies' and troopers' shots passed through their foes and hurt heroes, as
    each kind had to mark its own; `grunt::step` marks every shot fired at a foe now.
  - Not done for the rangers: orders but the one (class 0x1B77's), a bolt's change of speed
    (40 then 70 u/s; the kit's stay at 40), the throw, the jump, arriving by dropship, their
    explosion, sounds.
  - Done: class 5861, Marcadia's bruiser (`EnemyKind::Bruiser`, `grunt.bruiser`,
    `enemy/bruiser.rs`): running up, stray shots along the ground and then four at its prey,
    one of a pair firing at a time (`EnemyView::volleying`), a taunt, and a swipe for near
    prey. Two wander in the south. Tests: `rac_demo/tests/bruiser.rs`; the disc points test
    checks its gun and its swipe. Seen on Xvfb with both moved near the start for one run:
    they aim, fire by turns, knock the hero down and roar; the swipe wasn't in that run.
  - Not done for the bruiser: its paths and way in, places to fight from and leaning out of
    cover, jumping down, walking on walls, its group's alert (its group is any bruiser
    within 20 u, stand-in), the other levels' models, its shots' look, sounds.
  - Done: class 5834, Koros's drone (`EnemyKind::Drone`, `grunt.drone`, `enemy/drone.rs`):
    along its route firing sideways, then drifting and firing, its shots hurting whoever they
    meet (`ShotMotion::anyone`). It bursts as it dies (`EnemyDef::bursts`) and one of its
    group waiting comes in (`EnemySpawn::calls`). Three and two in reserve stand at the
    demo's south end, on 40 u of floor added for them: their 32 u of sight reached a course
    anywhere else. Tests: `rac_demo/tests/drone.rs`; the disc points test checks its muzzle.
    Seen on Xvfb with them moved near the start for one run: they come out along their
    routes, drift and fire, and the first hit kills the hero (40 to his 10 health, as in the
    game). A reserve coming in, and the burst, are tested but weren't in that run.
  - Problem met: lengthening the demo's one floor made a hero standing in some spots (3 of
    180 tried, none before) flip between two heights a rounding apart every tick, so state
    sync resent him each time and a sync test failed. The south floor is its own piece.
  - Done: class 7020, Obani Gemini's flying sparker (`EnemyKind::SparkerFlying`, the
    sparker's `Hover`): it hangs where it was placed, comes level with its prey as it flies
    in, charges 81 ticks, zaps, and backs off for about two seconds. Three hang at the demo's
    south end, east of the drones. Tests: `rac_demo/tests/sparker.rs`; the disc points test
    checks its hands. Seen on Xvfb with them moved near the start for one run: they fly in,
    raise their claws and kill the hero (two zaps of 8 to his 10 health).
  - Problem met: a flyer resting on the floor stuck there, its body's sweep (`brain::glide`)
    blocked at some spots by rounding; the flying sparker keeps the game's 0.1 u off the
    ground. Any other flyer let down to the floor needs the same.
  - Not done for the flying sparker: its group's alert, its lights, sparks, debris, sounds.
  - Not done for the drone: level areas (stand-in sights), its second path, its group's
    alert, its pieces, the look of coming in, its shot's look, sounds.
  - Done: class 6969, the marauder (`EnemyKind::Marauder`, `grunt.marauder`,
    `enemy/marauder.rs`): it flies in on its jetpack and fires four bolts from place to
    place, no hit moving it until the jetpack comes off at 75% health; then it runs, turns,
    and fires three, its body turning from the waist, or swipes at what is close. Its bolts
    are lines that let go of its gun (`ShotMotion::bolt`). One hovers at the demo's south
    edge. Tests: `rac_demo/tests/marauder.rs`; the disc points test checks its gun, its hand
    and its keyframes. Seen on Xvfb with it moved near the start, and its jetpack knocked off
    by hand, for one run: it hovers, fires in the air, loses its jetpack, then runs, fires
    and kills the hero (22 to his 10 health). Its swipe is tested but wasn't in that run.
  - Done: class 7158, Obani Gemini's arcer (`EnemyKind::Arcer`, `grunt.arcer`,
    `enemy/arcer.rs`): it stands, patrols or wanders, walks up to its prey or between its
    places, charges for a second and sends an arc along the ground, a bar that widens as it
    goes (`ShotMotion::bar`). Two stand at the demo's south end. Tests:
    `rac_demo/tests/arcer.rs`; the disc points test checks its muzzle. Seen on Xvfb with
    both moved near the start for one run: they run between their places, charge and send
    blue arcs that widen, pass the hero and kill them (12 to their 10 health).
  - Done: class 5785, Koros's strider (`EnemyKind::Strider`, `grunt.strider`,
    `enemy/strider.rs`): in two halves as the trooper is, it goes to spots near its path,
    walking backward where it must, its turret firing its two guns on the way and there; or
    sends up eight missiles, a new kind of shot that goes out of sight and comes down on a
    mark (`shot::Lob`). A big hit makes it flinch and send up twice as many. One stands in
    the demo's south-east corner. Tests: `rac_demo/tests/strider.rs`; the disc points test
    checks its muzzles and tubes. Seen on Xvfb with two moved near the start and noticing
    from farther for two runs: one walks and fires, its turret and arms turned to the hero,
    and kills them (50 to their 10 health); the other's missiles go up, mark the ground
    round them and come down. A missile's hit, its flinch, its missiles after that and its
    death are tested but weren't seen.
  - Done: class 7187, Qwark's Hideout's gnome (`EnemyKind::Gnome`, `grunt.gnome`,
    `enemy/gnome.rs`): under the ground until one of its squad sees prey, then the whole
    squad springs up, runs at them, cuts with one blade and then the other, hops back and
    round, and dances over a dead hero; any hit kills one. A squad is those that share
    `EnemyMotion::calls` (`brain::mates`). Six lie west of the drones. Tests:
    `rac_demo/tests/gnome.rs`; the disc points test checks its blades. Seen on Xvfb with
    them moved near the start for one run: they spring up, run in and cut. Its hops, dance
    and death are tested but weren't picked out there.
  - Done: class 6840, its hover guard (`EnemyKind::Guard`, `grunt.guard`,
    `enemy/guard.rs`): a robot Captain Qwark on a jet that goes to its place, fires six shots
    when its squad's turn comes to it, swipes at prey close by, loses a piece for each part
    of its health, and about one time in three goes on once killed as a torso dragging
    itself along (`brain::goes_on`, before the kill counts). Three of a squad and a reserve
    are between the bruisers and the arcers. Tests: `rac_demo/tests/guard.rs`; the disc points
    test checks its guns and both swipes. Seen on Xvfb with two moved near the start beside a
    ranger, their health cut and their hits all but harmless, for three runs: they fire, go to
    pieces under the ranger's shots, and the torso falls, crawls to the hero and swipes. Its
    own swipe, waking, coming up from the ground and its reserve are tested but weren't seen.
  - I took what is left of it for a head that bites until it was seen: bangles and a ball on
    a point don't say what a part is. Look at a class's model whole, bangles and all, before
    naming its moves.
  - Parsing `enemies.ron` had come to need over 1.5 MB of stack, more than Windows gives a
    main thread (1 MiB), as the bestiary held 35 definitions of 5.7 KB by value; it
    overflowed a test's thread. Each is boxed now, and a test parses them all on 512 KiB.
  - Not done for the gnome: level areas (stand-in sights), coming back through its spawner,
    going for a given moby, the mirrored ones, the earth it throws up, sounds.
  - Not done for the hover guard: level areas (stand-in sights), going back and forth on a
    path, going round what is in its way, its laugh, class 0x1CB7's breaking, its lean, its
    pieces' flight, its explosion's and its shot's look (class 0x1DE0), its glow, sounds.
  - Not done for the strider: level areas (stand-in sights), its path's gaps and its jets,
    the one hidden until its group's alert, the camera's part in picking its spots, its
    muzzles following its arms, its missiles' and marks' own looks, its lights and smoke,
    sounds.
  - Not done for the arcer: level areas (stand-in sights), coming out once a group is gone,
    its group's alert, whether its arc hurts other enemies or meets a holo shield, its
    arc's jagged look, sparks, sounds.
  - Not done for the marauder: level areas (stand-in sights), cover, its calm patrol,
    dropping in, its group's alert, the mirrored ones, its jetpack's flames and its flight
    once off, its antennae's sway, the Command Center's model, sounds.
  - Not built: Marcadia's trench rangers (class 6802), eight allies the kit's `RangerCover`
    comes close to.
  - Not done for the trooper: its jetpack's flames, wall-walking, cover points (goal 5), its rush at
    its prey (goal 1), its teleports, only one of a group firing at a time, holding fire
    behind another, stray shots, level areas (stand-in sights), its explosion, sounds.
  - The heavies and sparkers first stood at z 66–72, past the floor's edge (z 40), and fell
    out of the world; Xvfb runs with them moved near the start hid it. Moved to the real
    north-west (z −90 to −113), and a layout test checks that what walks has floor under it.
  - `grunt::sequence_ends` never saw the end of a sequence played faster than 1×; fixed.
  - Not done for the sparker: its paths and flying, level areas (stand-in sights), the
    zap's push and first-frame-only hurt (stand-in: the beam hurts once along its line
    through its 20 frames), sparks while charging, group alert, explosion, sounds.
  - Not done for the lurkers: the covers, their trampling of other enemies, their level
    areas and triggers (stand-in distances), the blob's bounce and its look, what they
    leave dying, sounds.
  - Next step: the shots' looks (class 0x1B33's sparks and bursts, 0x1B3C's trails, the
    lurkers' blobs), or the next classes as RE.11 reads them.
- [x] **P1.23** **The Hypershot**, UYA's swingshot: swinging from and pulling to
  Versa-Targets, read in UYA's code (`hero-controller.md`, "The Hypershot"), in the kit
  as a move the item grants (`Abilities::hypershot`), with its models from the disc (the
  gadget class 0xD0 on his right forearm, the targets' classes 0x323 and 0x2F6) and the
  open placeholders without one.
  - Read in code: the swing (43), the let-go (44), the hook and the pull (35, 36), the
    searches, the gadget coming out on its own, the models, the rope, its sparks and
    glows, the targets' glows and the swing camera. Traced on the Crash Site with the
    item given by PINE, and replayed through the kit by
    `rac_hero/tests/hypershot_trace.rs` (ignored without the traces): the swing
    (`uyantsc-crash-swing-2`) within 0.75 u and 3 frames a turn, the pull
    (`uyantsc-crash-pull-3`, the hero written into the air before the target) within
    0.006 u and on the game's frames, the swing within 0.33 u and its turns within a
    frame. The game's frames show the effects as read.
  - The swing's trace corrected the kit too: the swing keeps his motion as it starts
    (only the lean springs' rates are zeroed), its drag is the speed's, not its square,
    and walking off an edge keeps the walk 7 frames in the air at 25 u/s² (a step under
    1.35 u never falls; `WalkProfile::off_edge_*`, `hero-controller.md`, "Traced").
  - The pull's trace corrected the kit against the code: the gadget's set-up, put-on
    and pause frames before the wave dies (the hook was 3 frames early), the time left
    over his last move and the braking's later root (the dip came too soon), the pull's
    rise kept into the fall, and the hook's added speed the platform's carry, not his.
  - A trace's pad can show a frame before the game reads it (the capture races the
    poll), so each replay takes the pad from the frame that lines up the game's answer.
  - The hook (class 0xD1) is never drawn: its update hides it every frame. So the kit
    has no hook model; the glows and sparks mark where it is.
  - Done: the move (`rac_hero/src/controller/hypershot.rs`, tests in
    `rac_hero/tests/hypershot.rs`), the targets as `SwingTarget` components, the swing
    camera, the rig's poses, clips (42, 43, 16, 47, 48 timed by the pendulum), gadget and
    rope as the game lays it (`rac_rig/src/hypershot.rs`), the rope's strands, the
    sparks and glows at the hook, the rope's start and the gadget's tip, and the targets'
    domes (`rac_demo/src/fx/hypershot.rs`, `effects.ron`, "hypershot"), the demo's
    targets (a swing target over the gap between the swing platforms, then a pull target
    up to a ledge past the far one, both played through in
    `rac_demo/tests/greybox_moves.rs`), and the disc's models
    (`openrac/src/hypershot_models.rs`; targets from the Phoenix's core, level 3). Seen
    working off-screen with the disc.
  - Done: its shock at Dynamo platforms (class 0x1607, not a hit on enemies:
    `hero-controller.md`, "Dynamo platforms"): `SwingTargetKind::Dynamo` and
    `Hypershot::shock` in the kit, `Material::Ghost` for a body that collides with
    nothing; the demo's platforms (`rac_demo/src/dynamo.rs`, two steps up to a shelf past
    the pull ledge, played in `greybox_moves`) and the lightning arcs with their end glows
    (`fx/hypershot.rs`). Not seen on screen: no input recording reaches the pull ledge.
  - Not done: the platform's model (class 0x1607, 5 sequences, in level 3's core) and
    sounds; the Refractor's firing animation the shock plays; the control node (0x952)
    and 0x1A2F; DL's swingshot (item 14), which uses UYA's numbers. State 143's class
    (0x99D) and state 37's target are placed in no UYA level. The effects laid each tick
    follow the rope as the rig last drew it, a frame behind.
  - Not compared: the swing camera (the camera block's address on the Crash Site isn't
    known), the effects' sizes, a pull from the ground, the shock (no take of it).
  - Next: an input recording of the demo to the pull ledge to see the Dynamo platforms
    and arcs on screen, then the platform's model from level 3's core.

- [~] **P1.24** **UYA's other gadgets**, each read in UYA's code and built as a move or
  thing the item grants, as the Hypershot is (P1.23). Of UYA's items
  (`weapons.md`, "Items"), the kit has the Heli-Pack's and Thruster-Pack's moves, the
  Grindboots, the Glider, the Charge Boots (DL's numbers), the Hypershot, the Gravity
  Boots, the Refractor, the Hydro-Pack, the Bolt Grabber V2 (`weapons.md`, "The Bolt
  Grabber V2"; `Abilities::bolt_grabber`) and the Nano-pak (`weapons.md`, "The
  Nano-pak"; `NanoPak`); the Levitator does nothing in UYA
  (`hero-controller.md`, "The Levitator (item 8) does nothing in UYA"). Left: the
  Hacker, Tyhrra-Guise, Warp Pad and Map-O-Matic, which belong to levels and menus.
  - The Gravity Boots (item 0x0D) are read and built (`hero-controller.md`, "The Gravity
    Boots"). They have no state of their own: on a magnetic floor (materials 2, 17 and
    18; the kit's `Material::Magnetic`), the game runs his movement code in his own
    frame, turned to the floor. The kit does the same (`controller/boots.rs`):
    - it turns the hero into his frame, runs the usual step against a `CollisionWorld`
      turned with him, and turns him back;
    - his frame springs towards the floor along his down, and rights itself off
      magnetic floors;
    - the demo has a magnetic half pipe in the far south-west, onto a ceiling.
    - The follow camera turns with him (`camera.md`, "The camera's up and the Gravity
      Boots"). It was seen on screen with `kitdemo-pipe.orin`, rolling with him up the
      pipe and onto the ceiling.
  - Not done:
    - how the game's follow camera uses its up beyond the follow point (its arm and
      obstacle casts);
    - gravity pulling along the floor's normal rather than his up;
    - level 5's Dynamo platforms counting as magnetic;
    - UYA's levels' magnetic floors, which aren't checked against.
  - Converting the step into his frame pivots on his feet, not the world's origin: about
    the origin, a 0.01 rad turn 500 u out moved his heights 5 u.
  - The Refractor (item 0x12) is read and built (`weapons.md`, "The Refractor"): an
    entry in UYA's armory, out by the quick select (`rac_combat::weapons::refractor`).
    Up in his hand, its sphere cuts the demo's beamer beams, charges from them and spares
    him; charged, it sends a beam along his aim that hurts what it meets.
    - Not done: its model from the disc (class 0x185E, entry 43 of the gadget WAD) and
      its joint 0 as the muzzle; the game's ring fans and the caught beams' rings
      (a glowing ball stands in); its sounds; the beam puzzle's classes (0x1860,
      0x11C1); its own beam on screen. Seen on Xvfb (`kitdemo-arena-refractor.orin`):
      the sphere up before him, a beamer's beam ending at it, the sphere charged.
    - Veldin's beamers are the variant whose beams drop 4 u, so they land just before
      him and never hurt him unless he is near or below; their lines still cross the
      sphere, but charge it only with the beamer close (`kitdemo-arena-refractor-face.orin`
      never charges it). Seeing its own beam on screen needs a beamer without the drop
      (its `beam`'s `hero_drop` 0 in `enemies.ron`) placed in the demo.
  - The Hydro-Pack (item 0x04) is read (`hero-controller.md`, "The fast swim needs Clank,
    not the Hydro-Pack"; `moby-format.md`, "The Hydro-Pack in the water"): the game never
    checks the item. The fast swim needs Clank, and in the water the Hydro-Pack moby
    replaces the heli-pack on his back.
    - Built: `Abilities::hydro_pack` gates the fast swim and diving into it
      (`controller.rs`, `fast_swim_held`); the rig's `BackSwap` wears the Hydro-Pack in
      the heli-pack's place in the water moves, kept through the water jump, with its
      surface-swim rows picked at random (`rac_rig::back`). Seen on Xvfb
      (`kitdemo-pool.orin`).
    - Not done: drowning (108) and states 119, 120 and 132, which `hero_in_water` counts,
      have no rig move; how the slot's change itself runs (instantly here); Clank away
      (`hero_clank_away`) as a state of its own rather than the ability.
  - The Bolt Grabber V2's thrown-wrench side isn't built: the kit's thrown wrench takes no
    pickups (2.7 u round it, 10 u with item 0x1A).
  - The Hacker (item 0x14): no code in our Veldin, sewers or Florana images reads its
    owned byte but the pause menu's item page, and its class (0x1ADF) shows only in
    `game_mode` 2. Its puzzle runs from hacking ports in other levels; reading it needs
    a savestate in one.
  - The Nano-pak's bursts, HUD bar and pickup moby aren't built (`weapons.md`, "The
    Nano-pak").
  - The Map-O-Matic, Tyhrra-Guise and Warp Pad aren't moves (`weapons.md`, "The
    Map-O-Matic, Tyhrra-Guise and Warp Pad"). The Map-O-Matic changes the map screen,
    which the demo hasn't got. The disguise, the Warp Pad and the Hacker work through
    the levels they are used in, none imported.
  - Next: with the hero's gadgets done, take each of those four with the level it is
    used in: a savestate there (`warp.sh`), imported into Ghidra, to read the level's
    side. Until then, §0's next actions. The beamer above when the demo's enemies are
    free to change.

### Phase 2: Disc layer

What the demo's imports and the reverse engineering need. Crates: `rac_iso`,
`rac_formats` and `rac_tool`.

- [x] **P2.1** `rac_iso` reads ISO9660 over `Read + Seek` (PVD, directories, file extents)
  with a raw sector API, never loading a whole image.
- [x] **P2.2** Disc identification (`rac_iso::Release`; `disc-layout.md`,
  "Identification"): every one of the owner's eight releases by its boot executable's
  SHA-1; unknown discs get an error saying why, with the SHA-1 of an unknown build of a
  known game. `openrac` finds its discs with it, and `openrac-tool identify` lists them.
- [~] **P2.3** TOC parsers. Done: UYA's (`rac_formats::level::Toc`; `disc-layout.md`,
  "Level data"), and DL's and Gladiator's eight global headers (`Toc::read_dl_disc`).
  - To do, when DL's guns' imports need it: DL's level table (what follows its global
    headers isn't UYA's), with its missions.
- [~] **P2.4** WAD codec. Done: the decompressor, written from UYA's own
  (`rac_formats::wad`), run on every WAD of Veldin's level data.
  - To do: fuzzing (`cargo-fuzz`) and property tests, as user discs can be corrupt.
- [x] **P2.5** Unpacker for the packed executables (`rac_formats::elf`; `openrac-tool
  unpack-elf`): the boot ELF with `$gp` and section names, for Ghidra, checked byte for
  byte against savestates (`disc-layout.md`, "Packed executables"). The boot program's
  `.text` is the title screen's; level code comes from savestates.
- [~] **P2.7** `openrac-tool` CLI. Done: `moby` (a class from an EE memory image, or as a
  `.glb` into `cache/`), `hero`, `rails`, `cameras`, `mobys`, `sounds`, `unpack-elf` and
  `identify`. To do: `toc`.
- [x] **P2.10** The R&C3 PAL disc (SCES-52456) wherever the app reads UYA NTSC-U's: the
  hero's animations, suits and skins, the guns' models and sounds, and the effects.
  `openrac` takes either (`discs::UYA`, UYA NTSC-U first) and DL NTSC-U or Gladiator PAL
  (`discs::DL`). Everything it reads is the same on both R&C3 discs, value for value, so
  nothing converts (`disc-layout.md`, "R&C3 PAL beside UYA"; disc tests in `main.rs` and
  `gun_sounds.rs`).
- **Done when:** the four UYA and DL discs identify, and everything the demo imports reads
  from them.

### Phase 3: What the demo imports from the disc

Crates: `rac_formats` and `rac_audio`, read by `openrac`.

- [~] **P3.2** Textures. Done: the armor WAD's PIF2 images (8-bit, CSM1 palette, alpha
  0x80) → `rac_formats::texture` → Bevy `Image`; the level core's effect, particle and
  class textures, UYA's kept in EE memory in rows and DL's in the GS's order
  (`Core::gs_ordered`; `disc-layout.md`, "Level textures").
  - To do, as imports need them: PSMT4 and RGBA16 CLUTs, GS swizzles and mips.
- [~] **P3.3** The level core header and the class tables. Done for UYA: the level header,
  data part, core header, moby class table and hero sequence table
  (`rac_formats::level`).
  - To do, as imports need them: the core header's other tables, and DL's.
- [~] **P3.7** Mobys (`rac_formats::moby`, `moby-format.md`). Done for UYA, from memory or
  the disc: the class header, skeleton, every keyframe, the complete mesh (vertex cache,
  one to three joints per vertex, normals, texture coordinates and switches) and metal
  packets; the armor and gadget WADs. For DL: classes and the skin WAD
  (`MobyClass::read_dl`, `armor::{SkinTable, Skin}`).
  - To do: bangles, UYA's armor entries 35–55 (whole classes), and DL's sequences.
  - Open: where the game multiplies by the inverse bind (not found in code); whether
    children inherit a joint's scale; classes whose offsets don't fit their binds
    (0x189B, 0x18AD, …); DL armors' joint 44.
- [x] **P3.10** Gameplay data (`rac_formats::gameplay`, `gameplay-format.md`), for
  reverse engineering: UYA's rails, grind and zip line, checked against the game's own
  list on Florana; UYA's cameras and camera volumes, checked against five savestates
  (`openrac-tool cameras`); DL's mobys and pvars (`Gameplay::read_dl`), checked against
  Catacrom Four's co-op savestate (`openrac-tool mobys`).
- [x] **P3.13** Audio: UYA's 989snd sound-effect banks (`SBlk`, the gadget WAD's per gun
  and the level's) read in `rac_formats::sound`, with class sound tables and the core's
  numbering; `rac_audio` ports OpenGOAL's 989snd sound effects (ISC) and plays them;
  `openrac-tool sounds` lists a bank and renders its sounds to WAV under `cache/`. Which
  are played is P1.13's.
- [x] **P3.18** The guns' **effects from the disc** (`effects.md`, "Importing them"):
  - Done: the level core's effect and particle textures and particle lists
    (`Core::fx_textures`, `Core::particle_textures`); the kit's ISO-free effects layer
    `rac_demo::fx` (glows, bursts, beams and bent beams, strips, ribbons, trails, rings,
    domes, shells, decals, models, lights drawn as the game's (§5, 2026-11-03), camera
    shake, screen flashes and warps, refraction, children particles, masked strips), in
    the game's blends, driven by recipes in `rac_demo/assets/effects.ron` keyed by the
    game's texture numbers, with painted placeholders when there is no disc; every gun's
    calls read with their arguments and in recipes as far as the layer goes, type 0x5C's
    phases and its push toward the camera among them; the Hydra's arcs cut at walls and
    its strips on the model's posed joints; the Tesla Barrier's four slots; the Suck
    Cannon's take-in and ricochets; the Lava Gun's scrolling ribbon; the shots' models,
    skinned and animated by level, the V5 classes with a mesh among them
    (`openrac/src/shot_models.rs`). How each gun compares with the game is P1.9's review.
  - Left to P1.9, which lists them: the N90's bullet model (its blend unread) and the
    whip's turn of links 1, 2 and 5 in a combo (needs a trace of the links' yaw). Not
    placed: the 0x5B glows of 0x31DF08, 0x3492A8, 0x3CB998 and 0x3CC4F0, and which kit
    parts the flagged 0x0F calls at 0x2FAAC8 and 0x3D7100 are (`effects.md`, "Importing
    them" 3).
- [x] **P3.19** The vendor's screen from the disc, UYA's (`weapons.md`, "The vendor's
  screen", "The vendor's words, font, pictures and icons" and "In the kit").
  - Done: the screen (`rac_demo::hud::vendor_screen`, `assets/vendor_screen.ron`): a
    wash over the view and a 4:3 screen with Veldin's widget table's frame, panels, words
    and icons in their places, the HUD hidden meanwhile. With the disc
    (`openrac/src/vendor_art.rs` fills `VendorScreenArt`): the frame from UYA's
    "BE_HW3D" meshes (`rac_formats::hw3d`); the game's words (`rac_formats::hud`'s
    texts, the guns' text numbers in `uya_weapons.ron`'s `art`) in its two fonts
    (`rac_formats::font`, drawn by `hud::game_text` as `text_draw` places glyphs); the
    row's picture from the HUD WAD; Veldin's HUD icons, tinted; an over-long description
    (the Mega rows') cut off at its box as the game's text window cuts it. Without it, the
    demo's outlines, words, turning model and placeholder icons. Seen on Xvfb both ways and
    against the Florana screenshots (`uyantsc-florana-vendor.sh`, kept in
    `cache/pcsx2/vendor-shots/`; `kitdemo-vendor-open.orin` opens the demo's).
  - Bevy blends the UI in linear light and the GS in sRGB; `linear_alpha` raises the
    alphas so the wash, panels and words leave as much of the view showing as the
    game's.
  - Not done: the memory-card rows' screens (the kit has no such rows), the Phoenix's
    "Test Weapon In VR Arena", the game's even wrapping of a short last line
    (0x40EE10), the count and confirm questions in the game's words (not read), and the
    HW3D bones' poses (no vendor part has one).
- [~] **P3.20** **The enemies' looks from the disc**, UYA's (`openrac/src/enemy_models.rs`,
  for P1.22). For each enemy class in the roster, read from its level's WAD: the moby's
  mesh, textures, skeleton and sequences (P3.7), its shots' classes, and its sound bank
  and effect textures (P3.13, P3.18). Hand them to the kit as kit types, as
  `shot_models.rs` and `hero_anims` do. Nothing read is stored.
  - Each class keeps its own skeleton, not the hero's. The rig (`rac_rig`) wears only the
    hero's skeleton, so it either takes any moby skeleton or the enemies share the shots'
    skinned path. Decide when the first class is imported.
  - Which clip plays when comes from the class's code (RE.11) through the brain's state,
    as the hero's rig follows `rac_rig/src/play.rs`.
  - Done: class 5821 from Veldin's core (`openrac/src/enemy_models.rs`, the same from
    UYA NTSC-U and R&C3 PAL in `rac3_pal_gives_what_uya_ntsc_gives`), given to the kit
    as an `EnemyModel` on its own `MobySkeleton`; the kit plays the sequence the brain
    plays, at the size it drew (`enemy::looks::play_enemy_rigs`). Without a disc the
    grunt wears the charger's shapes. Seen on Xvfb: textured, skinned and animated, feet
    on the ground.
  - Not done: the gunner's shot (class 0x1B3C), the beamer's beam (0x1939), the flyer's
    shot (0x18F6), sounds, and the next classes (RE.11).
  - Done: class 6317's model (class 0x18AD), its origin raised 1.1 u off the bottom of its
    body (`Flight::origin`); the same from both discs. Seen on Xvfb.
  - Done: class 6577's model (class 0x19B1), its origin 1.34 u up; the same from both
    discs. Seen on Xvfb. And class 6836's (class 0x1AB4), the same way.
  - Done: class 6306's model as Veldin's variant wears it (class 0x1F02, `moby_set_class`),
    the same from both discs. Seen on Xvfb.
  - Done: class 5861's model and its gun's (0x16E5, 0x194E) from Marcadia's core (level 4).
    Seen on Xvfb: a purple and green biped, its eyes on stalks, its gun in its hand.
  - Done: class 7020's model (0x1B6C) from Obani Gemini's core (level 11), the sparker's.
    Seen on Xvfb: a white ball with two clawed arms and a head on a stalk.
  - Done: class 6969's model (0x1B39) from Metropolis's core (level 16), its jetpack
    (0x1C8E) held on point 4 until it is knocked off (`HeldUntil`), and its turn from the
    waist (point 0, `EnemyRig::waist`). Seen on Xvfb: a squat green brute with eyes on
    stalks, a blue cannon for its right arm and a grey jetpack.
  - Done: class 7158's model (0x1BF6) from Obani Gemini's core (level 11). Seen on Xvfb: a
    grey and red biped, hunched, its gun held in both hands.
  - Done: class 5785's models from Koros's core (level 14), its legs (0x1699) and its turret
    (0x169B) on their point 0, both at twice their class's scale; the turret's arms turn
    from its points 5 and 6 to where it aims (`ARMS`, `EnemyModel::arms`). Seen on Xvfb: a
    red two-legged robot, two rocket pods on its shoulders and a gun for each hand.
  - Done: class 7187's and class 6840's models (0x1C13 and 0x1AB8) from Qwark's Hideout's
    core (level 19). The guard's bangles are parts the kit shows by its brain's mask
    (`IN_PIECES`, `EnemyModel::pieces`). Seen on Xvfb: garden gnomes in red hats, a long blade
    on each hand; and a robot Captain Qwark on a jet, down to a grey frame as his suit comes
    off.
  - Done: class 5834's model (0x16CA) from Koros's core (level 14). Seen on Xvfb: a grey
    legless robot, three-eyed, its gun red, floating over its shadow.
  - Done: class 5805's model and its blade's (0x16AD and 0x175C) from Florana's core (level
    2, read for its enemies only: `UYA_ENEMY_CLASSES` gives each class's level), the same
    from both discs; the blade in its hand on point 0 (joint 56), hidden while it flies,
    and drawn in flight between ticks, spinning.
  - Done: class 6619's model (0x19DB) from Florana's core, at 4/3.5 of its size as read
    (`enemies.ron`'s `size`; RE.11's note on its root's scale). Seen on Xvfb: a red wasp
    about the hero's size, its wings and tail moving.
  - Done: class 5882's model (0x16FA) from Florana's core, at 1.5× its class's scale.
    Seen on Xvfb: a tall plant with a ring of tentacles round its head, rising out of the
    ground.
  - Done: the crawlers' models (0x1B5D, 0x1B5E, 0x1B5F) from the Aquatos sewers' core
    (level 28), the same from both discs. Seen on Xvfb: green many-legged creatures, the
    three sizes.
  - Done: the lurker's and dropper's models (0x199F, 0x19C2) from the sewers' core, at
    1.25× their classes' scale, the same from both discs. Seen on Xvfb: big green bulbous
    creatures, the dropper with red claws.
  - Done: the heavy's model (0x1C08) from the Crash Site's core (level 17), at half its
    class's scale for the walking kind and whole for the rooted, the same from both discs.
    Seen on Xvfb: a legless robot hovering over its feet, a gun on each arm.
  - Done: the sparker's model (0x1BDC) from the Crash Site's core, at its class's scale.
    Seen on Xvfb: a white round body on long clawed legs.
  - Done: the trooper's two models (0x1625, and its top 0x1610 on its point 0,
    `enemy_models.rs`'s `TOPS`), 1.25× their classes' scale. Seen on Xvfb: a blue-armoured
    rifleman with a jetpack.
  - Done: the rangers' model (0x1AE6, and its top 0x19C1 on its point 0) from Veldin's
    core. Seen on Xvfb: a round green armoured body on thin legs, a gun for a right arm and
    an aerial.
  - Done: the boss's model and his blade's (0x16CB and 0x1743) from Florana's core, the
    blade in his hand and in flight as the thrower's is. Seen on Xvfb: a big green-skinned
    pirate with a curved blade.
  - Done: class 5860's model, with its gun (class 0x1AA2) held on the joint behind its
    point 1 (`HeldModel`, `enemy_models.rs`'s `HELD`); the sequences play at the brain's
    rate. The same from both discs. Seen on Xvfb.

### Phase 7: Release

- [~] **P7.1** Windows package: MSVC build, zip.
  - Done: `.github/workflows/release.yml` builds the game in release and zips
    `openrac.exe` with `LICENSE` and `README.md`, the C runtime linked in (`+crt-static`;
    blake3 is the only C code, built through `cc`, which follows it). A `v*` tag makes a
    draft GitHub release of both platforms' packages; a run by hand keeps them as
    artifacts (§5, 2026-11-03). Release builds open no console window and attach to the
    terminal they were started from (`attach_parent_console`), so a crash when started
    from Explorer shows nothing until P7.4's crash logs.
  - Not done: no tag has published packages yet. The packages lack the dependencies'
    licence notices, which MIT and Apache-2.0 require with binaries (for example `cargo
    about`); add them before publishing a release. The backend default waits on P1.14.
  - Next step: try both packages, and attach them to the next tag's release.
- [~] **P7.2** Linux package: a tarball, built on `ubuntu-22.04` so the binary needs only
  glibc 2.35 (`release.yml`). Not done: AppImage or Flatpak.
- [ ] **P7.4** Polish:
  - Controller glyphs, accessibility options and crash logs.
  - Networking help: firewall, and a forwarded port for when mapping and hole punching
    fail (D8).
- [ ] **P7.5** Legal review of disclaimers and branding (trademark use in the project
  name).

## 7. Cross-cutting

- **Testing:** beside the unit and disc tests (CLAUDE.md), feel-matching tests (RE.6), the
  sync test and rollback tests (P1.18), determinism replays (P1.19), and visual
  comparisons with the game, run locally only.
- **CI** (P0.7, P0.12): fmt, clippy, tests, Windows and Linux builds and the data-hygiene
  guard; still to come, the kit's dependency check (P1.16) and cross-OS determinism
  hashes (P1.19).
- **Performance budgets:** the demo at 60 fps or better at 1080p on a mid-range GPU; co-op
  playable at a 100 ms round trip.
- **Diagnostics:** `tracing` through Bevy's logging (`RUST_LOG`), the `bevy/trace_tracy`
  feature for profiling, and co-op's status line.

## 8. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| The controller doesn't feel like the original | G1 fails at its core | Reading the games' code (RE.3, RE.4); measured traces (RE.5); tolerance tests (RE.6). |
| Determinism breaks between machines or operating systems | Co-op desyncs | `libm` maths, ordering by `SimId`, x86-64 without FMA, the sync test, replays across operating systems in CI (P1.19), per-tick checksums. |
| Legal problems in a public repo (incompatible or unlicensed code, derived data, trademarks) | Takedown or relicensing | The CLAUDE.md rules (GPL-3.0-or-later; reused code keeps its notices; GPL-2.0-only and unlicensed code reference only), the CI data guard (P0.12), reading discs only at run time, and P7.5. |
| Bevy churn (a breaking release roughly every 4 months; ecosystem lag) | Upgrade cost | Pin versions; upgrade in one dedicated change; keep the disc crates free of Bevy; prefer crates that don't depend on Bevy (`ggrs` without `bevy_ggrs`). |
| The kit's API churns and breaks mash-ups | Reuse suffers | A small documented API, the sandbox example (P1.16), and semantic versioning once it stabilises. |
| NVIDIA driver crash when compiling pipelines in parallel | Crashes at startup | Synchronous compilation (done); prewarm pipelines; re-test regularly (P1.15). |

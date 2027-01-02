# UYA's enemies

What UYA's enemies do, class by class, read in the game's code for the kit's enemies
(PLAN RE.11, P1.22, P3.20). Addresses are UYA NTSC-U's (SCUS-97353), and the level code's
hold only for the level named. Names are in `re/SCUS-97353/symbols.toml`.

Units are the game's: u, frames at 60 Hz (u a frame, u a frame²) and radians, with
per-second values beside them where the kit will want them.

## How they were found [data, code, UYA NTSC, 2026-11-30]

- **The image:** `cache/ghidra/ee/uyantsc-veldin.ee.bin`, the EE memory of
  `uyantsc-veldin-play.p2s` (Veldin's gameplay start), in the Ghidra project `uya` (copied
  to `uya-enemy` so that sessions don't share a lock).
- **Mobys in memory** are 0x100-byte records, 462 live on Veldin between 0x1D36D00 (the
  hero's) and 0x1EED800. The fields read so far:

  | Offset | What |
  |---|---|
  | +0x10 | position (x, y, z, w) |
  | +0x20 | state (byte); 0xFD and 0xFE are dead or freed (`enemy_find_target` skips them) |
  | +0x24 | the class's data in the level core |
  | +0x2C | scale |
  | +0x34 | flags (half): 0x20 thinks (the target finder needs it), 0x1000 drawn, 0x8000 mirrored (half of the grunts, at random) |
  | +0x42, +0x43 | the sequence being blended to (0xFF when none), the current one |
  | +0x44, +0x48 | the blend, the animation speed |
  | +0x60 | & 2: the sequence has played to its end |
  | +0x64 | the update function |
  | +0x68 | its pvars |
  | +0x94, +0x95 | the previous state, the sub-mode (`moby_set_state`'s third argument) |
  | +0x96 | frames in the state |
  | +0xAA | the class |
  | +0xB2 | its number in the level (staggers the target search) |
  | +0xBE | & 1 the state's first frame is done, & 2 the sub-mode's, & 4 "triggered" (others read it) |
  | +0xC0 | its matrix (the forward axis at +0xC0) |
  | +0xF8 | yaw |

- **Veldin's classes with an update** (counts in the image; [data]). Which are enemies
  isn't read beyond those below. The enemies are the classes whose code calls
  `enemy_find_target`: besides 5821, 5860, 6306, 6317, 6577 (0x19B1) and 6836 (0x1AB4),
  classes 0x194C (3, 0x3A8ED0, no model: the dropship's pilot, below) and 0x1B78 (27,
  0x3320A0, no model: the rangers' brains, below, allies). Each class's update is in the level's table of (class,
  update, …) triples (0x2F6A00–0x2F7A00 in the image):

  | Class | Count | Update | Note |
  |---|---|---|---|
  | 5821 (0x16BD) | 58 | 0x34FC70 | the grunt, below |
  | 5860 (0x16E4) | 12 | 0x353358 | the gunner, below; the grunt's death alerts it (pvar +0x2F8) |
  | 6306 (0x18A2) | 18 | 0x39F150 | the beamer, below; on Veldin drawn as class 0x1F02 |
  | 6317 (0x18AD) | 3 | 0x3A3228 | the flyer, below |
| 6577 (0x19B1) | 3 | 0x3ADAC0 | the gunboat, below: carries a gunner and grunts |
| 6836 (0x1AB4) | 1 | 0x3BB5B0 | the gunboat's kin, below: fires without pause from its route |
  | 6886 (0x1AE6) | 28 | 0x3C7618 | high up (z about 296); two at the start fight the beamers: the rangers, the heroes' soldiers, not enemies ("Class 6886") |
  | 7693 (0x1E0D) | 11 | 0x3DFEB8 | a breakable: hit, it breaks into its pieces (0x44ED60) and is freed |
  | 6776 (0x1A78), 7303 (0x1C87) | 10, 6 | 0x3B7330 | flocks of shootable flyers on looped paths, harmless (below) |
  | 500, 501, 511 | 131, 14, 41 | 0x33A5C0 | crates (`crate_update`) |

## What is left to read [data, UYA NTSC, 2027-01-02]

An enemy's pvars start with the offsets of its blocks: the health's at +0x0, the target's at
+0xC, the effects' at +0x10, the walker's at +0x1C. So the classes that could be enemies can
be listed from every level's gameplay file without an image of it: those with a health and a
target offset there. Every class read so far is among them. Some of the rest will be allies
(the rangers are on the list) or things that only look for prey (0x1BED). Not read yet, by
count, leaving out the multiplayer levels' (40 and up) and the comics' (30 to 34):

| Class | Count by level |
|---|---|
| 0x1A85, 0x19D2 | 123 and 24 on 7 (Annihilation Nation) |
| 0x1BF5, 0x1C4B | 75 and 8 on 12, 18, 26 and 29 (Blackwater City, Aridia, the ranger missions) |
| 0x1619 | 42 on 6, 17 on 10 |
| 0x1ADB, 0x1B36, 0x1A9B, 0x19BD, 0x1769, 0x195E, 0x19BE | 34, 25, 14, 10, 9, 8 and 4 on 7 |
| 0x19C6, 0x1969, 0x1968, 0x1967 | 24, 20, 15 and 11 on 8 |
| 0x1E02, 0x1DFF | 22 and 6 on 20 |
| 0x197A, 0x197B, 0x197C | 21 each on 3 (Starship Phoenix) |
| 0x162B | 13 on 5, 5 on 10 |
| 0x1C18 | 12 on 21 |
| 0x1BC7, 0x1BE3, 0x1B6A | 11, 11 and 8 on 23 |
| 0x1A4E | 2 on 22, 8 on 27 |
| 0x19CB | 3 on 19, 4 on 27 |
| 0x1BD3 | 1 each on 10, 19 and 27 |
| 0x161E | 1 each on 7 and 16 |
| one or two on one level | 0x1A13 (5); 0x19D3, 0x1A18, 0x1A1C, 0x1A1F (7); 0x1963 (8); 0x19DF (9); 0x1A0A (16); 0x1B28 (19); 0x199A, 0x1AFD, 0x1D9A (20); 0x1BC5 (21); 0x1AA0, 0x1BD9 (23); 0x1A26, 0x1373, 0x160E, 0x1663, 0x1B5B, 0x1B97 (24); 0x1CCF (27) |

## The shared enemy code [code, UYA NTSC, 2026-11-30]

Every enemy read so far is built from the same engine functions:

- **States:** `moby_set_state` (0x441FB8; moby, state, sub-mode) sets +0x20, keeps the old
  state at +0x94, zeroes +0x96 and, unless the sub-mode is −1, sets +0x95.
  `moby_state_first` (0x452EC8) is true on a state's first frame, `moby_sub_first`
  (0x452EF0) on a sub-mode's.
- **Animation:** `moby_anim_blend` (0x441C78; moby, sequence, keyframe, frames).
  `moby_anim_frame_number` (0x436500) gives the frame reached, for attacks timed by frame.
- **Chance:** `rand_int` (0x440878, both ends included), `rand_below` (0x440848),
  `rand_range` (0x4408C0) and `rand_range_signed` (0x440918, a random sign), all from one
  generator (0x13D3E0).
- **Timers:** `timer_tick` and `timer_tick_short` (0x40BA90, 0x40BAC0) count a word or half
  down to 0, returning 2 on the frame it runs out, 1 once out, 0 while counting.
- **Moving (the walker):** `walker_set_params` (0x458A70) gives the acceleration (u a
  frame², also the braking: the walker slows so as to stop at its point, the speed held
  under √(2 · distance · a)), top speed, turn acceleration and top turn (radians a frame).
  `walker_step` (0x457590) steers toward a point; 0x457708 holds the enemy where it is,
  turning to a yaw; 0x457728 moves it by a given velocity. The steering (0x4577D0) turns
  first and moves only once facing the way within the walker's tolerance (+0x30); gravity
  is the walker's +0x2C.
- **Targets:** `enemy_find_target` (0x4539A8; `weapons.md`, "The Infector"), every 8th
  frame by the moby's number, within a range from the pvars (below). Its result is in the
  pvars: +0x220 the target's place, +0x230 the target, +0x234 1 when there is one.
  Enemies sign up as targets each frame (`enemy_roster_add`, 0x4538E0).
- **Hits:** `ball_damage_pushed` (0x443648) and 0x443790, which puts the ball on one of the
  model's points (`moby_point_position`, 0x437698). The health block at pvar +0x30 goes
  through 0x44F5E8 each frame (bleeding sparks as it falls, a slow loss after 300 frames
  of some state) and `enemy_take_hit` (0x44FCD0), which picks the reaction.
- **Dying:** `moby_killed` (0x4412D0) pays XP and bolts. 0x3154D8 hands the moby to the
  shared death list (0x271BC0, up to 64), which runs the death effect and then a callback.

## Where the attacks' points are [data, UYA NTSC, 2026-12-07]

The hits' balls and the shots leave from points of the models (`moby_point_position`), so
they move with the animation. Measured on Veldin's models as the kit plays their sequences
(joints composed from the root, unscaled), in each model's own axes from its origin: ahead,
left, up. The kit's numbers in `enemies.ron` come from these, and a disc test
(`openrac`'s `enemy_models.rs`) checks them against the models.

| Class | What | Point (joint) | Sequence, frame | Ahead, left, up |
|---|---|---|---|---|
| 0x16BD grunt | swing ball | 1 (18) | 12, frames 6 / 8 / 10 | (−0.07, 0, 0.37) / (0.25, 0, 0.28) / (0.15, 0, 0.28) |
| 0x16E4 gunner | lunge ball | 0 (57) | 3, frames 2 / 5 / 8 | (0.04, 0, 0.65) / (0.17, −0.02, 0.64) / (−0.01, −0.02, 0.67) |
| 0x16E4 gunner | the gun's hold | 1 (47) | 16, frame 1 | (1.00, −0.46, 0.67) |
| 0x1AA2 gun | muzzle | 0 | in the gun's axes | (0.24, −0.54, −0.13); on the gunner at frame 1: (1.49, −0.24, 1.00) |
| 0x1F02 beamer | stomp ball | 0 (22) | 8, frames 7 / 9.5 / 12 | (−0.49, −0.72, 0.42) / (−0.22, −0.74, 0.49) / (0.04, −0.79, 0.54) |
| 0x1F02 beamer | stomp ball | 1 (29) | 8, frames 15 / 16.5 | (0.16, 0.78, 0.09) / (0.02, 0.77, 0.06) |
| 0x1F02 beamer | first beam | 3 (107) | 4, frame 1 | (0.79, 1.61, 2.19) |
| 0x1F02 beamer | second beam | 2 (108) | 4, frame 31 | (0.90, −1.56, 2.18) |
| 0x18AD flyer | shots | 0 (103), 1 its mirror | 3, frames 0 / 2 | (0.35, ±1.94, 0.71) / (−0.85, ±1.95, 0.75) |
| 0x19B1 gunboat | muzzle | 0xB (22) | 0, and at rest | (2.75, 0, −1.10) |
| 0x19B1 gunboat | pitch's point | 0 (2) | 0 | (1.69, 0, −0.84) |
| 0x1AB4 picket | muzzle | 0xB | 0, its 18 ticks | from (2.68, 0, −1.10) kicking back to 2.24 ahead and forward again; 2.43 on the whole |

- The grunt's model is scaled by its size (1.25 to 1.5 on Veldin), its points with it.
- The beamer's feet are at its sides, so its stomp hurts only what stands beside or under
  it, not what is in front.
- The beamer's first beam leaves from its left hand, the flyer's first shot from its
  right (point 1).
- The kit's flyers and boats have their feet `flight.origin` under the model's origin
  (the flyer's 1.1, the boats' 1.34), so the boats' muzzles are 0.24 u over their feet.

## Class 5821, Veldin's grunt [code, data, UYA NTSC, 2026-11-30]

The melee enemy of Veldin's opening, also used on other levels: the code checks the level
number (0x1D545C; Veldin is 1) for levels 4, 7, 9, 0xC, 0xD, 0x10, 0x12 and 0x1D, and on
0xC, 0xD, 0x10 and 0x1D swaps in another class's model (0x1ED8 or 0x1BA0) while keeping
its own class number. The functions: `grunt_update` (0x34FC70), `grunt_pre_update`
(0x351E18), `grunt_init` (0x352328), `grunt_post_update` (0x352AA8), `grunt_on_death`
(0x352978), `grunt_alert_group` (0x352B58), `grunt_drop_out` (0x352F40), `grunt_remove`
(0x352C58), `grunt_sees_decoy` (0x353280).

### Numbers on Veldin [data]

The same in all 58 grunts' pvars:

| Pvar | Value | What |
|---|---|---|
| +0x30 | 1.0 | health (float); +0x34 the same as a half, 1 |
| +0x44 | 1 | damage of a swing (byte; +0x45, +0x46 copies) |
| +0x2D4 | 16 u | sight while calm (sub-mode 1) |
| +0x2DC | 32 u | sight otherwise; raised to twice the calm one where it is less |
| +0x2D0, +0x2D8 | 0x42 | what the target search takes for those ranges (not read) |
| +0x5D4 | 1.25–1.5, at random | its size, × the class's scale (class +0x24) |

On levels 4, 9 and 0x10, a set-up branch gives health 6 and damage 25 instead, scaled by
the per-level tables 0x2F1550 and 0x2F1730 when 0x417EA0 is true (not read).

### Set-up (`grunt_init`, on its first frame)

- Its size; its home (pvar +0x310) and a second point (+0x2F0), both where it stands.
- The walker: acceleration 0.00333 u/frame² (12 u/s²), top speed 0.0667 u/frame (4 u/s),
  turn acceleration 0.00349 rad/frame², top turn 0.105 rad/frame (360°/s).
- Up to eight mobys of classes 0x1BAF, 0x1BBE and 0x1E8D are hidden and kept (+0x3F0),
  and shown again while it lives (not read what they are).
- How it starts:
  - **Hidden** until spawned (state 0x12, sub-mode 7), if pvar +0x346, +0x47C or +0x344
    says so; the 38 grunts in state 0 in the image are waiting for this.
  - **Waiting for a trigger** (state 1, sub-mode 0), if pvar +0x334 names a moby.
  - Otherwise **wandering** (state 4, sub-mode 1, walk sequence 3), or **standing**
    (state 2) if pvar +0x340 is set.
  - Under a spawner (pvar +0x240), the spawner's class (0x19E1) takes it over.

### Each frame

1. `grunt_pre_update`: the first frame runs `grunt_init`. Outside the box from 2 to 1021 u
   on each axis it does nothing more. Below z 79 on Veldin with a spawner, it dies. The
   health block is updated, and a hit that kills goes to its death.
2. Every 8th frame, the target search: with the calm range in sub-mode 1 (and in sub-mode 7
   when pvar +0x344 is set), the other range otherwise, the height window 10 u, and its home as the
   centre.
3. The sub-mode's rules (below), then the state's.
4. `grunt_post_update`: the two timers +0x2E0 and +0x2E4 tick, the frames in the state
   count up, and 0x44EB78 runs with 2.5 (it sets the walker's +0x70 to 2.5 while the global
   0x1D5473 is set, else 1, and with its last argument calls 0x44B5C8 when that differs
   from +0x20; not read further).

### Sub-modes (+0x95): when it notices

| Sub-mode | Means | Rules |
|---|---|---|
| 0 | waiting for a trigger | When the moby in pvar +0x334 is triggered: wander (state 4, sub-mode 1, sequence 3). If its group was alerted first (pvar +0x2E8): thrown out (`grunt_drop_out`, state 0x13). |
| 1 | calm | On entering, a delay of 0–40 frames (pvar +0x2E6). With a target once the delay is out: **chase** (sequence 4, state 8, sub-mode 3), or run to the point in pvar +0x338 first (state 6) if it has one. Alerted by its group (+0x2E8) with no target: sub-mode 2, the timer +0x2E0 set to 480–600 frames. |
| 2 | alerted | A target: chase. When +0x2E0 runs out: calm again. |
| 3 | fighting | Without a target, a 1-in-30 chance each frame of giving up: wander (state 4, sequence 3) as alerted, for 780–900 frames. |
| 4 | under a gun's effect | The effect block at pvar +0x160 (kinds 1–4, each run by its own function, not read): when it says so, it dies; when it ends, chase or stand (sequence 0) for 580–600 frames. |
| 7 | hidden | When spawned (pvar +0x346) and its trigger is triggered and its delay out: it appears on the ground where it is, in sequence 0, with an effect (0x407180), standing (state 2, sub-mode 1). |
| 8 | watching | See state 0x15; once it has a target, standing (state 2, sub-mode 1). |

### States (+0x20): what it does

Sequence numbers are the class's; what each shows is inferred from where it is used.

| State | Does | Ends |
|---|---|---|
| 2 stand | holds still, facing its yaw | at the sequence's end: wander (sequence 3) unless pvar +0x340 |
| 3 | holds | at the sequence's end: chase (sequence 4) |
| 4 wander | walks to a random point 2–6 u from home, a new one each time it comes within 0.75 u, on the slow walker: acceleration 0.00153 (5.5 u/s²), top speed 0.025 u/frame (1.5 u/s), top turn 0.105; its body turns at most 0.0291 rad/frame (100°/s) | after 300–530 frames (pvar +0x330): stand, in idle sequence 1 or 2 at random |
| 5 | walks a curve: 3–4 u ahead after a turn of 60–80° either way, slow walker | a target within 110° of its facing, or the hero moving faster than 0.025 u/frame (0x1A4D54, taken as his speed; not checked): chase (sequence 4) |
| 6 | runs to the point in pvar +0x338 on the fast walker | there, or within 6 u of the target: chase |
| 8 **chase** | follows a path to the target (0x455E98, 0x455C88, 0x457440) on the fast walker: acceleration 0.00333 (12 u/s²), top speed 0.0667 u/frame (4 u/s), top turn 0.209 rad/frame (720°/s). On entering it draws an angle of up to 15° either way (pvar +0x308, used by the path code, not read), zeroed within 2.5 u of the target | within 1 u and 25° of facing (unless the hero's state type is 0x12), or touching its target when that isn't the hero (a 0.6 u ball at its middle, 0.6 u up): **swing** (state 10, sequence 12). The target more than 4 u above or below while the hero is on the ground, for a spawner's grunt on Veldin (pvar +0x478): a path through the level's jump links (state 0xF) |
| 10 **swing** | holds; on frames 6 to 10 of sequence 12, a 0.5 u ball at its point 1 hits for the swing's damage (pvar +0x44), pushing along its facing with strength 0.75 and lift 1 | at the sequence's end: state 0xC, sequence 6 |
| 0xC hop | after the swing (sequence 6, from keyframe 1): from frame 2 to 18 it moves back along its facing at 0.0844 u/frame (5 u/s; −0.0844 × its forward axis, `walker_push`), its height sprung toward 1 u above where it started to frame 12, then back down (0x445300) | at the end: one time in ten a taunt (state 0xD, sequence 9), else chase |
| 0xD taunt | holds | at the end: chase |
| 0xB, 0xE | look round (sequences 1 and 2), then walk on (state 5) | facing within 25° of the target, or the hero faster than 0.033 u/frame: chase. Entered from outside this function (not found) |
| 0xF | follows the path's links (jumps between ledges) | at its end: chase; held up 11 times (pvar +0x3A0 counts frames it moves under half its speed, and back down when it doesn't): chase |
| 0x13 thrown | falls: gravity 0.00272 u/frame² (9.8 u/s²), at most 0.45 u/frame (27 u/s) down, 1% drag a frame across; grows from 0.75 to its full size by 0.01 a frame | within 0.25 u of the ground: state 0x14 |
| 0x14 land | sequence 5 | at the end: chase (sequence 4) |
| 0x15–0x17 watching | turns to a moby of class 0x173B within 5 u playing its sequence 0x12; when it stops, sequence 9, then 0 | standing |
| 0x18–0x1A | a leap of 32 frames between two points, turning 90° over it, then a fall at up to 1 u/frame with a trail, its 1 u ball pushing what it meets (on the hero, 0x1A4DBE set to 60), until it is under the ground: removed. Entered from sub-mode 9, which this code never sets (not found) | |

`grunt_drop_out` (0x352F40) is how a dropship's grunts arrive: placed at a point with a
yaw, launched at 0.133 u/frame (8 u/s) along its facing and 0.1 ± 0.03 u/frame up, at
0.75 of its size, into state 0x13.

### Hit reactions [code, data; the speeds not traced]

The grunt uses the shared handler: `enemy_take_hit` (0x44FCD0) through 0x44FC98, with its
health block at pvar +0x30 (health, then its most as a half at +4) and its reaction block
at pvar +0x160 (pointed to by pvar +0x00 and +0x10). Other enemies built on the same code
differ only in these blocks' numbers.

- **The grade of a hit** (0 to 6): 4 if it kills; 3 if the damage is at least 0.75 of its
  most health (block +0x5C); 2 if at least 0.2 (block +0x58); 1, a flinch, for any other
  hit with a push; 5 and 6 for particular classes and callers. A hit by the wrench
  (class 0x47, the wrench's moby) gives at least 2. While it is reacting (sub-mode 4), a
  grade below 4 is ignored until the reaction reaches its phase 2 (block +0x1A), and
  always if block +0x75 is set.
- **The reaction** (`enemy_react`, 0x4503F8) puts it in the block's state (+0x10: 0x10)
  and sub-mode (+0x48: 4), plays the reaction's sequence over 3 frames, and launches it
  across along the push's ground direction and up by its height. The push is held to at
  least 1 across and 1 up, so every hit of 1 or less knocks the same. It turns to face
  back along the push. A flinch (grade 1) gets no reaction at all: `enemy_react` returns 0
  and `enemy_take_hit` sets no state.
- **Its sequence and launch** come first from the model (0x450D80; "Launches the models
  carry", below): one tagged with the grade's kind. Only without one are they the block's:
  +0x11, +0x12 or +0x16 for its sequence, and +0x1C (0.25 u/frame, 15 u/s) across and
  +0x20 (0.0167 u/frame) up, half of both for grade 2, three quarters for grade 3, one and
  a half for grade 5.
- **The flight** (`enemy_react_update`, 0x451430, run by sub-mode 4 through
  `enemy_effects_update`): its rise slows by block +0x24 a frame (0.00694 u/frame², 25
  u/s²), then falls by +0x28 (0.00972, 35 u/s²); its speed across eases toward 0.0167
  u/frame (1 u/s) by +0x2C (0.000556) a frame. The sequence's speed is set so that its
  frames +0x72 to +0x73 (11 to 17 for death) span the time in the air. On landing it
  slides, slowed by 10% a frame for 3 frames and then by +0x2C and +0x28 together to a
  stop, +0x28 itself falling 5% a frame for 6. Under 0.0183 u/frame for 60 frames, or at
  its sequence's end, the reaction is over. Outside the 2–1021 u box, or when the reaction is
  over, it reports back to `grunt_update`: chase or stand, or die (the death list).

### Launches the models carry [code, data, UYA NTSC; not traced]

The model's data (moby +0x24) has its sequence table at +0x48, and a sequence's +0x14 may
point to a record of how a hit throws whoever plays it (read by 0x450D80 on Veldin and
0x42A9F0 on the Crash Site). `enemy_take_hit`, `enemy_react`, this and
`enemy_react_update` are the same code, instruction for instruction but for addresses, on
Veldin, Florana, the sewers and the Crash Site:

| Offset | What it is |
|---|---|
| +0x00 | its kind: 0 for a grade 2 hit, 1 for grade 3 (each falls back on the other), 3 a kill, 4 grade 5, 5 grade 6 |
| +0x01 | copied out when not 0 (1, 2 and 4 among them) [not read] |
| +0x04 | its speed across eases by this, u/s² (block +0x2C) |
| +0x08, +0x0C | launched across and up, u/s (+0x1C, +0x20) |
| +0x10, +0x14 | rising and falling, u/s² (+0x24, +0x28) |
| +0x18, +0x1C | the frames that span its time in the air |

Of several of a kind one is drawn at random. Each number but the fall's is drawn within
10–15% either way. The enemies read so far that have them:

| Class | Sequence | Kind | Across, up | Rise, fall | Ease | Frames |
|---|---|---|---|---|---|---|
| 0x16BD grunt | 6 | 0 | 5, 4 | 20, 30 | 8 | 13–24 |
| 0x16BD grunt | 7 | 3 | 19.3, 7 | 25, 43 | 72 | 11–16 |
| 0x16BD grunt | 8 | 3 | 14.4, 9 | 25.9, 51 | 25 | 10–17 |
| 0x16E4 gunner | 7 | 0 | 7.75, 7 | 34.5, 46 | 6 | 4–11 |
| 0x16E4 gunner | 0 | 3 | 19, 7 | 24, 43 | 62 | 11–16 |
| 0x16E4 gunner | 1 | 3 | 14, 9 | 26, 51 | 25 | 10–17 |
| 0x18A2 beamer | 10 | 0 | 8.7, 7 | 32, 38 | 20 | 8–15 |
| 0x16AD thrower | 24 | 0 | 13, 1 | 10, 45 | 25 | 4–14 |
| 0x16AD thrower | 25 | 1 | 25, 7.1 | 32, 55 | 120 | 7–10 |
| 0x16AD thrower | 26 | 3 | 27.7, 12.3 | 25, 77 | 81 | 9–15 |
| 0x19DB stinger | 0 | 4 | 15, 8 | 20, 60 | 35 | 0–0 |
| 0x16CB (boss) | 6 | 0 | 7, 4 | 30, 35 | 0 | 4–7 |
| 0x16CB (boss) | 7 | 1 | 8, 4 | 20, 50 | 0 | 4–7 |
| 0x1B5F big crawler | 5 | 0 | 6, 5 | 10, 45 | 22 | 7–14 |
| 0x1625 trooper | 16 | 0 | 0, 0 | 0, 0 | 0 | 2–7 |
| 0x1625 trooper | 17 | 1 | 12, 0 | 7, 20 | 8 | 5–13 |
| 0x1C08 heavy | 6 | 0 | 0, 0 | 0, 0 | 0 | 0–0 |

The plant (0x16FA) has an empty one on 16. The kit takes each kind's (`React`'s
`hit_launch`, `big_hit_launch` and `die_launches`), without the draw, and brakes a landed
body in one step. Its beamer, drawn as 0x1F02, keeps the block's: that model's own isn't
read.

### Death

- `grunt_on_death`: `moby_killed` (XP and bolts), unless pvar +0x47C; on levels 4, 0xC and
  0x12 a count of kills of some kinds opens something after 20 or 25 (0x456960).
- `grunt_alert_group`: every grunt in its moby group (+0x21) is alerted (pvar +0x2E8), and
  every 0x16E4 or 0x16E5 gets pvar +0x2F8.
- Then the shared death list (0x3154D8), whose callback `grunt_remove` either frees it,
  hides it for a respawn (state 0x12, sub-mode 7, with pvar +0x47C), or hands it back to
  its spawner.

### Not read yet

- The health block's own rules (0x44F5E8: which states lose health slowly, the sparks);
  what byte +0x01 of a model's launch record does; the gun effects' kinds 1–4 in the reaction block (+0x18, run by 0x445F50, 0x446E68,
  0x446A00, 0x446480); the end of `enemy_react_update` (from 0x4518A0).
- The path functions (0x455E98, 0x455C88, 0x457440, 0x455FB8, 0x4560C8) and what pvar
  +0x2D0's 0x42 selects in the target search.
- What the walker's +0x70 (0x44EB78) and the global 0x1D5473 are, and the contact test
  (0x3F9498).
- Its sounds and effects (none called directly by the update: they may be in the class's
  sequences or the shared functions).
- A trace to check the walker's numbers and the swing's timing in play: `uyantsc-veldin-
  play.p2s` has two grunts near the start (`docs/re-setup.md`, the ledge and death rows).

## Class 5860, Veldin's gunner [code, data, UYA NTSC, 2026-12-01]

The grunt's armed kin: the same engine pieces (sub-modes, walker, target search, hit
reactions) with a gun it fires at close range, and a lunge where the grunt swings. Its
functions: `gunner_update` (0x353358), `gunner_pre_update` (0x355210), `gunner_init`
(0x3554D8), `gunner_post_update` (0x355A58), `gunner_on_death` (0x355A00),
`gunner_alert_group` (0x355AE0), `gunner_drop_out` (0x355E18), `gunner_remove` (0x355948,
through 0x3559E0 from the death list), `gunner_gun_glint` (0x356020). Its shot is class
0x1B3C (`enemy_blaster_shot_spawn` 0x3CBFB8, `enemy_blaster_shot_update` 0x3CBEB8). The
names are ours.

### Numbers on Veldin [data]

Twelve in the image, all with the same pvars (records 0x460 bytes apart): eight in a row at
z 326.9, dead or not yet dropped (state 0xFD), and four in state 3, waiting for their
trigger moby (pvar +0x344, class-500 moby numbers 0x1F2 and 0x1F3).

| Pvar | Value | What |
|---|---|---|
| +0x30 | 3.0 | health; +0x34 the same as a half |
| +0x44 | 1 | damage of a shot (byte); the lunge's damage is a constant 1 |
| +0x2E4 | 16 u | sight while calm (sub-modes 1 and 4) |
| +0x2EC | 32 u | sight otherwise |
| +0x2E0, +0x2E8 | −1 (one has 0x1A and 0x18) | what the target search takes for those ranges (not read) |
| +0x320 | where it stands | home: the centre of its search and wander |

Its size is its class's (scale 0.208), not drawn at random; half are mirrored (+0x34
0x8000 at random).

### Set-up (`gunner_init`, on its first frame in state 0)

- Home (+0x320) and a second point (+0x300) where it stands; an angle of up to 20° either
  way (+0x318) that its path to a target is offset by.
- The walker: acceleration 0.00222 u/frame² (8 u/s²), top speed 0.0833 u/frame (5 u/s),
  turn acceleration 0.00349 rad/frame², top turn 0.105 rad/frame (360°/s); facing
  tolerance 20° (+0xA0), arrival 0.5 u (+0xA4).
- The reaction block (pvar +0x160) as the grunt's (launch 0.25 u/frame across and 0.0167
  up, rise slowed 0.00694 and fall 0.00972 a frame², the drift's ease 0.000556; grades at
  0.2 and 0.75 of its most health), its state 0x1B and sub-mode 7. Its death sequence is
  0 or 1 at random (block +0x16), its flight timed to frames 10–19 or 11–17.
- On Veldin (level 1, or 0x60) it gets its gun: a moby of class 0x1AA2 (pvar +0x360), which
  each frame takes the matrix of the gunner's model point 1 (0x44CB08, `moby_hold_on_point`).
  Off Veldin it has no gun, and fights only with the lunge.
- How it starts: under a spawner (pvar +0x250 > 0), class 0x19E1's code takes it over; for
  a dropship (+0x350), hidden in state 0x18; with no trigger (+0x344 = −1), wandering
  (state 7, sub-mode 1, sequence 0x12 from a random keyframe); else waiting (state 3,
  sequence 5).

### Each frame

1. `gunner_pre_update`: the first frame runs `gunner_init`. Its gun follows point 1. The
   health block is updated and `enemy_take_hit` run; a hit alerts its group
   (`gunner_alert_group`: its class and 0x16E5 get +0x2F8, the grunts +0x2E8). An
   instant kill (+0x5E) goes straight to its death.
2. Every 8th frame the target search, from home, height window 10 u: the calm sight in
   sub-modes 1 and 4, the other otherwise.
3. The sub-mode's rules, then the state's.
4. `gunner_post_update`: timers +0x2F0 and +0x2F4, frames in the state, 0x44EB78 (2.5,
   as the grunt's), and, with a gun, its glint (a lens flare of 0.4 by 0.3 at
   its point 0 while the camera looks down its barrel).

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 waiting | When its trigger moby is triggered: wander (state 7, sub-mode 1). Alerted by its group first (+0x2F8): dropped in (`gunner_drop_out`: placed with a yaw, at 0.75 of its size and growing back by 1 a frame, state 0x19) |
| 1 calm | On entering, a delay of 0–40 frames (+0x2F6). With a target once it is out: **chase** (state 0xB, sub-mode 3, sequence 0x13, blend 10), or follow the path in +0x348 first (state 0xA). Alerted with no target: sub-mode 2 for 480–600 frames |
| 2 alerted | A target: chase. The alert out: calm |
| 3 fighting | Without a target, at once (after the sub-mode's first frame): wander alerted (state 7, sub-mode 2, sequence 0x12) for 780–900 frames |
| 7 reacting | The reaction's flight; when over, chase or stand alerted (state 9, sub-mode 2) for 580–600 frames; dead, or 120 frames in with no health: its death |

### States (+0x20)

States 2, 3, 9 and 0xF have no rules: it stands while the sub-mode decides.

| State | Does | Ends |
|---|---|---|
| 7 wander | as the grunt's: a point 2–6 u from home, a new one within 0.75 u, its body turning at most 0.0291 rad/frame (100°/s), on the slow walker (0.0025 u/frame², 9 u/s²; 0.025 u/frame, 1.5 u/s; turn 0.00126 rad/frame², top 0.105) | after 300–530 frames: state 6, sequence 0xB |
| 6 look | holds | at the end: wander |
| 8 | the grunt's state 5: a curve of 3–4 u after a turn of 60–80° | a target within 110°, or the hero fast: chase |
| 0xA | follows the path in +0x348 on the fast walker | within 5 u of the target: aim; the path's end: chase |
| 0xB **chase** | toward the target (a path offset by +0x318, as the grunt's) on the fast walker: 0.00222 u/frame² (8 u/s²), 0.0833 u/frame (5 u/s), turn 0.00698 rad/frame², top 0.209 (720°/s) | in order, each overriding the last: within 2.5 u and 20° of facing, the **lunge** (state 0x10, sequence 3, blend 10); with its gun, within 7 u and 20°, **aim** (state 0xC, sequence 0xF, blend 10), so on Veldin the lunge never starts from here; more than 5 u above or below, the jump links (state 0x17) |
| 0xC aim | turns to face the target (walker 0.139 u/frame², turn 0.00126, top 0.105), its sequence at 0.6 speed | at the end: fire (state 0xD, sequence 0x10, blend 4) |
| 0xD **fire** | holds; when sequence 0x10 reaches frame 1, one shot (below), sound 8, and the sequence slows to 0.5 | at the end, with a shot fired: lower (state 0xE, sequence 0x11, blend 10) |
| 0xE lower | holds | at the end: chase |
| 0x10 **lunge** | from frame 2 to 10 of sequence 3, forward at 0.125 u/frame (7.5 u/s) along its facing, its height sprung toward 0.5 u over where it started; past frame 2 a 0.75 u ball at its point 0 hits for 1, push 0.75 (0x443790) | at the end: state 0x12, sequence 4 |
| 0x12 step back | to frame 7, back at 0.143 u/frame (8.6 u/s), held to the ground | at frame 10: hop (state 0x14, sequence 6 from keyframe 1, blend 4) |
| 0x14 (and 1) hop | from frame 4 to 18 back at 0.0714 u/frame (4.3 u/s), its height sprung toward 0.75 u over its start to frame 12, then to the ground | at the end: chase |
| 0x11 | a dash along its facing at 0.0833 u/frame, slowing by 0.004 a frame from frame 15 | then state 0x13. Entered from outside (not found) |
| 0x13, 0x15, 0x16 | hold, then chase or (0x16) the curve | |
| 0x17 | the jump links, as the grunt's 0xF | |
| 0x19 dropped | falls (0x458F98) and grows to its size | landed: chase |

A frame is 2–3 ticks of a sequence: sequence 3's 10 frames last 27 ticks, sequence 0x10's 7
frames 18 (`openrac-tool moby --sequences`).

### The shot (class 0x1B3C)

`enemy_blaster_shot_spawn` (0x3CBFB8; damage, owner, from, velocity, −, lifetime) makes a
moby of class 0x1B3C at the gun's point 0 with four trail effects and three glows (0x467DA8,
0x46D570). Aimed at the hero, its velocity is toward his middle (0x1A4CB0) at 0.333
u/frame (20 u/s); at anything else it is the whole way there, in one frame. Each frame
(`enemy_blaster_shot_update`) it moves by its velocity, tests what it passed (0x3CC220),
and after 20 frames (0x1DF0E8) bursts (0x3CC4F0). So it reaches about 6.7 u, a little
past the 5–7 u it fires from.

### Death

`gunner_on_death`: its gun is freed, then `moby_killed` (XP and bolts). The death list's
callback frees it, or hands it back to its spawner.

### Sequences (class 0x16E4, 20)

| Sequence | Ticks | Use |
|---|---|---|
| 0, 1 | 60, 60 | death (block +0x16, at random); 0 also the block's reaction below a kill (+0x11) |
| 3 | 27 | lunge |
| 4 | 60 | step back |
| 5 | 78 | waiting |
| 6 | 60 | hop back |
| 0xB | 184 | look round |
| 0xF, 0x10, 0x11 | 32, 18, 44 | aim, fire, lower |
| 0x12, 0x13 | 80, 72 | walk, run |

### Not read yet

- The trail and glow
  effects of the shot and what it does on hitting (0x3CC220, 0x3CC4F0), the drop's fall
  (0x458F98), states 0x11 and 0x17, the path code, and the 0x16E5 class its group alert
  names.

## Class 6306, Veldin's beamer [code, data, UYA NTSC, 2026-12-01]

A big one (its mesh 3.77 u tall at its class's scale, 0.2027) that walks up to its target
and, standing, casts two beams of energy from its hands, one after the other; walking, its
body hurts what it walks into. The name is ours. The same class is used on other levels:
the code checks the level number for levels 1, 4, 9, 0xC, 0xD, 0x10, 0x12, 0x1A, 0x1D and
0x45, and on Veldin swaps in class 0x1F02's model (`moby_set_class`, 0x442F20) for the
ones with pvar +0x3C0 set (the **Veldin variant**; elsewhere 0x1ED9 or 0x1F03). The
functions: `beamer_update` (0x39F150), `beamer_pre_update` (0x3A1C78), `beamer_init`
(0x3A2258), `beamer_post_update` (0x3A2A38), `beamer_die` (0x3A2820), `beamer_remove`
(0x3A2780, through 0x3A2FD8 from the death list), `beamer_alert_group` (0x3A2BD8),
`beamer_hide` (0x3A30C8). Its beam is class 0x1939 (`beamer_beam_spawn` 0x3A8890,
`beamer_beam_update` 0x3A81F0, drawn by 0x3A8998), with a flash of class 0x18F3 at the hand
(`beamer_flash_spawn` 0x3A7568, `beamer_flash_update` 0x3A7510, 6 frames). The classes'
updates are found in the level's table of (class, update, …) triples (0x2F6xxx in the
image).

### Numbers on Veldin [data]

Eighteen in the image (pvars 0x4B0 apart); at the save's start two stand in a fight with
the rangers (class 0x1AE6), one casting and one winding up, a third has the hero as its
target, four wait in a row at z 100 for a spawner (+0x240, +0x244) and two are hidden
(state 0x10). Six have yet to run `beamer_init`.

| Pvar | Value | What |
|---|---|---|
| +0x30 | 5.0 | health; +0x34 the same as a half |
| +0x44 | 2 | damage of a beam (byte); at least 5 for one without the variant |
| +0x2D4 | 16 u (one 24) | sight while calm (sub-mode 0) |
| +0x2DC | 32 u | sight otherwise |
| +0x3C0 | 1 in 17 of 18 | the Veldin variant (its model, colours and beams, below) |
| +0x3A8 | 1 in 9 | it stays where it stands rather than wander (state 2) |
| +0x3B0 | a point (most) | the level point it fights from (states 10 and 0xE); −1 none |
| +0x380 | where it stands | home, set by `beamer_init` |

### Set-up (`beamer_init`, on its first frame in state 0)

- Half are mirrored (+0x34 0x8000, at random); its size is its class's.
- Home (+0x380) and its yaw (+0x420) are where it stands.
- The walker: acceleration 0.00778 u/frame² (28 u/s²), top speed 0.1 u/frame (6 u/s), turn
  acceleration 0.01396 rad/frame² (2880°/s²), top turn 0.419 rad/frame (1440°/s); facing
  tolerance 20° (+0xA0), arrival 0.5 u (+0xA4); gravity 0.00272 u/frame² (+0x9C). The same
  walker serves its wander, its chase and its walks.
- The reaction block (pvar +0x160): its state 0xF (+0x10), sequence 5 for hits below a
  kill (+0x11, +0x12), no launch (its speeds +0x1C–+0x2C stay 0, so a hit doesn't throw
  it), grades at 0.2 and 0.75 of its most health, death sequence 0 or 9 at random (+0x16).
- Up to eight mobys of classes 0x1BAF and 0x1E8D are found and kept (+0x3F0) to be shown
  or hidden with it.
- How it starts: under a spawner (+0x240 > 0), class 0x19E1's code takes it over; hidden
  (+0x3B4) in state 0x10 sub-mode 6, or hidden for a later respawn (+0x41C, `beamer_hide`);
  with a trigger (+0x3AC) and +0x2F8 of 0, waiting (state 1, sub-mode 5, sequence 0); else
  standing (state 2, sub-mode 0, sequence 0), or on its path (+0x2F8 not −1: state 4,
  sequence 8).

### Each frame

1. `beamer_pre_update`: the first frame runs `beamer_init`. A level point it fights from
   that is more than 4 u above it is dropped. `enemy_take_hit`: a hit plays sound 6,
   alerts its group (`beamer_alert_group`: the same class in its group get +0x2E8) and,
   when big (more than 1), bursts the beams it holds. The health block is updated; it signs
   up as a target (`enemy_roster_add`, 3; 5 while turned). Every 8th frame the target
   search, from where it stands, height window 10 u: the calm sight in sub-mode 0, the
   other otherwise. A level area (+0x410) with the hero inside makes him its target at
   once (+0x418).
2. The sub-mode's rules, then the state's.
3. `beamer_post_update`: each beam it holds (+0x2F0, +0x2F4) takes the place of its hand
   (model point 2 for the first, 3 for the second), so the beam stays in its hand as the
   hand moves; a beam gone, or another class's, is let go. Timers +0x2E0 and +0x2E4,
   frames in the state, and 0x44EB78 (2.5, as the grunt's).

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 calm | On entering, a delay of 0–30 frames (+0x2E6). A target (or the moby it guards, +0x3C8, dying): when the delay is out, **chase** (state 7, sub-mode 2, sequence 8, blend 6–10), or first walk a path (+0x2EC, state 9), or go to its point (+0x3B0, state 10) or the nearest of a group of points (+0x3D0, state 0xB). Its group alerted (+0x2E8): state 5, sub-mode 1, alert 480–600 frames |
| 1 alerted | A target: as calm's. Its alert (+0x2E0) out: stand calm (state 2, sub-mode 0) |
| 2 fighting | No target, not on the sub-mode's first frame, not casting (state 0xE): a chance of 1 in 30 a frame to give up, walking home (state 6, sub-mode 1, sequence 8) and alert for 580–600 frames |
| 3 | its path's version of calm: as calm's, with a delay of 0–40 |
| 4 reacting | The reaction (`enemy_effects_update`). No health, or the reaction done with it dead: its death (below). The reaction over: a target, chase (or its point); none, stand alerted (state 2, sub-mode 1, sequence 0) for 580–600 frames |
| 5 waiting | Its trigger moby triggered (+0x3AC, moby +0xBE & 4): stand (state 2) |

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 2 stand | holds | at the sequence's end, unless it stays put (+0x3A8 with no path): wander (state 3), or its path (state 4), sequence 8, blend 10 |
| 3 **wander** | a point 6–9 u from home a random way (kept inside its level area +0x2FC, else home), a new one within 0.75 u; its body turns to the way (`angle_approach`: 0.00291 rad/frame², 600°/s²; top 0.105 rad/frame, 360°/s) and it walks | after 400–530 frames (+0x3A4): stand, sequence 2, blend 15 |
| 4 | walks its path (+0x2F8) from its nearer end | the end: stand, sequence 2 |
| 5 | holds (alerted by its group) | by the sub-mode |
| 6 home | walks home | within 0.75 u: stand, sequence 1, blend 10 |
| 7 **chase** | follows a path found to its target (0x455E98, 0x455C88) on the walker. While it plays sequence 8, its body hurts: from frame 7 to 12 a 0.5 u ball at its point 0, past frame 15 one at its point 1, each a hit of 1, push 1 (`ball_damage_at_point`) | its target within 10 u across the ground and within 16° of its facing, or stuck (+0xF0 at least 5): **wind-up** (state 0xC, sequence 3, blend 10). On level 4, both it and the hero within 20 u of one spot (479.4, 888, 117.2): the wind-up |
| 8 | the chase straight at its target (the point isn't read: the decompiler drops the argument), with the balls at frames 15–33 and past 45 (beyond sequence 8's 17.5 frames, so in practice none) | as state 7's |
| 9 | walks a path (+0x2EC) | at its end, or within 8 u of its target: chase, or its point |
| 10 | goes to its level point (+0x3B0; the level's points at 0x1E0180, 0x80 bytes each, the place at +0x30) by a found path | within 0.5 u: faces its target (`walker_face`), within 16° the wind-up (blend 10–15) |
| 0xB | as 10, for the nearest good point of a group (+0x414 or +0x3D0; the level's groups at 0x1DFCCC, 0x30 bytes each, the count at +0x32, the list at +0x40) | within 1 u: as 10 |
| 0xC **wind-up** | holds (`walker_hold_here`); sequence 3 at a speed of 0.8–0.9, drawn again each frame; from frame 12, sparks at both hands (points 2 and 3). In a group (+0x21) while another of it casts (moby +0xBC), waits (state 0xD, sequence 0); else marks its group (0x442AA8, 1) | at the end: speed 1, **cast** (state 0xE, sequence 4, blend 2–6), keeping its target (+0x3DC) |
| 0xD | holds | its group free: the wind-up again (blend 6) |
| 0xE **cast** | holds; turns its aim to the target (+0x368, the way to it against its yaw, flipped when mirrored). At frame 1 of sequence 4, a beam from its point 3 (+0x2F4); at frame 31 one from its point 2 (+0x2F0), clearing its group's mark; each with a flash at the hand. Sparks at point 2 until frame 31 | at the end: with no point to fight from (+0x3B0 −1), chase straight (state 8, sequence 8, blend 10); at its point (within 0.5 u), face the target and, within 16°, the wind-up again (blend 18–23); away from it, state 10 |
| 0xF | holds: a hit's reaction (sequence 5) | by sub-mode 4 |
| 0x10 | hidden until shown | |
| 0x11 dropped | grows from nothing to its size and fades in, then falls (`walker_drop`) | landed: sound 0xC, stand (sequence 0) or its path |

Sequence 4's frames are about 2.2 ticks each (54 frames in 120 ticks), so the beams leave
about 2 and 69 ticks in; sequence 3's 15 frames last 40 ticks at speed 1, about 47 at its
0.85.

### The beam (class 0x1939)

`beamer_beam_spawn` (0x3A8890; damage, owner, velocity, hand, variant) makes a moby of class
0x1939 whose pvars are its velocity (+0x00, its w the variant), its tip (+0x10, its w a
width), the hand it leaves (+0x20) and its damage (+0x30). [data: a live beam in the image,
7 frames old: the tip 0.4 wide, the velocity 0.25 u/frame long, aimed at its ranger's middle
from 2.2 u up.]

- **Aim:** the target's middle: the hero's at 0x1A4CB0 (his feet + 0.5 u, [data]), less
  4 u for the Veldin variant, or another moby's place plus its height (its damage record
  +0x10, `moby_damage_record`; 0.5 without). The rise to it is capped at 1.134 u, then
  `vec_set_length` makes it 0.667 u/frame (40 u/s), or 0.25 (15 u/s) for the variant.
  So the variant's beams at the hero go into the ground before him, short of him unless
  he is near or below.
- **Each frame** (`beamer_beam_update`): one more frame; for 30 frames (20 when its
  damage is below 2) its width grows by 0.015 to 0.4 (it starts at 1, so it is 0.4 at
  once), then shrinks by 0.015 a frame and at 0 it bursts and is freed: about 57 frames
  in all. The tip moves by its velocity. With the Refractor up in his hand (0x366240),
  the hero can't be hit by it, and a line from the hand to the tip that crosses its
  sphere is cut there (0x3662F8) and charges it (0x3666A8; `weapons.md`, "The
  Refractor"). Then `coll_line` from the hand to the
  tip, carrying a hit of its damage (flags 0x10), hurts what it crosses, every frame it
  crosses it, and ends it: on a surface whose normal is at least 25° above level the tip
  moves to the hit, so the beam lies on the ground; on a wall the tip's height eases
  toward the hit's (0x4450C0, 0.5). If its owner's record allows (+0x2F clear), the line
  is tested again at a quarter of its damage for other enemies (0x10000).
- Sparks along it each frame, blue (0x202080, 0x2040DD), or green (0x208020, 0x20DD40)
  for the variant on Veldin.

### Death

With no health in sub-mode 4: its group's mark cleared, an explosion (`explosion_spawn`)
at its point 4 + 1 u up, and `beamer_die`: on levels 4, 0xC and 0x12 kills by some
classes count toward the level's goals; sound 0xB, it breaks into its pieces (0x44F090,
the variant's as class 0x1F02), and `moby_killed`. Then `beamer_remove`: back to its
spawner, hidden for a respawn (+0x41C), or freed. So a kill shows no death sequence.

### Sequences (class 0x1F02, as 0x18A2's, 12)

| Sequence | Ticks | Use |
|---|---|---|
| 0 | 120 | standing, waiting (state 0xD); a death (block +0x16) |
| 1 | 240 | home again |
| 2 | 240 | standing after a wander or a path |
| 3 | 40 | wind-up |
| 4 | 120 | cast |
| 5 | 70 | a hit below a kill |
| 8 | 40 | walk (wander, chase, paths) |
| 9 | 158 | a death (block +0x16) |
| 6, 7, 10, 11 | 60, 90, 70, 60 | not played by its update |

### Not read yet

- What sets the variant (+0x3C0) and the moby +0xBC its group's turns read, the classes
  0x1BAF and 0x1E8D it shows and hides, the path finding (0x455E98, 0x455C88), the level
  areas (+0x410, +0x2FC), the beam's draw (0x3A8998) and the width's part in its hit, the
  pieces' break (0x44F090), the spawner (class 0x19E1), and a trace of its timings.

## Class 6317, Veldin's flyer [code, data, UYA NTSC, 2026-12-01; not traced]

A flying one (its mesh 4.3 u wide, from 1.1 u below its middle to 1.6 above, at its class's
scale, 0.1517) that closes in, hovering, and fires slow shots from its two points 1 and 0 in
turn; flying a route, it can drop grunts. The name is ours. Its code sits beside the
beamer's and shares its helpers. Elsewhere it wears class 0x1EDA's model (levels 0xC, 0xD,
0x10, 0x1D, 0x45) or 0x1F08's (with the global 0x14275C set); on Veldin its own. The
functions: `flyer_update` (0x3A3228), `flyer_pre_update` (0x3A4B78), `flyer_init`
(0x3A4E70), `flyer_post_update` (0x3A5340), `flyer_die` (0x3A5210), `flyer_remove`
(0x3A5118), `flyer_alert_group` (0x3A5430), `flyer_hide` (0x3A5800). Its shot is class
0x18F6 (`flyer_shot_spawn` 0x3A7C18, `flyer_shot_update` 0x3A76C8, drawn by 0x3A7D20), with
the beamer's flash (class 0x18F3) at the point it leaves.

### Numbers on Veldin [data]

Three in the image, in a row at z 100 (x 172–180), waiting for a spawner (state 0xFD;
+0x240 −1, two chained by +0x244), `flyer_init` already run. Health 4 (+0x30; +0x40 0.75).
The shot's damage byte (+0x44) is 0 in all three. Neither `flyer_init` nor the hiding
`flyer_init` hands it to (class 0x19E1's interface 0x2AF318, whose first entry 0x326F30 only
sets state 0xFD and hides it) writes +0x44 or +0x398, so they are the level's pvars:
Veldin's flyers' shots hurt for 0, unless a script sets it [not seen]. Sights 16 u calm (+0x2D4) and 32 otherwise (+0x2DC). Its hover height (+0x398)
is −1, which turns the height control off (below); +0x390 (8) is its speed along a route in
u/s; +0x35C (10) the frames between drops. Its walker and its height in the air:

| Use | Acceleration | Top speed | Turn acceleration | Top turn |
|---|---|---|---|---|
| set-up, chase, home, approach routes | 0.00167 u/frame² (6 u/s²) | 0.133 u/frame (8 u/s) | 0.00698 rad/frame² (1440°/s²) | 0.209 rad/frame (720°/s) |
| wander | 0.000833 (3 u/s²) | 0.0667 (4 u/s) | 0.00698 | 0.209 |
| its route (state 3) | 0.00167 | 0.0667 | 0.00698 | 0.209 |
| routes 8 and 9 | 0.005 (18 u/s²) | +0x390 / 60, or 0.133 | 0.00698 | 0.209 |
| to a group's point (0xB) | 0.00167 | 0.133 | 0.00776 | 0.262 (900°/s) |

Its height (`approach_eased`, 0x445300): toward the ground under it
(`ground_height_below`, 0x443140, a line down from 0.5 u above it) plus +0x398, at
0.00698 u/frame² (25 u/s²) up to 0.209 u/frame (12.6 u/s), only while +0x398 is 0 or
more. `flyer_init` sets the walker's flag 4 (pvar +0xA8, the walker's +0x38), which skips
its ground and gravity (0x4577D0), and not 0x400, which would steer and measure in three
dimensions (0x40BFB0 for 0x40BFE8): so it flies level, and with +0x398 at −1 it holds the
height it starts at. Its body turns in the wander at most 0.0291
rad/frame (100°/s), by 0.00175 rad/frame².

### Each frame

1. `flyer_pre_update`: the first frame runs `flyer_init` (home +0x320 and its yaw +0x3AC
   where it is; its size its class's; the walker; health 4 if unset; the reaction block's
   state 0x11 and sequence 4 for hits below a kill; how it starts: a spawner's, hidden
   (`flyer_hide`, +0x3A8), or standing (state 2, sequence 0), waiting (+0x310: state 1) or on
   its route (+0x300: state 3)). `enemy_take_hit`: sound 3 and its group alerted
   (`flyer_alert_group`: +0x2E8 on its class in its group). The health block; signed up as a
   target (3; 5 turned); every 8th frame the target search (height window 10).
2. Its engine's sound loop (sound 1, 4) is kept playing.
3. The sub-mode's rules, then the state's.
4. `flyer_post_update`: timers +0x2E0 and +0x2E4, frames in the state, 0x44EB78 (2.5,
   as the grunt's), and a bob and sway from globals (0x44B860,
   0x44B920; 0x1DE32C–0x1DE33C) [not read].

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 calm | On entering, a delay of 0–30 frames. A target (or its guarded moby, +0x39C, dying), the delay out: **chase** (state 6, sub-mode 3, sequence 2, blend 10), or first fly a route (+0x2FC: 8; +0x348 or +0x34C: 9), go to its point (+0x314: 10) or a group's (+0x3A0: 0xB), or drop in (+0x344: 0xE). Its group alerted: state 4, sub-mode 2, alert 480–600 |
| 1 | A target: chase, or its point |
| 2 alerted | A target: chase. Its alert out: state 1, sub-mode 0 |
| 3 fighting | No target, after the sub-mode's first frame, not on route 8: home (state 5, sub-mode 2, sequence 0), alert 580–600 |
| 4 reacting | The reaction (`enemy_effects_update`). Dead: its engine stopped, sound 2, `flyer_die` (on levels 0xC and 0x12 kills count toward goals; its pieces, 0x44F090; `moby_killed`), an explosion at its place (`explosion_spawn`), `flyer_remove`. The reaction over: a target, chase (or its point); none, stand alerted (state 4, sub-mode 2, sequence 0) for 580–600 |

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 1 | holds, facing its yaw (0x457708) | at the sequence's end (unless held by +0x310 with no route): state 2, sequence 0, blend 10, or its route (state 3) |
| 2 **wander** | a point 9–11 u from home a random way (kept in its area +0x304), a new one within 0.75 u; turns to it and flies, at its height | after 700–830 frames: state 1, sequence 1, blend 15 |
| 3 | its route (+0x300) | the end: state 1 |
| 5 home | flies home | within 0.75 u: state 1, sequence 1 |
| 6 **chase** | flies at its target (walker_step to +0x220) at its height | within 12 u of it across the ground (0x40BFE8), whatever its facing: **attack** (state 0xC, sequence 3, blend 10) |
| 7 | as 6 | within 8 u: attack |
| 8 | its route (+0x2FC) at +0x390 u/s | the end, or within 5 u of its target: chase, or its point |
| 9 | its approach route (+0x348), then its drop route (+0x34C); on the drop route, every +0x35C frames, while between its areas +0x350 and +0x354, one of up to ten grunts (+0x360, moby numbers) is dropped (class 0x16BD's own code, its first entry) where it is | the route's end: chase, or its point |
| 10 | to its level point (+0x314) at the point's height | within 0.5 u: faces its target (`walker_face`), within 18° the attack |
| 0xB | to the best of a group's points (as the beamer's) at its height | within 1 u: faces, within 16° the attack |
| 0xC **attack** | holds at its point's height if it has one; faces its target. Each time sequence 3 comes round to frame 0 (`anim_frame_reached`), a shot from its point 1, then 0, then 1, then 0 (+0x394 counts 4 down) | the fourth shot fired and the sequence ended, with no point: hover (state 0xD, sequence 2, blend 3) |
| 0xD hover | holds for 45–75 frames | chase (sequence 0, blend 5), or a group's point |
| 0xE drop in | shown; falls from 10 u above home to it over a set time (0x1DE2F8 frames) | chase, or the drop route |

So it fires every 60 ticks (sequence 3's 26 frames), the first at once after the blend,
four in about 3.2 s, then hovers 0.75–1.25 s.

### The shot (class 0x18F6)

`flyer_shot_spawn` (0x3A7C18; damage, owner, velocity, from, turned) makes a moby of class
0x18F6 at the point: its velocity the way to its target's place (+0x220) at 0.25 u/frame
(15 u/s, `vec_set_length`), its damage the flyer's +0x44. Each frame (`flyer_shot_update`):
two sparks circle it (an angle stepping 0.25 rad a frame, 0.25 u out, blue 0x202080); it
moves by its velocity, `coll_line` from where it was carrying its hit (flags 0: anything).
Meeting the world it bursts with a blast of 0.6 u (0x3FB1D0, a push of 3 along its way);
meeting another moby than its owner, a push of 1.5; either way it ends (an explosion of
0.25, state 1, freed). After 240 frames (16 s, 60 u) it bursts where it is, a 0.6 u ball
hurting for its damage (`ball_damage_pushed`).

### Sequences (class 0x18AD, 5)

| Sequence | Ticks | Use |
|---|---|---|
| 0 | 120 | flying (wander, home) |
| 1 | 180 | holding (state 1) |
| 2 | 60 | chase and hover |
| 3 | 60 | attack (a shot each time round) |
| 4 | 120 | a hit below a kill (block +0x11) |

### Not read yet

- Whether a script sets its shot's damage (+0x44) on Veldin, what spawns it, the bob and
  sway (0x44B860, 0x44B920), the grunts' drop (class 0x16BD's code), the drop-in time
  (0x1DE2F8), its pieces and sounds, and a trace.

## Class 6577 (0x19B1), Veldin's gunboat [code, data, UYA NTSC, 2026-12-02; not traced]

A hovering craft with a gun, carrying a gunner on its point 1 and grunts or gunners on its
points 2 and up (`moby_hold_on_point`, each frame from its pre-update). It holds the height
of its route, slides along the route toward the end on its target's side (faster the more
its target is abeam), and fires its gun in long sweeps, or in quick bursts of eleven at a
target within 10 u. The name is ours. Its mesh is 5 u wide, 5.9 u long, from 1.34 u below its origin to 2.04 above, at its class's scale (0.3192); three
sequences (0: 20 ticks, 1: still, 2: 80 ticks). The functions: `gunboat_update` (0x3ADAC0),
`gunboat_pre_update` (0x3AECC8), `gunboat_init` (0x3AF0D0), `gunboat_post_update`
(0x3AF490), `gunboat_fire` (0x3AF630), `gunboat_die` (0x3AF958), its glows (0x3AF748).

### Numbers on Veldin [data]

Three in the image: one in state 1 on its route (sub-mode 2), its gunner (moby 0x1B7) on
it; two not yet set up. Health 10 (+0x30); the damage byte +0x44 1 (`gunboat_init` makes a
0 into 1). Sights: 10 u calm (+0x2C4) and 32 otherwise (+0x2CC), with +0x2C0 and +0x2C8
passed to the target search (0x31–0x4D; not read). Each has a route (+0x348; paths 0x9C,
0x3F, 0x5F), +0x34C 1 (the route's way reversed), a rider on point 1 (+0x2E0: a gunner,
class 0x16E4) and, in two, a group of riders (+0x2E4). One is guarded (+0x354, moby 0x92 of
class 0xF6E, below) and searches whatever its sub-mode (+0x358 1). Its walker: set-up
`walker_set_params(0.00167, 0.133, 0.00698, 0.209)` (6 u/s², 8 u/s, 1440°/s², 720°/s),
flag 4 (no ground or gravity, as the flyer's).

### Set-up (`gunboat_init`, on its first frame in state 0)

Its walker and reaction block (state 0xD; +0x3E 3), health 4 if unset. With a route, it is
put at the route's middle, facing across it: its facing is up × the route's way (from
its first point to its last, or from its last to its first with +0x34C; the cross product
by `0x40BF20`'s `vopmula`/`vopmsub`), so the route lies along its left side (its matrix's
second row, +0xD0). That yaw is kept (+0x328) as the way it turns to. With a drop-in area (+0x2F0), it is hidden 5 u below where it
stands. Then state 1; with an approach route (+0x344), state 0xB.

### Each frame

1. `gunboat_pre_update`: the set-up; while guarded (+0x354: until the guard's class 0xF6E
   reports a level flag set, `0x142BA0`'s bits), it can't be hurt (its damage slot +0xA8
   0xFF) and its shots hurt for 0; otherwise `enemy_take_hit` (a reaction of 2 kills it at
   once, `gunboat_die`). Its height is its route's first point's. It holds its riders on its
   points: its point-1 rider (+0x2E0) and each grunt or gunner of its group (+0x2E4) on
   points 2, 3, …, each with +0x98 cleared. Signed up as a target (3; 5 turned), and the
   target search (`enemy_find_target`) with its calm sight in sub-mode 0, else the wide
   one, height window 10.
2. Its engine's sound (1) is kept playing.
3. The sub-mode's rules, then the state's.
4. `gunboat_post_update`: 0x44B5C8, frames in the state, a bob and sway from globals
   (0x44B920; 0x1DE57C–0x1DE584), and its glows (0x3AF748: a camera-facing glow at its
   point 0xB, three at its point 8) while it fights.

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 calm | On its first frame, state 2. With a drop-in area (+0x2F0) not yet used (+0x2F4 0): the hero in the area, it drops in (state 9). Otherwise a target (or +0x358): state 1, sub-mode 2 with a route, 1 without |
| 1 fighting | On its first frame: state 4 (turn to its target), or with a route to fly first (+0x340, unused): state 0xC. A target within 10 u across the ground: **burst** (state 7). In state 5 (facing): **sweep** (state 6). No target: from states 4, 5 and 8, state 1 and calm. With +0x358 it also searches with a sight of 100 u |
| 2 on its route | On its first frame: state 6. Each frame (no guard): it slides along its route toward the end its target is toward (`walker_push`, by a speed eased (0x4459B0) toward the cosine of its target's way off its left side (+0xD0, along the route; the cosine's sign flipped by +0x34C, so either way it makes for its target's end) in u/frame, 0.0278 u/frame², top 0.5 u/frame: 100 u/s², 30 u/s) while more than +0xA4 (1 u) from that end, and turns its yaw to the route's (`angle_approach`, 0.0278, top 1.667 rad/frame). Facing the route within 2° with its target behind it (along its forward axis), it records a hit of 500 on itself (`damage_queue_add`, flags 0x10000) [read; why not known]. Then as sub-mode 1: within 10 u, a burst; no target, calm |

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 1, 5, 8, 10 | nothing of their own: the sub-mode moves it on | |
| 2 | sequence 1, blend 10 | at the sequence's end: state 3 |
| 4 | turns to its target (`walker_face`; walker 6 u/s², 4 u/s, 180°/s², 100°/s) | facing within 1°: state 5 |
| 6 **sweep** | sequence 0. A sweep of 330 frames: its gun aimed at a point along the way to its target, from 2 u short of it to 8 u past it (`cosine_ease` over the 330 frames, +0x2E8), swung across ±15° at 0.005 rad a frame (+0x2EC); the aim's pitch (+0x2A4, 0–90°) and yaw off its facing (+0x2A8, ±90°) set. The first shot after 20 frames, then one every 5 (about 63 in all) | the 330 frames out: state 8 (its sound stopped) |
| 7 **burst** | sequence 0. Aims at its target, the hero led by 10 frames of his motion (0x1A4CF0) when within 9 u, turning faster then (walker turn 0.0194/1.16 rad, else 0.0049/0.29); without a route it turns to its target. A shot every 5 frames (the first 5 in), its count (+0x330, 10) checked after each, so eleven | the eleventh: state 8 |
| 9 drop in | rises the 5 u to its place over 60 frames (`cosine_ease`) | state 10, the drop-in used (+0x2F4) |
| 0xB, 0xC | flies a route (+0x344, +0x340) from its nearer end (0x458E48, `path_valid`), steering in three dimensions (walker flag 0x400) | the route's end: 0xC sets +0x2F4 and state 1 |
| 0xD | the hit's reaction (`enemy_effects_update`); dead (or health 0): `gunboat_die`; over: state 1 | |

### The riders [verified on UYA NTSC, 2026-12-06, by writing memory]

In `uyantsc-veldin-play.p2s` the active gunboat (moby 0x1F2, the guarded one) carries its
gunner (0x1B7, state 3, sub-mode 0) on point 1 and the four grunts of its group 30
(0x196–0x199, state 1, sub-mode 0) on points 2 to 5; every rider's trigger moby (grunt
+0x334, gunner +0x344) is its gunboat. Their code would set them going when the gunboat is
triggered (moby +0xBE & 4) and throw them off (`grunt_drop_out`, `gunner_drop_out`) when
their group is alerted (+0x2E8, +0x2F8, which `0x352B58` sets for a hit grunt's group), but
the hold (`moby_hold_on_point`) puts them back on their points every frame regardless.
With the hero put beside the boat on a private instance (layout
`uyantsc-veldin-riders.toml`; traces in `cache/pcsx2/riders-*.trace`), nothing moved them:
not the four grunts' group alert, not the gunboat's trigger bit, and not a grunt written
into sub-mode 1, state 2 (it held those 300 frames). So **a rider's own update doesn't run
while it is carried**; the hold sets its +0x34 bits 0x2 and 0x4, of which 0x4 is the one
free grunts lack [which bit stops it not confirmed]. Their animation runs on: the gunner
loops sequence 5 and the grunts sequence 0, and they bob with the boat. With their update
stopped they can't take hits (`enemy_take_hit` is in it) [inferred]; the gunboat's death
removes them. On Veldin they are passengers.

### The shot (class 0x1B33)

`gunboat_fire` (0x3AF630) fires along its barrel: from its point 0xB, half way toward the
camera (0x1E2A40) [so it shows], along point 0xC to 0xB at 0.583 u/frame (35 u/s), with its
damage (+0x44, 0 while guarded) and a flag (0 in the sweep, 1 in the burst). The spawn
(0x3CB388, also called from 0x3BCA68) makes a moby of class 0x1B33 with ten sparks and
seven glows: pvar +0x00 its velocity, +0x10 its frames left (80), +0x1C its damage, +0x20
its shooter, +0x24 the flag. Its update (0x3CB2C0) moves it by its velocity each frame and
tests the line it crossed (0x3CB628, `coll_line` against everything but itself): on a moby
other than its shooter that takes hits (+0x34 & 0x4000) it queues its damage
(`damage_queue_add`, flags 0x10001) pushing along its way by 3 (1.5 without the flag) and
up by 0.5, with a small burst (0x3CB998); on anything else a bigger burst; either way it is
gone the next frame. A moby of class 0x186D it hits goes to state 4. Its 80 frames out, it
is removed.

### Death (`gunboat_die`)

Sound 4; its children of class 0x194C (its group +0x21) flagged (their pvar +0xD24 1); its
riders removed; its pieces (0x44F090) and `moby_killed` (0x3AF408); an explosion
(`explosion_spawn`, 10 u); removed.

### Not read yet

- What the guard (class 0xF6E) and +0x2C0/+0x2C8 are, why it hurts itself with its
  target behind it, how its gun's aim (+0x2A4, +0x2A8) reaches its joints,
  which +0x34 bit stops a carried rider's update, and a trace.

## Class 6836 (0x1AB4), the gunboat's kin [code, data, UYA NTSC, 2026-12-02; not traced]

The gunboat's model (the same mesh, scale and sequences: 0 18 ticks, 1 still, 2 80 ticks)
with a simpler mind: it keeps to its route and, while it has a target, slides along it as
the gunboat does and fires without pause the way it faces. The kit calls it the picket. It
carries riders as the gunboat does (+0x324 on point 1, +0x328's grunts and gunners on points
2 and up; 0x3BBDC0), and unlike the gunboat sets their states as it holds them: the point-1
rider and gunners to 5, grunts to 0 [not read what those are while carried]. Its update is 0x3BB5B0,
pre-update 0x3BBF90, set-up 0x3BC160, its gun 0x3BCA68 (the gunboat's shot, class 0x1B33,
from its point 0xB pushed toward the camera by 0x1DEAA4, along 0xC to 0xB at 35 u/s, damage
+0x44), its death's pieces 0x3BC6C8, its removal 0x3BC440.

- **On Veldin [data]:** one, at (141.4, 318.5, 99.8), calm (state 2): health 12 (+0x30),
  damage 1, sights 16 u calm (+0x2F4) and 32 (+0x2FC), speed 15 u/s (+0x334) and
  acceleration 100 u/s² (+0x338), which also make its walker (`walker_set_params` from
  them, its turns in degrees the same numbers); no route (+0x320 −1), no riders, no
  spawner (+0x240 −1).
- **Set-up:** health 4 if unset; reaction state 8; walker flag 4 (no ground or gravity). With
  a route, at its first point facing across it as the gunboat does (up × the route's way,
  reversed by +0x32E), that yaw kept (+0x318).
  With a spawner (+0x240), it waits hidden (`spawn_wait`'s interface); else state 1.
- **Each frame:** `enemy_take_hit` and its riders held while alive; a reaction of 2 removes
  it; its height its route's first point's; signed up as a target and the search (calm
  sight in sub-mode 0, else 32).
- **Sub-mode 0 calm:** state 2 (on its first frame, or from 3); a target: state 1, sub-mode
  1. **Sub-mode 1:** a target: state 4; none: its fire's sound stopped, state 1, calm.
- **State 2:** sequence 1; with a route, it moves toward the route's first point (by its
  speed and acceleration, `approach_signed`, `walker_push`); at the sequence's end, state 3.
- **State 4 fire:** sequence 0, its sound 0. With a route, it slides along it as the gunboat
  does, at its own speed and acceleration, but with no flip by +0x32E: reversed, it makes
  for the end away from its target. It turns to its yaw (+0x318; with no route, the level's
  0), never to its target, and pitches its gun down (+0x2D4: the angle below level from its
  point 0 to its target, less its own pitch +0xF4, held to 0–90°), so its shots fly the
  way it faces and come down about as far off as its target. A shot every 5 frames (the
  countdown +0x32C, the first 5 in), for as long as the state lasts.
- **State 8:** the hit's reaction (`enemy_effects_update`); dead (or health 0): sound 2, its
  pieces and `moby_killed`, an explosion (2 u), and removal, its riders with it (or, with a
  spawner, back to waiting).
- **Not read:** why Veldin's has no route (so it only turns to yaw 0), and a trace.

## Class 6476 (0x194C), the dropship's pilot [code, data, UYA NTSC, 2026-12-07; not traced]

No model of its own: it takes a dropship (class 0x1A90: 33 joints, scale 0.3125, three
sequences of 0, 22 and 122 ticks) from a pool and flies it. It flies the dropship along up
to four paths, dropping troops at the end of each, then along a last path and away. Its
update is `dropship_pilot_update` (0x3A8ED0); the names are in `symbols.toml`.

### Numbers on Veldin [data]

Three in the image. All draw from one pool, group 72: four dropships parked at z 100
(x 335–348, y 431–442), in state 1.

- **The first**, at (400, 276, 90), is in state 0 with no spawner (+0x50 0). It waits for
  flag 45 (+0xC20). It has one path (+0xC70 121) with stop 17 (+0xC80), then the last path
  62 (+0xC50). At the stop it drops group 6: two beamers (class 0x18A2), waiting in state
  0x10.
- **The other two** wait under a spawner (state 0xFD, +0x50 −2), for flag 23. Neither has
  cargo of its own (+0xC90 all −1).
- **Shared numbers:** the target search reaches 50 u (+0xC34). Speed scales are 1.2 on the
  way in (+0xC64) and 0.8 on the way out (+0xC68). At each stop it waits 60 frames
  (+0xCB0) before the first drop, 40 between drops (+0xCC0) and 120 after the last
  (+0xCD0).
- **No guns:** the burst count (+0xCE0) is 0, so it never fires. Between bursts it would
  wait 150–180 frames (+0xCE4, +0xCE8).

### How it runs

- **Set-up** (`dropship_pilot_init`, 0x3A96F8):
  - It draws its bob's phases.
  - With a spawner (+0x50 > 0), it hands itself to class 0x19E1's interface, as the
    grunts do.
  - Otherwise it waits in state 1. With +0xD2E set, it boards at once and holds for 120
    frames in state 2.
- **Waiting (state 1):** it goes when `dropship_pilot_triggered` (0x3A9CE8) is true. That is
  any of these:
  - a flag is set (+0xC20, +0xC24);
  - a group is down to +0xD2C members (+0xD28);
  - a gunboat's death flagged it (+0xD24, `gunboat_die`);
  - a moby (+0xC28) is dead or gone;
  - a group (+0xC2C) is all gone.
- **Boarding:** it takes the first dropship in state 1 from its pool (+0x60) and holds it at
  +0x64.
  - Its class's vehicle description (interface 3, 8) goes at +0x68.
  - The dropship is put in state 2 and given the pilot's health and team.
  - The dropship's place and facing are the pilot's every frame.
- **Flying a path (state 3)** (`dropship_pilot_fly`, 0x3AA878):
  - **Speed:** it eases toward 20 u/s × the scale (`approach_eased`). It gathers speed at
    5–10 u/s², more when the path ahead lies along its facing (the cosine × 1.3).
  - **Pitch:** up to 25°.
  - **Yaw:** eased by `angle_approach` at 200°/s² up to 250°/s.
  - **Roll:** banks against its turn by up to 45°.
  - On the last points of a path (+0xCA0: 10 for Veldin's first, else 4), it eases to the
    stop's facing (the stop's record at 0x1E0180, +0x70 to +0x78).
  - At the path's end it plays a sound and stops (state 4).
- **At a stop (state 4):**
  - It waits +0xCB0 frames.
  - Then, while a member of the stop's cargo group (+0xC90) is ready
    (`dropship_cargo_ready`), it drops one at the dropship's next drop point and yaw
    (`dropship_cargo_drop`, through the cargo class's spawner interface). It waits +0xCC0
    frames between drops, or +0xCD0 after the last.
  - Then it flies the next path (`dropship_pilot_next_path`). With none left it takes its
    last path (state 5), and at that path's end it is gone. It may first count itself in
    the level's saved bits (+0xC5C).
- **Bob** (`dropship_pilot_bob`): eased in over a second. It rises and falls 0.3 u (a sine
  at 150°/s), with small pitch and roll sways of 0.02 to 0.03 rad.
- **Sub-modes:**
  - 1: cruising, the vehicle's sequence +0x68.
  - 2: firing, the sequence +0x6C. Entered when the target is within the turrets' arc and
    the wait +0xC60 is out (`dropship_turrets_aim`). Its guns fire bursts
    (`dropship_fire`); the dropship's own guns go through 0x3CCE70.
  - 3: hit, the sequence +0x70 and its sound, then back to 1.
- **Hits:** `dropship_pilot_hits` (0x3AB5B0) runs `enemy_take_hit` on the dropship.
  - A reaction of 2–3 plays sub-mode 3.
  - 4–5 kills it (`dropship_pilot_die`): `moby_killed`, then the dropship's death through
    its interface, then `dropship_pilot_release`. The release hands any undropped cargo to
    the spawner.
  - Each frame it signs up as a target, and every 8th frame it searches +0xC34.

### The dropship (class 0x1A90) [code, data]

- **Its own update** (`dropship_update`, 0x3BACE8) is small; the pilot does the flying.
  - On its first frame it registers with the pilot class (0x194C's interface 0), passing
    its vehicle description (0x2BB0F0).
  - State 1: parked, hidden and silent.
  - State 2: being flown. Within 32 u of the camera it calls 0x444188 [not read].
  - State 3: after its death, 600 frames, then parked again.
- **Its vehicle description** (0x2BB0F0, read as the pilot's code uses it):
  - Health 100.
  - Two turrets, on points 0 and 2. They are held to pitches of −0.35 to 1.55 rad, the
    first to yaws of −1.57 to 0.49 and the second to −0.49 to 1.57.
  - Two guns, on points 1 and 3.
  - A target counts as ahead when the cosine to it is at least 0.475 (about 62°).
  - A wait of at least 10 frames before firing.
  - Three drop points on point 8, each with its yaw from the dropship's facing:

    | Drop point | Offset (ahead, left, up) | Yaw |
    |---|---|---|
    | 1 | (1, 0, 0.4) | π |
    | 2 | (0.8, 0.4, 0.4) | 2.44 |
    | 3 | (0.8, −0.4, 0.4) | 3.84 |

    `dropship_cargo_drop` (0x3AC458) turns the offset by the dropship's matrix (+0xC0, a
    pure rotation: the parked ones' is the identity, their scale 0.3125 kept apart at
    +0x2C), halves its two components along the ground but not the one up, and adds it to
    point 8's place. The drop points then take turns (+0xCF8, modulo the count). From the
    model at rest [disc, UYA NTSC]: point 8 is 2.2 u behind the origin, so the cargo leaves
    1.7–1.8 u behind it and 0.4 u up, facing back, back-left and back-right (the kit's
    `enemies.ron` and its disc test, `enemy_models.rs`).

  - Two exhausts, on points 10 and 11.
  - No banking joint.
  - **Sequences:** 0 while cruising (still), 1 while firing, 2 on a hit (with sound 2).
  - Sound 0 loops while it flies.
- **Its death** (`dropship_die`, 0x3BAE20): an explosion (2.5 u), its pieces (0x44F090)
  and sound 3.

### The cargo [code, data]

Each cargo class answers the pilot through its own interface 2 (the dispatcher at +0x18
of its class record). Class 0x19E1 isn't involved: its update is a level-wide controller
of screen fades, the camera and music [not read further].

- **Entry 0** finds the first member of the group waiting for a dropship. For the beamer
  (`beamer_drop_ready`, 0x3A2CB0) that is one in state 0x10.
- **Entry 1** puts it at the drop point with the drop point's yaw and launches it:
  - **The beamer** (`beamer_drop_out`, 0x3A2D80): at 0.6 of its size, 6 u/s along its
    facing and 1 u/s up, into state 0x11, sub-mode 7, sequence 6.
  - **The grunt** (`grunt_dropship_drop_out`, 0x352E28): at its size, 4 u/s along and
    2 u/s up, into state 0x13 (thrown), sub-mode 6, sequence 9.
- **Entry 2** marks it as no longer waiting.

### Not read yet

- The dropship's gun shot (0x3CCE70) and its exhausts' effect.
- The release's hand-back to the spawner library (class 0x19E1's interface 0).
- What flags 23 and 45 are.
- A trace.

## Class 7032 (0x1B78), the rangers' brains [code, data, UYA NTSC, 2026-12-24; not traced]

No model. Each drives a ranger (class 0x1AE6, below) through that class's interface (4,
0x9C: a table of functions, most of which put the ranger in one state), and is not an
enemy. Its update is `ranger_brain_update` (0x3320A0).

- **Data:** 27 in the image. Three hold rangers (pvar +0x50, a moby number), each at its
  ranger's place. A brain takes its **orders** from a moby of class 0x1B77 (its moby
  +0xB8, first pvar +0x44; 122 on Veldin), which also link to the orders that follow
  them.
- **Code:** they sign up as targets on team 1, the heroes' side (`enemy_roster_add`);
  enemies are team 3. A brain does nothing while its ranger reels (interface +0x6C).

**An order's numbers** (pvars of class 0x1B77, with their commonest values on Veldin):

| Pvar | Value | What |
|---|---|---|
| +0x50, +0x54 | none, 16 u | the level area it looks for enemies in, or how far without one |
| +0x58, +0x5C | none, 32 u | the same for a while after it has had one |
| +0x60, +0x64, +0x6C | | a moby, a point and a path to go to or aim at |
| +0x7C | 0 | how long it stays, in frames |
| +0x80 | 1 | its bolts' damage (0 for the two that fight at Veldin's start) |
| +0x84 | 1 in 89 of 122, 0.25 in 22 | the share of its bolts that are aimed and hurt |
| +0x8C | 0xFFFFFF | a wait, in frames (state 4) |
| +0x94 | 1 in 76 | its rangers can't be hurt |
| +0x97 | 0 | it walks rather than runs |

An order is done, and the next taken (`ranger_next_order`, 0x3338F0), on what its bytes
+0x30 to +0x3B ask for (0x334240): the hero or a moby near or in an area, an enemy in its
sight, its ranger hurt, its place reached, its action over, a mission's flag.

**What it does by its state** (an order's number + 5):

| State | What |
|---|---|
| 5, 6 | goes to its order's place |
| 7 **fight** | below |
| 8 | walks its path, or to random points 2–10 u round the middle of an area, standing 60–180 frames between |
| 9 | stands: each time its sequence ends, one time in 15 the ranger's state 4, else 5 |
| 0xA | fires at what it sees from where it stands |
| 0xB **cover** | below |
| 0xC | keeps by the hero or a moby: within 7 u it stands, turning when more than 75° off, else runs to within 5 u |
| 0xF to 0x1C | scripted acts: turning to something and playing a sequence, the jump from a dropship (0x11), leaving |

- **Fighting** (state 7): it looks every frame (`ranger_find_target`, 0x333C28, through
  `enemy_find_target`: 10 u above or below, team 3). With an enemy it runs to within 5 u
  of it, then stands and fires (the ranger's state 0xE) until it is more than 7 u away. It
  looks with the wider sight for 300–480 frames after it last had one; losing it as it
  runs, it goes on to where it was. With none it stands, as state 9.
- **Its way there** (0x333D30): straight, or with the world between them the first clear
  way 10° at a time to either side, up to 100°, at least 12 u on.
- **Cover** (state 0xB, 0x335720): it crouches (state 0x15), stays down 120–240 frames
  (0x16), stands up (0x17) and fires (0xE) for 60–150 frames, then again.

## Class 6886 (0x1AE6), the rangers [code, data, UYA NTSC, 2026-12-24; not traced]

The heroes' soldiers, in two halves as the Crash Site's trooper is: the legs are the moby
itself, its top half (class 0x19C1, moby at pvar +0x550) stands on their point 0
(`ranger_pre_update`, 0x3C91E8). Both have the same 21 sequences and mostly play one
together (`ranger_play`, 0x3C9350). `ranger_update` (0x3C7618) only plays the state its
brain gives it.

- **Its body:** 30 health (pvar +0x30), scale 0.0867 (its top 0.1237).
- **Its states**, by number:

  | State | What | Sequence |
  |---|---|---|
  | 2, 4 | stands | 0, at 0.75–1 |
  | 5 | stands, shifting | 1, at 0.75–1 |
  | 9 | walks: 0.00194 u/frame² (7 u/s²), 0.0417 u/frame (2.5 u/s) | 6, at 1.1 × its share of its speed, at least 0.77 |
  | 0xA | runs: 0.00667 u/frame² (24 u/s²), 0.125 u/frame (7.5 u/s) | 7, at 0.9 × the same, at least 0.63 |
  | 0xB | turns on the spot to its aim | 6, at 6 × its share of its turn |
  | 0xC | fires as it faces | 2 |
  | 0xE | aims and fires, below | 2 and 6 |
  | 0xF | jumps: 0.133 u/frame across, 0.5 up, gravity 0.00833, falls at most 0.667 | 9 |
  | 0x10 to 0x14 | leaves a dropship on its jets, and lands | 14 to 18 |
  | 0x15, 0x16, 0x17 | crouches, stays down, stands up | 11, 12, 13 |
  | 0x18 | throws | 3 |
  | 0x1B | reels from a hit | 8 |
  | 0x1C | gone: both halves break into pieces with an explosion | |

- **Its turn** is 0.419 rad/frame (1,440°/s) at most and 0.00349 rad/frame² (720°/s²) as
  it aims; 1.68 and 0.0140 as it walks and runs.
- **Aiming** (state 0xE): its top turns to its aim (pvar +0x4A0) by itself while that is
  within 60° of where its legs last settled. Beyond, its legs step round to it (sequence
  6, no shots) until within 5°.
- **Firing:** sequence 2 at half speed, begun again as it passes frame 6, a bolt each time
  it begins: 24 frames and a blend of 3, so a bolt about every 27.
- **Its bolt** (`ranger_fire`, 0x3C93E0; class 0x19C5 by `ranger_bolt_spawn`, 0x3AFF80,
  flown by 0x3AFB88), from its top's point 0:
  - By its order's share (+0x84) it is aimed, with the order's damage; otherwise it goes up
    to 0.2 u off on each axis and does none.
  - It goes at most 25° to either side of the way its top faces.
  - Its front flies at 0.667 u/frame (40 u/s) for 15 frames, then 1.167 (70 u/s), and is
    gone at 90, its damage fading over the last 6. It passes its shooter and stops at
    whatever else it meets, a red streak.
- **Hits:** `enemy_take_hit`, unless its order guards it (+0x94), with its reaction block
  at pvar +0xD0: state 0x1B, sequence 8 for every grade, the grades' shares the usual
  (0.2, 0.75), no launch across and 0.0167 u/frame up. Its model carries no launches. One
  that kills it sends it to 0x1C at once.
- **Not read:** its set-up's variants (pvars +0x558, +0x559), its throw's grenade
  (0x361880), its jets' flames and smoke (0x3CA658, 0x3CAF70), its footsteps' sounds.

## Classes 6776 and 7303 (0x1A78, 0x1C87), the flocks [code, data, UYA NTSC, 2026-12-07; not traced]

Shootable flyers that keep to looped paths high over the level and never attack: one
update, `flock_update` (0x3B7330), runs a whole group. The name is ours; the functions'
names are in `symbols.toml`.

- **Data:** 10 of 0x1A78 (scale 0.230) and 6 of 0x1C87 (0.266), in three groups (62, 76
  and 77) of five or six, mixed, 92 to 115 u up (the start is about 78). One of each
  group leads: it holds the path (pvar +0x70) and the speed; the others have moby +0x34
  bit 2 set, which skips their update. All watch area 37 (pvar +0xC).
- **Set-up** (`flock_init`, 0x3B7640, state 0), by the leader for its group:
  - Its path is level path pvar +0x00 (Veldin's 127, 125 and 126): 400 points about 2 u
    apart (a count, then x, y, z, w each). Ends within 5 u of each other make it a loop
    (+0x80).
  - Its speed is pvar +0x08 (50 u/s), turned into path points a frame by the spacing of
    the first two points (+0x14).
  - It shuffles the group (`rand_below`) and spreads it evenly along the path: member *i*
    of *n* starts at point *i*/*n* × the count (+0x10).
  - Each member weaves along the path: by up to 0.4 × the count ÷ *n* points (+0x8C;
    about 27 points, 53 u, for Veldin's first group), at a rate of the speed × 0.25 ÷
    that, times 0.75–1.25 (+0x94), from a random phase (+0x90).
  - Each bobs from a random phase (+0x78) at 60–120°/s, either way (+0x7C).
  - Each class has its effect points (+0x30 to +0x5C, +0xB0), scaled by its size.
- **Flying** (`flock_fly`, 0x3B8370, state 1), each frame for each member:
  - Its place is its point plus its weave (+0x8C × sin +0x90), wrapped round the loop.
    `point_on_path` (0x474140) goes straight between points and faces the next.
  - Then 1 u of bob (sin +0x78) is added up. Its point moves on by the leader's speed,
    and the phases by their rates.
  - It banks against its turn by −50 × the frame's change of yaw, at most 45°, eased at
    30°/s.
  - Two effect functions run while it is shown [not read], and a draw callback
    (`flock_draw`, 0x3B9A98) is registered [not read].
- **Hits:** one hit kills (no health). A member whose hit record carries any of the flags
  0x8010000 (`moby_hit_flags`) is hidden and disabled. It explodes (0x447D00 [not read
  further]) and breaks into its pieces (0x44F090); 0x1C87 and 0x1C46 play sound 0, 0xB13
  sound 1. On level 0x10, class 0x1C4E instead burns for 300 frames, bursting at five of
  its points, then breaks.
- **Showing and hiding:** in state 1, once the camera (0x1E2A40) is in area 37
  (`area_contains`, 0x453210) the group is hidden and disabled (state 2). In state 2, once
  it leaves, the group is shown (state 1). On levels 9 and 0x16, `flock_level_check`
  shows or hides it by other means [not read].
- **A cheat** (0x1D5476 set) swaps every member for class 0x1D3E at 1.5 × its class's
  scale, playing sequence 5 [what sets it isn't read].
- **Not read:** the explosion's and pieces' numbers, the effects (0x3B8B10, 0x3B9A10) and
  the draw callback, which hits carry 0x8010000, and area 37's shape.

## Florana's enemies [code, data, UYA NTSC, 2026-12-08]

- **The image:** `cache/ghidra/ee/uya-florana.ee.bin`, the EE memory of
  `uyantsc-florana-play.p2s`, in the Ghidra project `uya-florana`. The moby array's base
  pointer is at 0x1DEA1C (0x1680 under Veldin's 0x1E009C, as the other core globals).
- **Florana's level code sits elsewhere than Veldin's**, and so do the shared enemy
  functions, by different amounts: `enemy_find_target` is at 0x42AB48, `enemy_take_hit` at
  0x426E90, `moby_set_state` at 0x419970, `moby_anim_blend` at 0x419630 and the walker's
  set-up at 0x42F498. Names here are Veldin's, matched by their code.
- **Its enemies**, the classes whose update reaches `enemy_find_target` (the level's table
  of class and update at 0x2F47A0):

  | Class | Count | Update | What it is |
  |---|---|---|---|
  | 5805 (0x16AD) | 53 | 0x347610 | a crested biped, about 2.5 u, scale 0.208, 87 joints, 29 sequences: the thrower, below |
  | 5835 (0x16CB) | 2 | 0x34BB78 | a heavier round-bodied biped, 3.2 u, 109 joints, 22 sequences: a boss, below |
  | 5882 (0x16FA) | 4 | 0x34F400 | a tall plant with a ring of spikes for a head, about 6 u tall at 1.5× its class's scale, 68 joints, 17 sequences: the plant, below |
  | 6619 (0x19DB) | 47 | 0x3A1BA8 | a wasp with a sting in its tail, about 1.2 u tall drawn at 4× its class's scale, 39 joints, 4 sequences: the stinger, below |

## Class 5835 (0x16CB), Florana's boss [code, data, UYA NTSC, 2026-12-24; not traced]

A biped about 3.2 u tall with a blade in his hand (class 0x1743 on his point 0). He cuts up
close, throws the blade, dodges the wrench, and twice breaks off to leap to a perch while a
wave of the level's own enemies comes at the hero. Update 0x34BB78; its first part 0x34E6B0
(set-up 0x34E8F8 on his first frame), its last 0x34EC28, his death 0x34EBE0, the waves'
call 0x34EFD0, the blade's update 0x350928. Nothing here was seen running: a trace of the
fight would settle the inferences marked below.

**Two in the image** [data], both with health 115 and scale 0.2917: the one fought, at
(194.6, 185.9, 45.0), in state 0x16, sub-mode 7; and one at (429.4, 564.1, 315.0), in state
3, sub-mode 0, for a cutscene.

### Numbers on Florana [data, code]

| Where | Value | What |
|---|---|---|
| pvar +0x30, +0x34 | 115 | health, and its most (100 if unset) |
| +0x44, +0x45 | 4, 5 | damage of his cut, and of his blade |
| +0xA0 | 0.349 rad | his walker moves within this of its way |
| walker, walking | 0.00222 u/frame², 0.05 u/frame | 8 u/s², 3 u/s |
| walker, running | 0.00444 u/frame², 0.1 u/frame | 16 u/s², 6 u/s |
| its turn | 0.00698 rad/frame², 0.209 rad/frame | 1440 °/s², 720 °/s |
| +0x91C | 0x10 | the level point he perches at: (193.2, 181.1, 45.0), heading 0.87 |
| +0x92C, +0x930 | groups | his waves: four 0x16AD; and four 0x16AD with eight 0x19DB |
| +0x920 | 0 | his stage |
| reaction block +0x58, +0x5C | 0.01, 0.75 | shares of his health for a grade 2 and a grade 3 hit |

His sights (+0x2C4, +0x2CC) are 0 in the image, set once the fight starts [not read]. Sequence
lengths, in ticks: 152, 56, 72, 72, 110, 42, 50, 106, 44, 60, 42, 42, 60, 122, 132, 92, 94, 40,
48, 104, 52, 40.

### His stages (sub-mode 2) [code]

Below two thirds of his health his stage goes to 1, and then below one third to 2. Each time
he goes to state 5, unless he is in a cut (0xF, 0x10) or already in 5 to 9: then once that is
over. One drop past both thirds takes the first stage first. His model's sequences 4 and 3
show him hanging by one hand up there [seen in the kit], so the point is under something he
can hold [inferred].

| State | What he does |
|---|---|
| 5 | runs (sequence 8) to within 0.1 u of his point; there calls his wave, the first group at stage 1, the second at stage 2, by showing its hidden members (0x34EFD0) |
| 6 | sequence 2: between frames 6 and 15 rises to 2.5 u over where he stood (0.833 u/frame², 1.11 u/frame), turning to the point's heading; at frame 22, state 7 |
| 7 | sequence 4 from its keyframe 5, to its end |
| 8 | sequence 3, hanging by one hand, until none of his **first** group lives, whichever stage it is, or 361 frames |
| 9 | sequence 5: between frames 0 and 5 drops to the ground (0.125 u/frame², 0.5 u/frame); at its end, state 0xD |

### The fight [code]

| State | What he does |
|---|---|
| 0xD **run** | sequence 8 at his prey. Within 4 u and 10° of it: 0xF. From stage 1, having lost more than 6 health since he last began to walk (+0x928), within 25°: 0x11. At stage 2, within 13 u and 25°: 0x11 |
| 0xE **walk** | sequence 9, marking his health as he starts. Nearer than 4.25 u he only turns. Within 4.25 u and 10°: 0xF. Beyond 8 u, or having lost more than 3: 0xD. At stage 2, come from a dodge, unless the hero is swinging within 4.5 u and facing him: 0x11. From stage 1, dodges. Where several hold, the later named wins |
| 0xF **cut** | sequence 14 from its keyframe 3 (frame 12). Between frames 18 and 40 walks straight ahead at 3 u/s. Between frames 21 and 28, and 42 and 50, two 0.5 u balls hurt, one at his point 0 and one 1 u along its x axis. At frame 50, 0xE; or one time in three, and when it was he who killed the hero, 0x15. From stage 1, before frame 20 the first swing, a jump or a throw makes him dodge to 0xB |
| 0x11 **throw** | sequence 16. At frame 16 the blade leaves his point 0, back along its x axis: out to his right; at frame 23, 0x12 |
| 0x12, 0x13 | sequence 17 until the blade is back; then sequence 18 to its end, then 0xE |
| 0x15 **taunt** | sequence 13, then 0xE; dodges as in 0xE |

**The dodges** (from stage 1; 0xA is sequence 10, 0xB and 0xC sequence 11, each from its
keyframe 4). The hero must be facing him within 25°:

| The hero's state | When | Dodge |
|---|---|---|
| 0x13, swing 0 | within 4.5 u, and not come from 0xB | 0xB |
| 0x13, swing 1 | within 4.5 u, before the swing's frame 13 | 0xA |
| 0x13, swing 2 | within 4.5 u, before the swing's frame 8 | 0xC |
| 0x14 (jump attack) | within 4.5 u, 11 to 29 frames into it | 0xB |
| 0x15 (throw) | at any distance, 11 to 29 frames into it | 0xB |

Between frames 5 and 14 a dodge moves him 0.1389 u a frame the way the hero faces, so back
from him, and 0.1944 to the hero's left (0xA) or 0.1667 to his right (0xB, 0xC); 0xC also
turns him to his prey. At frame 16 (0xA) or 15 he walks on.

**A hit** (state 0x17, sub-mode 3) staggers him with his model's own launches ("Launches the
models carry", above), at most once in 120 frames (+0x21C). It can take him off his perch: he
falls 0.163 u a frame. When it is over he throws (0x11). Hits from classes 0x18BE and 0x184F
count for three quarters [which guns they are isn't read]. His death is sequence 0, with no
launch; then a cutscene.

### His blade (class 0x1743, 0x350928) [code]

The thrower's ("Class 5805") with other numbers. It flies at 0.5833 u a frame (35 u/s) and
turns to its goal by a share of the angle a frame: 0.06 leaving, or 0.32 with its prey within
6 u, easing by 0.0075 a frame to 0.25. Its goal follows its prey while more than 4 u from it,
or 3.25 u from stage 1. It turns back within 1.5 u of its goal, after 150 frames, or 50 u from
him, its share then 0.0025, easing to 0.5; he has it within 0.5 u of his point 0. Its ball is
0.35 u. It makes no test against the world, so walls don't stop it. It turns 0.93 rad a frame
about its up axis, which rights itself by 0.041 rad a frame.

### Not read

What starts the fight (its cutscenes, sub-modes 4 to 8, and state 3, sequence 12, where he
looks at the hero), his looking at the hero as he fights (0x34F1A0, joint layers), his group's
alert (0x34ECF8), his lines, and the trail. States 0x10 (another cut) and 0x14 (another leap)
are never entered in the code read.

### In the kit

`rac_demo`'s `boss.rs`, kind `Boss`, his numbers in `enemies.ron`. His cut's balls move with
his hand: eight places through the two swings, measured on his model, as are the blade's place
and way as he lets go; the disc test in `enemy_models.rs` checks them. Every hero in play can
make him dodge, not just the first. His group is his first wave and the next number his
second, both out of play until he calls them. Stand-ins: he sees prey as the thrower does and
opens with a throw; with no prey he goes home and stands in sequence 12; his perch faces the
way his home does, with nothing over it to hang from; kept off it, he leaps after ten seconds. Left out: what "Not read" lists,
his health bar and the two classes' lesser damage. `tests/boss.rs` checks the rules.

## Class 5882 (0x16FA), Florana's plant [code, data, UYA NTSC, 2026-12-09; not traced]

A tall plant rooted to its spot. It starts buried, out of sight and reach, and rises when
it sees prey. Prey 9 u or more away it spits a shot at; nearer prey it lashes down at
with its head. It never moves. The name is ours. The addresses are Florana's: update
0x34F400, its first part 0x3500F8 (on its first frame the set-up, 0x3503C0), post-update
0x3505B8, death 0x350598 (`moby_killed`), group alert 0x350670. The shot is class 0x18A5,
made by 0x39B0D8, its update 0x39AB30.

### Numbers on Florana [data]

The same in all four plants' pvars (0x2E0 bytes each).

| Pvar | Value | What |
|---|---|---|
| +0x30 | 12.0 | health |
| +0x44, +0x45 | 6, 6 | damage of its shot, and of its lash |
| +0x2C4, +0x2CC | 16 u, 32 u | sight in sub-mode 0 and otherwise, 10 u up or down |
| +0x2C0, +0x2C8 | | the level's areas its search keeps to (`enemy_find_target`'s other argument) |
| +0x2D6 | 0–40 | its wait with prey in sight before it rises |
| +0x2D0 | | its alert: 580–600 frames swaying, or 480–600 when its group alerts it |
| +0x2DC | 1 (one of four) | it never rises in sequence 0xC |

- **Its size:** the set-up sets the moby's scale to 1.5× its class's (0.5055, so 0.7583).
  Its sequences don't scale its root. Its head rests 4–7 u up.
- **Its walker** (pvars +0x70 on): 0.00167 u/frame², 0.0333 u/frame, turn 0.00175
  rad/frame², 0.0349 rad/frame (2° a frame). Only `walker_face` uses it, to turn it to
  its prey.
- None of the four is in a moby group, so the group alert does nothing on Florana.

### Set-up (0x3503C0)

- Its collision is taken away (moby +0x98 = 0) and its +0x34 flags set +0x41 and clear
  0x1000, which hides it [inferred: rising restores both from its class].
- It fills its reaction block (pvar +0x160) and sets the walker above. Health 5 if the
  level gave none.
- Then state 1, sub-mode 0, sequence 0xE: buried.

### Each frame

- **First part** (0x3500F8):
  - Every fourth frame by its number it makes an effect of 4 u at the ground under it
    (0x43DA40) [not read further].
  - Its hits go through `enemy_take_hit`. Hit, it sets pvar +0x2D8 on every plant of its
    moby group (0x350670). Its health block goes through 0x4267D8.
  - Every 8th frame by its number it signs up as a target and searches: with sight
    +0x2C4 in sub-mode 0, +0x2CC otherwise.
- **After the states** (0x3505B8): its timers and frames in state. Within 24 u of the
  hero's place (0x1E1380) it calls 0x41B8E0 [not read].
- **Its sequences run two ticks a frame.** The checks at a frame use
  `anim_frame_reached` (0x422670 in Florana's image: the frame passed this tick).

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 buried or resting | On entering, a wait of 0–40 frames (+0x2D6) if it has none. With a target, once the wait is out: **rise**. Its collision and look come back (+0x98 and +0x34 from its class), state 3, sub-mode 2, sequence 0xB blended over 6–14 frames, or 0xC one time in two unless +0x2DC. Alerted by its group, once the wait is out: state 2, sub-mode 1, its alert 480–600 if under 300 |
| 1 swaying | A target: **aim** (state 8, sub-mode 2, sequence 7, blend 20). Its alert out: state 1, sub-mode 0 |
| 2 fighting | With no target, unless in state 3, 8 or 9: sequence 0xF (blend 25), state 2, sub-mode 1, its alert 580–600 |
| 3 reacting | `enemy_effects_update`. Dead: removed at once, unless it plays sequence 0x10, when it goes at frame 38 (nothing in its update plays 0x10). Hit with health left: sequence 4 (blend 10), then with a target state 4, sub-mode 2, which this same frame plays its lash's or aim's sequence over it; with none state 2, sub-mode 1, its alert 580–600 |

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 1 | nothing: buried at first, later standing where it rose | by its sub-mode |
| 2 **sway** | sequences 1 and 0xF by turns, each blended over 25 frames as the other ends | by its sub-mode |
| 3 **rise** | turns to its target's place (pvar +0x220, `walker_face`). At frame 2 of sequence 0xB, a ring of 20 clods of dirt (0x43BBC8) and two sounds | at the end: its target 9 u or more away across the ground, **aim** (state 8, sequence 7, blend 10–15); nearer, **wind up** (state 6, sequence 6, blend 10) |
| 4 | turns to it (sequence 0xD, from recovering) | at once: as rising ends, the aim's blend 8–20 |
| 5 | walks toward its target until within 7 u (0x42DD88), then winds up | not entered by its update |
| 6 **wind up** | turns to it | at the end: **lash** (state 7, sequence 9, blend 4) |
| 7 **lash** | turns to it, but through frames 3–18. Through frames 0–9 a 1.75 u ball at its point 1 and a 1.5 u one at its point 2 hurt for pvar +0x45, pushing 2.5 (`ball_damage_at_point`) | at the end: **recover** (state 10, sequence 0xF from frame 6, blend 30) |
| 8 **aim** | turns to it | at the end: **shoot** (state 9, sequence 10, blend 10) |
| 9 **shoot** | turns to it. At frame 8 its shot leaves its point 0 toward its target's place at 0.5 u a frame (30 u/s), damage pvar +0x44 | at frame 32: **recover** (sequence 0xF from frame 4, blend 25–30), or one time in six sequence 0 (blend 30 from frame 10) |
| 10 **recover** | on entering, its sequence's speed (moby +0x48) 0.85–1.15; turns to it | at the end: state 4, sequence 0xD, blend 25 |

### The shot (class 0x18A5, update 0x39AB30)

Its pvars: +0x00 its velocity a frame, +0x10 its maker, +0x14 its damage, +0x20 0.15,
+0x24 its frames. Each frame it counts a frame. After 240 it bursts where it is (a 0.6 u
ball, 0x41ADA0) and goes. Otherwise it moves on its velocity, testing the line it
crosses against the world and mobies (0x3D1388). Its maker it passes through. Anything
else ends it: what it met is hurt for its damage (0x41AD80), with a 0.6 u splash
(0x3D4110), and it bursts into 45 sprays of particles. Each frame it also draws two
glows.

### Where its points are [data, UYA NTSC, from Florana's core]

Class 0x16FA's point 0 is joint 14, its head; point 1 joint 58 and point 2 joint 43, on
its head's spikes; point 3 joint 8. These are measured ahead, right and up from its
origin at its class's scale, before the 1.5 it is drawn at.

- **Spitting** (sequence 10): its head goes from (−3.3, 0, 3.8) back over its root, at
  frame 1, to (5.13, 0.06, 2.70) at frame 8, when the shot leaves, and (6.4, 0, 1.9) by
  frame 11.
- **Lashing** (sequence 9): point 1 swings from (−2.1, −0.2, 4.9) at frame 1 over the top
  (1.4, −0.1, 5.7) at frame 3, and down in front by frame 5 (6.0, 0.05, 1.8). It is at
  (6.13, 0.05, 1.64) at frame 7 and back up by frame 21 (1.3, 0.06, 3.7). Point 2 goes
  from (−3.2, 0.2, 5.7) to (7.47, 0.47, 1.08) at frame 7.
- So at its scale the lash comes down 9–11 u ahead: its prey within 9 u is under its
  head's fall, and prey close to its stalk is passed over.

### In the kit

`EnemyKind::Plant` (`rac_demo/src/enemy/plant.rs`, `enemies.ron`'s `plant`) runs it on
the grunt's brain. The kit's lash balls sit where its points are at frame 7 and hurt
through frames 5–9, when the head is down in front; the game's hurt through frames 0–4
too, while the head swings over from behind, mostly too high to reach a hero. With no
prey, a hit's sequence 4 gives way to swaying as it ends; in the game it seems to loop,
as state 2 only turns sequences 1 and 0xF over. Left out: the dirt, the effect at its
roots, the shot's burst after 240 frames and its splash, and its sounds.

### Not read yet

- The reaction block's own sequences, and sequence 0x10's death.
- What its sequences 2, 3, 5 and 8 are for (its update doesn't play them).
- A trace.

## Class 6619 (0x19DB), Florana's stinger [code, data, UYA NTSC, 2026-12-08; not traced]

A wasp that bobs over the ground round its home, flies at its prey on a curve, stops
within reach to strike with the sting in its tail, backs off and comes again. The name
is ours. The addresses are Florana's: update 0x3A1BA8, its first part 0x3A2AD8 (the first
frame runs the set-up, 0x3A2DA8), post-update 0x3A3110, death 0x3A30F0 (`moby_killed`),
group alert 0x3A3218.

### Numbers on Florana [data]

The same in all 47 stingers' pvars, but for those marked.

| Pvar | Value | What |
|---|---|---|
| +0x30 | 1.0 | health: any hit kills it |
| +0x44 | 3 | damage of its sting |
| +0x2C4, +0x2CC | 8 u, 16 u | sight in sub-mode 0 and otherwise, from home (+0x2E0), 10 u up or down. On Florana (level 2) a stinger with a sight under 1 u removes itself as it starts: 10 of the 47 |
| +0x308, +0x30C | | its bob's phase (random as it starts) and its last offset |
| +0x310 | ±15–35° | its chase's angle, drawn as it starts (`rand_range_signed`) |
| +0x2D0 | | its alert, 480–600 or 580–600 frames |

- **Its size:** the set-up sets the moby's scale to 4× its class's (0.0699, so 0.2797).
  Its four sequences also scale its root joint by 3.5 (`openrac-tool moby --sequences`).
  With both its body would be about 4 u tall and its sting would strike 5 u ahead and
  2 u under its origin, while it strikes at prey within 1.3 u at its own height. With
  the 4× alone the sting comes 1.4 u ahead at the height of the prey's feet. So the game
  seems to draw it without the root's scale [inferred, not checked on screen]. The kit
  draws it at 4/3.5 of the model it reads (`enemies.ron`'s `size`): about 1.2 u tall and
  1.6 u long, its origin under its body.
- The moby's bounding sphere (moby +0x00) is 3.54 u (fixed point, ×1024): the class's
  0.886 × 4.
- **Its walker** (pvars +0x70 on): flag 4, flying level. Facing tolerance 20° (+0xA0),
  arriving 0.5 u (+0xA4).

### Set-up (0x3A2DA8)

- Its home is where it stands. Its height becomes 0.5 u over the ground below it (a line
  test down from 0.5 u above, 0x41A898), unless that is under 2.0 in the level's z, where
  it keeps its own.
- It draws its bob's phase and its chase's angle, and fills its reaction block
  (pvar +0x160).
- Walker 0.00444 u/frame², 0.1 u/frame (6 u/s), 0.00698, 0.209. Health 1 if the level
  gave none.
- Then state 1, sub-mode 0, sequence 1.

### Each frame

- **First part** (0x3A2AD8):
  - Its hits go through `enemy_take_hit`. Hit, it sets pvar +0x2D8 on every stinger of
    its moby group (0x3A3218).
  - Its health block goes through 0x4267D8, then it signs up as a target.
  - Every 8th frame by its number it searches from home: with sight +0x2C4 in sub-mode 0
    and +0x2CC otherwise.
- **Dead** (health at 0, outside sub-mode 3): it plays its sound 3 and throws out pieces
  (two particle sets from globals at 0x1DDCE4 and 0x1DDD30). Then it is removed at once:
  no death sequence.
- **After the states** (0x3A3110):
  - Its timers.
  - **Its bob:** its height less its last offset, plus 0.1 × sin of its phase (0x1DDD64),
    the phase moving on 200°/s (0x1DDD68). The offset starts at 0, so it bobs about its
    height; this moves it straight through the world.
  - **Its lean:** its +0xF0 eased 0.3 a frame (0x1DDD60) toward up to 70° (0x1DDD58),
    the share its walker's speed is of 0.1 u/frame, less its turn × 7 (0x1DDD5C)
    [not read further].

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 calm | On entering, a wait of 0–30 frames (+0x2D6). With a target once it's out: chase (state 3, sub-mode 2). Alerted by its group (+0x2D8) once it's out: state 2, sub-mode 1, its alert at least 480–600 |
| 1 alerted | A target: chase. Its alert (+0x2D0) out: state 1, sub-mode 0 |
| 2 fighting | Its height eases toward its target's: the hero's middle (0x1A4CB0, feet + 0.5) by at most 0.05 u a frame, but only while he has been on the ground (0x1A4F40); another moby's place by 0.0167. With no target it gives up at once: state 1 (sequence 1), sub-mode 0, its alert 580–600 |
| 3 reacting | `enemy_effects_update`: dying under a gun's effect it shrinks; at its end, chase with a target, else state 2, sub-mode 1, its alert 580–600 |

### States (+0x20)

Its sequences run two ticks a frame.

| State | Does | Ends |
|---|---|---|
| 1 **wander** | flies to points 1–3 u from home (kept in its level area, +0x300, if it has one), a new one within 0.75 u, on the walker at 0.00444 u/frame², 6 u/s, 0.00388, 0.291; its body turned to the point by `angle_approach(0.00388, 0.291)`. Its timer +0x2DC (300–530) is set but never read | never |
| 2 | nothing: it hovers where it is | by its sub-mode |
| 3 **chase** | on entering, a path to its target (0x42D038) and the walker at 0.00472 u/frame², 7 u/s, 0.00698, 0.209. Each frame the path steps (0x42CE28) and the walker goes toward the path's point along its bearing turned by its angle (`walker_path_step`), so it comes in on a curve | within 1.3 u of its target across the ground: **strike** (sequence 3 over 6 frames) |
| 4 **strike** | the walker at 0.0133, 18 u/s, 0.00698, 0.209, but not stepped, so it stops and only turns to its target (`walker_face`). Every frame a 0.5 u ball at its point 0, its sting (joint 9), hurts for pvar +0x44, pushing 1 | at the end: sequence 1 over 6 frames, the walker at 0.00444, 6 u/s, 0.00698, 0.209, **back off**; a target that isn't the hero, chase |
| 5 **back off** | on entering, a point 4–5 u beyond it from its target; it flies there (0x42DD88, the walker toward a point along its bearing) | within 0.5 u, or 121 frames in: chase |

### Where its points are [data, UYA NTSC, from Florana's core]

Class 0x19DB's point 0 is joint 9, the tip of its tail; point 1 is joint 11, its head.
Ahead, right, up from its origin, with its sequences' root scale, before the 4/3.5 the
kit draws it at. In sequence 1, flying, the sting is behind and above it (−0.50, 0,
0.45) and the head ahead (0.50, 0, 0.29). Through sequence 3 the tail curls up over its
back to frame 10 (−0.65, 0, 1.21), then strikes forward under its body: frame 14 (1.28,
0, −0.45), frame 16 (1.17, 0, −0.33), frame 18 (0.56, 0, −0.54), and back by frame 30
(−0.40, 0, 0.22). The kit's ball is where it is at frame 15 (1.22, 0, −0.39), through
frames 13–19.

### Not read yet

- The reaction block's own sequences (its four are 0 a still pose, 1 flying, 2 not
  played by its update, 3 the strike).
- The level areas and paths it keeps to, and the pieces' and sound's look.
- Whether the root's scale is really dropped (a screenshot of one beside the hero).
- A trace.

## Class 5805 (0x16AD), Florana's thrower [code, data, UYA NTSC, 2026-12-08; not traced]

A biped that throws a curved blade, class 0x175C, which homes in on its prey and swings
back round to its hand. It swings the same blade up close. The name is ours. The
addresses are Florana's: update 0x347610, pre-update 0x34AFD0 (the first frame runs the
set-up, 0x34B348), post-update 0x34B878, death 0x34B7D8, group alert 0x34B958, and the
check for a drop ahead 0x34BA10. The blade's update is 0x351308.

### Numbers on Florana [data]

The same in all 53 throwers' pvars, but for those marked.

| Pvar | Value | What |
|---|---|---|
| +0x30 | 4.0 | health; +0x34 the same as a half |
| +0x44, +0x45 | 3, 3 | damage of its swing, and of its blade |
| +0x2C4, +0x2CC | 16 u, 32 u | sight calm and otherwise, from home (+0xA00), 10 u up or down |
| +0x2E0 | the blade | its moby, class 0x175C |
| +0xA34 | 1 (50 of 53) | starts sitting (state 1, sequence 0x1C) rather than wandering (state 4) |
| +0xA78 | 1 (48 of 53) | giving up, it goes home (state 6) |
| +0xA30, +0xA44, +0xA54, +0xA4C | −1 | paths it follows, jumps, slides down (zip lines) [not read further] |

- The walker's speeds are two globals: 0x1DCFB4 = 2.6 u/s, walking, and 0x1DCFB0 = 7 u/s,
  running.
- In the image, 35 are in state 1 (sitting), 15 in 0x1A (hidden), 2 in 4 (wandering)
  and 1 in 5.
- **Set-up** (0x34B348): its home is where it stands, and it gets the grunt's reaction
  block numbers (pvar +0x160; reaction state 0x1E, hit sequence 24, death sequence 26).
  The walker is set at 0.0111 u/frame², 7 u/s, 0.00698, 0.209. It makes its blade and
  holds it on its point 0 (joint 56). Then it wanders (state 4, sequence 5), or sits
  (state 1, sequence 0x1C, from a random keyframe).
- **Each frame** (0x34AFD0): its health and hits go through `enemy_take_hit`. Hit, it
  alerts every thrower of its moby group (pvar +0x2D8), which wakes those still sitting.
  While its blade is in its hand it holds it on its point 0. Every frame, the target
  search runs from home, with the calm sight in sub-mode 0 and the other otherwise.

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 waiting | Wakes once its guard (pvar +0xA50) is dead or gone, and its group (+0xA64) is empty, or once alerted by its group. With a target, after 0–30 frames (+0x2D6), it runs (state 8, sequence 6), or first follows its path (state 0x27), or jumps (+0xA58: state 0x20 or 0x21) |
| 1 calm | A target: run (state 8, sub-mode 2) |
| 2 fighting | No target: a chance of 1 in 20 a frame of giving up. It stands (state 7, sequence 0), then goes home (state 6, sequence 5) if +0xA78, alert for 580–600 frames |
| 3 reacting | The reaction (`enemy_effects_update`): back to running if it has a target, else as giving up |

### States (+0x20)

Frames are the sequence's; its sequences run two ticks a frame.

| State | Does | Ends |
|---|---|---|
| 3 stand | sequence 1 or 2 | at the end: wander |
| 4 wander | to a point 2–5 u from home (later 2–6), a new one within 0.75 u. The walker is at 0.00444 u/frame², 2.6 u/s, 0.00126, 0.105. Its body turns at most 0.0233 rad/frame (80°/s) | after 300–530 frames: stand |
| 6 home | runs home on the slow walker | within 0.5 u: stand |
| 8 **run** | at its target on the fast walker (0.0111, 7 u/s, 0.00698, 0.209) | Its target within 10 u and 15° of its facing, with nothing between (0x3D1388): **throw** (0xD, sequence 17, blended over 6–8 frames). Within 3 u and 15°: **swing** (0x14, sequence 22). The swing's check comes second, so it wins |
| 0xD **throw** | holds. At frame 18 the blade leaves (below), its goal its target. Its speed is 0.4167 u/frame (25 u/s) along its hand joint's axis, and it turns 0.25 of its angle a frame (0.32 with the target within 6 u) | at frame 23: steps aside, left (0x11, sequence 19) or right (0x12, sequence 20) at random; or, with pvar +0xA70, waits (0x10, sequence 18) |
| 0x11, 0x12 **step aside** | toward a point 5 u to its left or right, on the walker at 0.00444, 4 u/s, 0.00126, 0.105, without turning (0x42DDE0). Two joint layers turn its head and body half each toward the blade | the blade back: **catch** (0x13, sequence 21 from frame 1, over 3 frames) |
| 0x13 catch | holds; clears the blade's trail | at frame 27: run, or to its jump point (0xB) |
| 0x14 **swing** | holds. From frame 15, each frame, a 0.6 u ball at the blade in its hand hurts for pvar +0x44 | at the end: 0x1C (sequence 4), then run |
| 0x18, 0x19 | jumps down from a ledge toward a point 4 u ahead, turning round at the bottom | landed: run |
| 0x1F–0x21 | hops along its facing, its height eased to 1.5 u over where it started (4.5 for 0x20) through frames 8–16 of sequence 12, then down to the ground by frame 24. 0x1F follows a drop of more than 1 u found 2 u ahead (0x34BA10), with ground within 5 u below 3.5 u ahead | at the end: run |
| 0x23–0x28 | grabs a path (a zip line), hangs 3.75 u under it, slides along it speeding up by 0.00167 u/frame² to 0.233 u/frame, then drops off, hurting what it touches | landed: run |
| 0x1B | in water or a death plane: sinks, with splashes | |

### The blade (class 0x175C, update 0x351308)

Its pvars: +0x00 velocity, +0x14 turn share, +0x18 and +0x1C two copies drawn behind it
(also class 0x175C), +0x20 the target, +0x24 its sound, +0x30 its goal. Each frame:

- **Leaving** (state 0):
  - Its turn eases toward 0.1 by 0.0075 a frame.
  - It keeps its speed, and its rise or fall is set to reach the goal's height as it
    covers the ground to it (`ballistic_launch_speed` with no gravity).
  - It moves, then turns that share of the angle between its way and the way to its
    goal across the ground (0x420738).
  - While it is more than 4 u from its goal, the goal is its target again: the hero's
    middle (0x1A4CB0), or another moby 1 u up.
  - Within 1.5 u of its goal, or meeting the world (a 0.25 u sphere, 0x3D23D8), it turns
    back (state 1). Its goal becomes its thrower, its turn 0.0025, or 1 if it met the
    world.
- **Coming back** (state 1):
  - Its turn eases toward 0.35.
  - Its goal is its thrower's point 0, the hand.
  - Within 3 u of the hand, or after 300 frames, it is caught. It is hidden and its
    thrower's +0xBC cleared.
- **Hurting:** every frame, a 0.35 u ball at its point 0 hurts for its thrower's pvar
  +0x45, pushing along its way.
- **Looks:** it spins −0.64 rad a frame about its up axis, and keeps a trail of its last
  16 places (0x351210, drawn by 0x3510F8).
- **With a low share** the blade sails on past its target, then swings round in a wide
  curve back to the hand. Turned back by a wall, it comes straight back.
- **The thrower dying** frees the blade and its copies (0x34B7D8).

### Where its points are [data, UYA NTSC, from Florana's core]

Measured as for Veldin's ("Where the attacks' points are"), class 0x16AD's point 0 (joint
56): ahead, right, up.

- At frame 18 of sequence 17, as the blade leaves: (1.62, 0.67, 1.26).
- Through sequence 22, the swing: frame 15 (−0.99, 0.86, 1.72), frame 20 (2.36, −0.37,
  0.78), frame 25 (1.59, −0.73, 0.48), frame 30 (1.43, 0.53, 0.94), frame 35 (0.03, 0.87,
  1.87).

### Not read yet

- The paths, jumps and zip lines it follows (`PTR_DAT_0021c780`), the guard and groups
  it waits on, and the reaction table's own sequences.
- The walker's sideways step (0x42DDE0), and the trail's and copies' drawing.
- The blade's initial way: its hand joint's axis, not checked against the model.
- A trace of a throw.

## The Aquatos sewers' enemies [code, data, UYA NTSC, 2026-12-09]

- **The image:** `cache/ghidra/ee/uya-sewers.ee.bin`, the EE memory of
  `uyantsc-sewers-swim.p2s` (its SHA-1 matches), in the Ghidra project `uya-sewers`. The
  moby array's base pointer is at 0x1DEC9C. `enemy_find_target` is at 0x41D298.
- **Its enemies**, the classes whose update reaches `enemy_find_target` (the level's table
  of pointer, class and update, 12-byte records, at 0x2F3A08 and on at 0x2F3B10):

  | Class | Count | What it is |
  |---|---|---|
  | 6559 (0x199F) | 39 | the lurker, below |
  | 6594 (0x19C2) | 16 | the dropper, the lurker's kin, below |
  | 7005 (0x1B5D) | 321 | the small crawler, below |
  | 7006 (0x1B5E) | 236 | the middle crawler, below |
  | 7007 (0x1B5F) | 120 | the large crawler, below |

  The counts are mobies in the image, most of them waiting hidden for their spawners.

## Classes 7005–7007 (0x1B5D–0x1B5F), the sewers' crawlers [code, data, UYA NTSC, 2026-12-09; not traced]

Three sizes of one many-legged creature, on one code with a block of numbers each. They
wait hidden until a spawner lets them out, grow in, then idle or wander near home until
they see prey; they chase it and lunge in with their mouths. The two smaller sizes die
from any hit by tumbling away from the hitter and bursting, which hurts the enemies they
meet; the largest takes four hits, reacting to each. They walk on walls and ceilings,
keeping their own up. The name is ours. The addresses are the sewers' image's.

| | Small 0x1B5D | Middle 0x1B5E | Large 0x1B5F |
|---|---|---|---|
| Update | 0x399E28 | 0x39B7D0 | 0x39D400 |
| Numbers | 0x1DDE00 | 0x1DDF40 | 0x1DE080 |
| Health (pvar +0x30) | 1 | 1 | 4 |
| Damage of its lunge (+0x44) | 3 | 7 | 9 |
| Size of its joints at rest | 1.0 u tall, 2 u across | 1.5 u, 3.5 u | 2.3 u, 3.8 u |
| Sequence lengths, in ticks | 60, 320, 60, 120, 60 | 60, 320, 56, 120, 72 | 60, 322, 60, 120, 74, 62 |

The three updates are the same code (0x1B5D's first part 0x39AF78, set-up 0x39B2D8,
post-update 0x39B520, group alert 0x39B620). Each reads its own block, 0x140 bytes apart:

| Offset | Small, middle, large | What |
|---|---|---|
| +0x00, +0x04 | 4 u/s; 16, 200, 200 u/s² | its walker's speed and acceleration chasing (×1/60 and ×1/3600 into `walker_set_params`); wandering at half |
| +0x08 | 3, 5, 5 u | its lunge's reach |
| +0x0C | 0.5 | the least dot of its facing and the way to its prey for a lunge |
| +0x10, +0x14 | 20, 40, 40 u/s; 40, 80, 80 u/s² | its fast walker for the lunge's rush |
| +0x18 | 6 | steps of the rush a frame |
| +0x1C | 4, 5, 5 | the tumble's sequence speed |
| +0x20, +0x24 | 10 u/s and 800 u/s², then 5 and 200 for the others | the tumble's walker |
| +0x28, +0x2C | 0.5 u at 0.7 u up, 0.8 at 0.9, 1.0 at 1.2 | the ball it probes with as it tumbles (the large one's go unused) |
| +0x34 | 400 | frames of wandering before it idles |
| +0x3C | 300 | one time in this many a frame, chasing, it pauses |

### States (+0x20)

Its sequences run two ticks a frame: 0 walking, 1 idle, 2 appearing, 3 the pause and the
tumble, 4 the lunge, and the large one's 5 its hit.

| State | Does | Ends |
|---|---|---|
| 1 | waits hidden for its spawner | let out: state 2 |
| 2 **appear** | its scale grows to full over 30 frames | idle |
| 3 **idle** | sequence 1 | with prey, one time in 60 a frame or after 60 frames: chase |
| 4 **wander** | at half speed to points 4–8 u from home, a new one within 0.75 u | after 400 frames, or seeing prey: idle |
| 5 **alerted** | by its group (0x39B620) | |
| 6 **chase** | its walker toward its prey's place (pvar +0x160). One time in 300 a frame: pause. Within +0x08 of it and facing it (dot above +0x0C): **lunge**, sequence 4, blend 10 | no prey: wander |
| 6 **lunge** (sub-state +0xBC 1) | through frames 11–18, while more than 1.75 u from its prey's place, +0x18 steps toward it a frame, each a sixth of the way left as far as its fast walker allows, with its walker's arrival distance (+0xA4) at 0 meanwhile. After the steps, a 1.1 u ball at its point 0 hurts for +0x44, pushing 1.5 (`ball_damage_at_point`, mobies too when its target isn't the hero) | at the end: chase. One of them (0x1A73E8) pauses instead |
| 7 **pause** | sequence 3 | at the end: back to what it was doing |
| 8 **tumble** (small and middle) | any killing hit: it faces its hitter and goes backward on its tumble walker, sequence 3 at speed +0x1C, probing a ball of +0x28 at +0x2C along its up. Meeting something, it bursts there, hurting for 5, push 1 (flags 0x10000: mobies, not the hero [inferred]) | it bursts one time in 60 ÷ its rate a frame, or at the sequence's end |
| 8 **hit** (large) | sequence 5 | at the end: chase |
| 9 | bursts and is removed | |

- **Its sight** keeps to its level areas (pvars +0x180, +0x188, `enemy_find_target`'s other
  argument), not a distance.

### Where its points are [data, UYA NTSC, from the sewers' core, level 28]

Point 0, its mouth, at frame 15 of sequence 4 as it rushes in, ahead, right and up from
its origin: small (0.20, 0, 0.38), middle (0.36, 0, 0.88), large (1.54, 0.09, 0.56).

### In the kit

`EnemyKind::CrawlerSmall`, `CrawlerMid` and `CrawlerBig` (`rac_demo/src/enemy/crawler.rs`,
`enemies.ron`) run them on the grunt's brain, in the open south-west of the demo level.
Stand-ins: a sight of 12 u calm and 20 u otherwise for its level areas; it stops at the
hero's body as it chases and rushes, where the game's collision would stop it; the
pushes. Left out: walking on walls and ceilings, waiting for spawners and appearing, the
group alert, the one that pauses after a lunge, sounds and particles.

### Not read yet

- The spawners, and what the group alert does.
- The reaction block's own sequences, and the tumble's burst's effect.
- A trace.

## Classes 6559 and 6594 (0x199F, 0x19C2), the sewers' lurkers [code, data, UYA NTSC, 2026-12-09; not traced]

Two big creatures on one design, drawn at 1.25× their classes' scale: about 6.4 u and
8.5 u tall. Each waits hidden until its prey comes near. The lurker (0x199F) then bursts
out through a cover at one end of its route, and the dropper (0x19C2) drops in from
above. They walk their routes and stop to lob volleys of blobs at their prey. Without a
route they walk at their prey and swipe. The names are ours. The addresses are the
sewers' image's.

| | Lurker 0x199F | Dropper 0x19C2 |
|---|---|---|
| Update | 0x38E738 | 0x3915C8 |
| First part (hits, search) | 0x38FAE8 | 0x3926B8 |
| Set-up | 0x38FC30 | 0x392800 |
| Death | 0x38FF08 | 0x392AF8 |
| Post-update | 0x390288 | 0x392C48 |
| Numbers | 0x1DDC70 | 0x1DDCD8 |
| Health (pvar +0x30) | 40 | 20 |
| Damage of its blobs | 13 (pvar +0x44) | 5 (fixed) |
| In the image | 39, hidden (state 0xB, sub-mode 3) | 16, hidden above (state 0xC, sub-mode 4) |
| Sequences, in ticks | 122, 182, 80, 80, 20, 60, 120, 80, 120, 28, 30, 60, 60 | 120, 180, 80, 80, 20, 62, 120, 122, 80 |

- **Its set-up:**
  - Its scale is 1.25× its class's.
  - Its walker gets 0.0111 u/frame² (40 u/s²) and 0.1 u/frame (6 u/s), turning at
    0.00698 rad/frame² and at most 0.209 rad/frame (720°/s). It faces within 20° (+0xA0)
    and arrives within 0.5 u (+0xA4).
  - Health is 20 if unset.
  - Its reaction block plays sequence 7 for a hit and for its death (the dropper's 8),
    with no launch. It grades at 0.2 and 0.75 of its health, and its reaction runs in
    sub-mode 2.
  - With a cover (pvars +0x2E0, +0x2F8, mobies), it is hidden: state 0xB, sub-mode 3, no
    collision.
  - If a level byte records it as killed already, it and its covers are removed
    [inferred].
- **Its search** (first part): `enemy_find_target` with 10 and 1, within its level areas
  (pvars +0x304, +0x308; the dropper's +0x324, +0x328).
- **Its routes:** two each (lurker pvars +0x2D0 and +0x2E8, dropper's +0x2F0 and +0x308),
  each an index into the level's paths (0x21C940). Every one in the image has the first.
  Its triggers (lurker +0x2D4–+0x2E4, the second set +0x2EC–+0x2FC):
  - a level area its prey enters (`0x41CB00`, the area test);
  - a watched moby that is gone, or within 7 u of its prey;
  - a moby that dies.
- **Its blobs** (class 0x1A98, made by 0x393930, update 0x393440): each frame it moves on
  its velocity and falls by 30 u/s² (`0x1DDC80`). It is tested against mobies (a 0.1 u
  ball) and along its line against the world.
  - Touching the world, it bounces at a third of its speed. Touching a moby but its
    maker, it stops. Either way it bursts the next frame: a 0.5 u ball (`0x1DDD08`) hurts
    the hero for its damage, push 1, with ten splashes of particles.
  - It goes after 300 frames (`0x1DDD04`), or once nearly still.

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 0xB, 0xC | hidden (sub-mode 3), or the dropper hidden above (sub-mode 4) | triggered: shown, collision back; with a cover, **emerge**; the dropper **falls** |
| 2 **emerge** | put at the end of its route nearer home (pvar +0x2C0), facing its prey; sequence 0. Past frame 20 its cover is removed with an effect (`0x4151D0` with 20 [inferred: a frame test]) | at the end: **walk** |
| 10 **fall** (the dropper) | sequence 8; falls 0.583 u a frame (35 u/s) to the ground under it, about 5 u in the image | at the end: **walk** (sequence 2, blend 8) |
| 1 | idle, sequence 1 | with prey (by its sub-mode): **walk** |
| 4 **walk** | on entering, its walker set for a path and sent along its route to the end farther from home (`0x420AF0`), sequence 2. With a route, each frame (`0x420788`, true at the route's end). Without one, at its prey (`walker_step`) | its prey leaving its area: **home**. Without a route, within 4 u (`0x1DDC84`): **swipe**. With one, at the route's end, after 60 frames in the state, or its prey more than 3 u above or below: **aim**; and within 6 u, **aim** too, overriding the swipe, so with a route it never swipes |
| 6 **home** | sequence 3; walks to home | within its arrival distance: state 1 |
| 7 **aim** | turns to its prey (`walker_face`), sequence 4 | at the end: **shoot** (sequence 5, blend 3) |
| 8 **shoot** | turns to it. Past frame 2, a blob a frame from its point 2, 5 of them (`0x1DDC70`). Each is aimed at its prey's place, all after the first off by up to 0.05× the distance (`0x1DDC74`, `0x412F60`), at 1.5× the distance a second (`0x1DDC7C`), its rise solved to come down there (`0x40E9F8`) | at the end: **walk** |
| 9 **swipe** | turns to it, sequence 6. Past frame 11 to 20 a 1 u ball at its point 0, and past frame 26 to 32 one at its point 1, each hurting the hero for 5, push 1.5 (`ball_damage_at_point`) | at the end: **walk** |

- **Walking**, each frame it also hurts other mobies within 4 u of it for 8, push 1 (the
  dropper 3 u and 5; `0x40D8E8` with flags 0x10000, not the hero) [inferred: it tramples
  what is in its way].
- **A hit** (sub-mode 2): its reaction. Then with a target it walks, or with none it idles.
- **Dying**, it leaves a pickup (class 0x8C4, 1.5 u up) unless a level byte says not, and
  removes its covers. From its points 4–7 it throws splashes, each with a harmless blob.

### Where its points are [data, UYA NTSC, from the sewers' core, level 28]

At its class's scale, ahead, right and up, before the 1.25 it is drawn at:
- **Point 0 through its swipe** (sequence 6): up at its right at frame 11 (2.04, 2.51,
  3.01), down in front at frame 13 (3.91, 0.06, 1.38). It sweeps across to (3.13, −0.73,
  1.01) at frame 17 and (2.74, 0.01, 1.10) at frame 20. The dropper's is much the same.
- **Point 1:** down in front at frame 28: the lurker's (3.48, −0.50, 1.89), the dropper's
  (3.91, 0.01, 1.39). Then out to its right by frame 30.
- **Point 2, its mouth,** at frame 3.5 of sequence 5: (0.55, −0.06, 2.32).

### In the kit

`EnemyKind::Lurker` and `Dropper` (`rac_demo/src/enemy/lurker.rs`, `enemies.ron`) run them
on the grunt's brain. The lurker stands west of the crawlers' nest on a 16 u route; the
dropper stands west of the pool with no route, so it swipes.
- **Stand-ins:**
  - What wakes them is prey within 16 u, where the game's are level areas and watched
    mobies.
  - Losing prey is the grunt's.
  - The swipe's balls stay where the points are at frames 17 and 28.
  - The blob is a 0.5 u ball for both its touch and its burst.
  - Its look is the kit's placeholder shot.
- **Left out:** the covers, the trampling, what it leaves dying, and sounds.
- At the kit hero's 10 health, one of the lurker's blobs (13) kills him.

### Not read yet

- The reaction block's sequences beyond the hit, and sequences 7–12 of the lurker.
- What +0x234 is: it gates its sub-mode 0 and the end of a reaction [inferred: it has a
  target].
- The path walker (`0x4207D8`) and the walker's path settings (+0x78, +0x7C 0.7, +0x80
  4π).
- A trace.

## The Crash Site's enemies [code, data, UYA NTSC, 2026-12-14]

- **The image:** `cache/ghidra/ee/uya-crash.ee.bin`, the EE memory of
  `uyantsc-crash-play.p2s` (level 17), in the Ghidra project `uya-crash`. Addresses are in
  `re/SCUS-97353/symbols-crash.toml`.
- **Finding a level's moby array:** the core keeps a pointer to it at 0x1A57D8 (and
  0x780F8, 0x1A61DC, 0x1A71A0), at the same address in every level's image read; the
  sewers' 0x1DEC9C is a copy in their level data that other levels don't have.
  `enemy_find_target` is at 0x42D5F8, found by its first nine instructions.
- **Its enemies**, the classes whose update reaches `enemy_find_target` (the level's table
  of pointer, class and update, 12-byte records, around 0x2FE280–0x2FE840):

  | Class | Count | Update | Also placed on (the disc's moby lists) | What it is |
  |---|---|---|---|---|
  | 5669 (0x1625) | 67 | 0x34FA90 | levels 5, 10, 14 | the trooper, below; the heavy's shots pass through it |
  | 7132 (0x1BDC) | 39 | 0x3A8488 | levels 5, 6, 21 | the sparker, below |
  | 7176 (0x1C08) | 8 | 0x3AAB60 | levels 5, 11 | the heavy, below |

- **A hit's reaction** is Veldin's, the same code (`enemy_react`, 0x42A068; "Hit
  reactions" and "Launches the models carry", above). The sparker's model carries no
  launch; the heavy's is empty.

## Class 7176 (0x1C08), the Crash Site's heavy [code, data, UYA NTSC, 2026-12-14; not traced]

A big hovering robot with a gun on each arm (its model has no legs and floats over its
origin). Seeing prey, it runs in along its path if it has one, then closes in to 25 u,
raises its guns and fires them in turn for 240 frames, then lowers them and closes in
again. The three largest on the Crash Site are rooted and turn where they stand. The name
is ours. The addresses are the Crash Site's image's.

### Numbers on the Crash Site [data]

| | Walking (5) | Rooted (3) |
|---|---|---|
| Scale (moby +0x2C) | 0.3379 (half its class's 0.6758; one is 0.5069) | 0.6758 |
| Health (pvar +0x30) | 140 | 140 |
| Shot damage (pvar +0x44, a byte) | 40 | 40 |
| Shot speed (pvar +0x40C, u/s) | 20–50 (30 the first) | 25, 25, 50 |
| Path speed (pvar +0x404, u/s) | 5–22 (20 the first) | unused |
| Path (pvar +0x2FC) | 6 of the 8 have one | none |
| Rooted (pvar +0x428) | 0 | 1 |
| Teleports in (pvar +0x424) | 1 | 1 |

On level 5 (from the disc's moby list, not memory) its health is 40, its shots' damage 15,
their speed 30–35 and its path speed 14–20.

### Set-up (`heavy_init`, on state 0)

- Its walker: 0.00833 u/frame² (30 u/s²), 0.1667 u/frame (10 u/s), turning at 0.00698
  rad/frame² (1440°/s²) and at most 0.209 rad/frame (720°/s); facing within 20° (+0xA0),
  arriving 0.5 u (+0xA4).
- Health 100 if unset.
- Its reaction block (+0x160): state 10, sub-mode 3, its hit sequences (+0x171, +0x172) 0,
  no launch; a hit plays sequence 6, the one its model tags (above).
- With pvar +0x424 it is hidden until it teleports in (`0x3E3200`'s effect as its
  sub-mode 2 begins).
- Idle: state 1, sub-mode 0, sequence 0.

### Each frame (`heavy_pre_update`)

- A hit (`0x429940`) plays a sound, sets +0x42A (its search then reaches 256 u, any level
  area) and calls its group (`heavy_alert_group`: every moby of its class in its group
  gets +0x2F8 = 1).
- The target search: calm (sub-mode 0) within pvar +0x2E4 (32) in level area +0x2E0;
  otherwise within +0x2EC (48) in area +0x2E8; 10 u above or below.
- Its target's place (pvar +0x220) is the hero's position, his feet, with no height
  added (`enemy_find_target` adds one for other mobies).

### Sub-modes (+0x95)

- **0, calm:** on its first frame a notice of 0–30 frames (+0x2F6). With prey, or called
  by its group, once the notice is out: close in (state 5, sub-mode 2, sequence 1), or
  run its path (state 4), or go to a cover point (state 6) when its area (+0x408) has
  points.
- **1, alert:** with prey, the same at once; without, once +0x2F0 is out, idle.
- **2, fighting:** losing its prey, it plays sequence 0 and stands alert: state 3,
  sub-mode 1, +0x2F0 580–600 frames.
- **3, a hit's reaction:** dead, it dies; at its end, close in, or stand alert.

### States (+0x20)

| State | What it does | Then |
|---|---|---|
| 4 run its path | its walker set to pvar +0x404 u/s and 2.5× that per second², along its path (`0x4320A8`), turning to its prey | at the path's end, close in; nothing sets the walker back, so it closes in at the path's speed |
| 5 close in | walks at its target's place (`0x430938`); rooted, not at all | within 25 u (3D), or at once rooted: aim |
| 6 cover | to the point of its area's that suits (nearest its prey of those over 2 u from it) | within 1 u, facing its prey within 16°: aim |
| 7 aim | sequence 3, turning to its prey (`0x431F00`; rooted `heavy_turn_rooted`) | at its end: fire (sequence 4, blend 10) |
| 8 fire | sequence 4, looped, turning to its prey; its guns' joints pitched to it (+0x364, +0x3E4). At frames 2, 6, … 26 a shot from its point 2, at 4, 8, … 28 from its point 3, each straight at its target's place: about 57 shots in all | after 240 frames: lower (sequence 5, blend 10) |
| 9 lower | sequence 5 | at its end: close in, or cover |

### The shot (class 0xD1B, `enemy_bolt_shot_spawn` 0x324878, update 0x324418)

- A line, not a ball: its head moves its speed (the spawn's u/s ÷ 60 a frame) along its
  way for 50 frames, a line test (`0x3D4540`) from where it was hurting the first thing it
  meets, with a hit record of its damage and a push of 0.0667 u/frame along its way
  (flags 0x10001: the hero and mobies). It passes its maker and class 0x1625.
- After 50 frames it waits for its tail to catch up, and is gone by frame 180.

### Death (`heavy_die`)

An explosion, then the death list (`0x428A20`); no death sequence. On level 17 it counts
kills (0x1D67BC), and at 40 calls `0x42FE58(0x13)` [not read: what that opens].

### Where its points are [data, UYA NTSC, from the Crash Site's core]

At its class's scale, ahead, right, up: its point 2 (the right gun) at frame 2 of
sequence 4 (5.70, 5.22, 6.73); its point 3 (the left gun) at frame 4 (5.42, −5.61, 6.15).
The joints reach 8.9 u up and its head (point 4) 10.3 u, so it is about 10.4 u tall at its
class's scale and 5.2 u at the walking ones' half.

### In the kit

`rac_demo`'s `heavy.rs`, kinds `Heavy` (half scale, a route) and `HeavyRooted`, with its
numbers above. Its shots are the kit's balls (0.3 u), aimed 0.5 u over its prey's feet so
they meet the kit hero's body rather than the ground before him [stand-in]. A hit plays
sequence 6; a flinch nothing. Seen on Xvfb with both placed 30 u from the demo's start: they
turn to the hero and fire, and at 40 a shot the hero (10 health) dies at the first.

### Not read yet

- The cover points (state 6) beyond the outline above, its level areas, and the teleport.
- The guns' pitch (`0x425EC8`) and what moby +0x42 is when it fires (the code fires only
  while it is 4).
- Sequence 2.
- A trace.

## Class 7132 (0x1BDC), the Crash Site's sparker [code, data, UYA NTSC, 2026-12-14; not traced]

A small creature, about 1.5 u tall, that wanders round its home, walks up to its prey,
charges sparks in its hands and zaps from both. The name is ours. The addresses are the
Crash Site's image's: update 0x3A8488, pre-update 0x3A9BB0, set-up 0x3A9E60, death
0x3AA0E8, post-update 0x3AA2A0, its group's alert 0x3AA438.

### Numbers on the Crash Site [data]

Health 5 (pvar +0x30; 1 if unset), its zaps' damage 30 (+0x44), its size its class's
(scale 0.0698). It looks within 16 u calm (pvar +0x2C4, area +0x2C0) and 32 u otherwise
(+0x2CC, area +0x2C8), 10 u above or below.

### Set-up

- Its walker: 0.00444 u/frame² (16 u/s²), 0.0833 u/frame (5 u/s), turning at 0.00698
  rad/frame² (1440°/s²) and at most 0.2094 rad/frame (720°/s); facing within 20° (+0xA0).
- Its reaction block (+0x160): state 0xB, sub-mode 3, +0x11 0, no launch speeds (+0x1C to
  +0x2C stay 0). Its model tags no sequences, so a hit plays sequence 0.
- It starts wandering (state 3, sequence 3), or along its path (state 1) when pvar +0x2F0
  isn't −1. With pvar +0x2F4 it flies (other levels).

### Sub-modes

- **0, calm:** with prey, a notice of 0–30 frames (+0x2D6), then it alerts its group, plays
  sequence 3 and walks at its prey (state 7, sub-mode 2); with a path, state 5.
- **1, alert:** with prey, state 7; without, once +0x2D0 is out, idle (state 2,
  sub-mode 0).
- **2, fighting:** losing its prey, it stands alert: state 4, sub-mode 1, +0x2D0 580–600.
- **3, a hit's reaction:** dead, it dies; at its end, state 7 with prey, else stands
  alert.

### States

| State | What it does | Then |
|---|---|---|
| 2 idle | sequence 1 (240 ticks) | at its end: wander (sequence 3) |
| 3 wander | on entry a point at a random bearing 4–8 u from home (+0x310), 300–530 frames (+0x2D4), its walker 0.00222 u/frame² and 0.0417 u/frame (8 u/s², 2.5 u/s); it moves along its facing (`0x430A88`), turning slowly to its point (`0x4200C8`: 0.00126 rad/frame², 0.01745 rad/frame, about 260°/s² and 60°/s); within 0.75 u a new point 2–6 u from home | its time out: idle |
| 5 path | along its path | then state 7 |
| 6 | wanders as 3 until +0xBC reaches 0 | state 7 |
| 7 approach | its walker back to 16 u/s² and 5 u/s, walking at its target's place (`0x430938`) | within 1.8 u, facing it within 15°: charge (sequence 0, blend 10) |
| 8 charge | turns to its prey (`0x431F00`), sparks growing at its points 3 and 4 | 41 frames in: strike (sequence 4, blend 10) |
| 9 strike | sequence 4 (60 ticks); at frame 4 it marks its target's place (+0x2E0); at frame 8 a zap from each of its points 3 and 4 (`0x3A4AE0`), ending at hand + (mark − hand) × 1.5, at most 2.75 u from the hand | at its end: back off (sequence 3) |
| 10 back off | to its home plus a random offset within 0.5 u | within 0.5 u: state 7 |

### The zap (class 0x1B6F, update 0x3A4C60)

Held to its maker's point. On its first frame a line test against the world (flags 2)
cuts its end, then one against mobies (flags 0) finds what it meets, and a 0.25 u ball of
its maker's damage lands where it meets it, pushing along its line. It is drawn for 20
frames (0x1DE1D0), sparking, then gone.

### Death

It explodes (`0x4286F0`); with pvar +0x324 it comes back at its start (`0x3AA228`).

### Where its points are [data, UYA NTSC, from the Crash Site's core]

At its class's scale, ahead, right, up, frame 8 of sequence 4: point 3 (0.88, 0.57,
1.30), point 4 (0.57, −0.83, 1.39). Its sequences' lengths in ticks: 90, 240, 282, 42,
60, 26, 42, 90.

### In the kit

`rac_demo`'s `sparker.rs`, kind `Sparker`, with its numbers above. Its zap is the kit's
still beam from the hand to the cut end, hurting each hero once along its line through
its 20 frames, with no push [stand-in: the game's hurts on its first frame only, pushing
along its line]. Seen on Xvfb with two placed 10 u from the demo's start for one run: they
walk up to the hero and strike, and he dies (30 a zap to his 10 health). The zap's looks
weren't caught on a frame, and a fighter was overhead, so what killed him is inferred; that
the zaps hit is checked by `tests/sparker.rs`.

### Not read yet

- Its paths (state 1, 5), its flying (+0x2F4; class 7020 is its flying kin, below), state 6's +0xBC, and its group's alert.
- The sparks as it charges, its sounds, and the count of kills on the Crash Site.
- A trace.

## Class 5669 (0x1625), the Crash Site's trooper [code, data, UYA NTSC, 2026-12-24; not traced]

A rifleman about 2.5 u tall with a jetpack, in two halves: its legs are the moby, and its
top is a second one, class 5648 (0x1610), kept at pvar +0x3EC. It holds a place and fires
bursts from it, standing, crouched or from behind cover, and fires to the side as it runs.
The name is ours. The addresses are the Crash Site's image's: update 0x34FA90, pre-update
0x353160, set-up 0x353560, death 0x353E30, post-update 0x354148.

### Numbers on the Crash Site [data, its 67]

- Health 50 (pvar +0x30; 10 if unset). Damage 35, its shots' (+0x44) and its swing's
  (+0x45) alike. Its size 1.25× its class's, both halves (set-up).
- It looks within 16 u calm (+0x374, area +0x370) and 32 u otherwise (+0x37C, area
  +0x378), 10 u above or below; anywhere once its group is hurt (+0x3D8).

  | Pvar | What it is | On the Crash Site |
  |---|---|---|
  | +0x380, +0x384 | paths for goals 3 and 2 | 9 and 32 have one |
  | +0x388 | a place to hold (goal 4) | 17 |
  | +0x38C | an area whose points are cover (goal 5) | 13 |
  | +0x394 | fires as it runs | 35 |
  | +0x398 | with no goal left, holds where it is | 57 |
  | +0x3A0 | hidden until it teleports in | 60 |
  | +0x3BC | flying speed along goal 2's path, u/s | 7.5 (57), 11–20.5 |
  | +0x3DA | walks on walls and ceilings (moby flag 0x100) | 9 |
  | +0x3F8 | takes off to fly its path, landing at its end, but only without +0x3FC | 21, all with +0x3FC, so none does |
  | +0x3FC | always flies | 24 |

### Set-up

- Its walker: 0.00833 u/frame² (30 u/s²), 0.125 u/frame (7.5 u/s), turning at 0.01454
  rad/frame² (3000°/s²) and at most 0.1454 rad/frame (500°/s); facing within 50° (+0xA0).
  Patrolling it walks at 0.0433 u/frame (2.6 u/s).
- Its reaction block (+0x160): state 6, sub-mode 3, its hits 16 and 17 (as its model tags
  them), launched 0.25 u/frame across and 0.0167 up, falling at 0.00417 and 0.0181
  u/frame² — used for neither, as both sequences carry their own ("Launches the models
  carry"): a hit staggers it where it stands, and a big one slides it back at 12 u/s.

### Its top (`0x352978`)

It stands at its legs' point 0. Its +0x20 is a set of flags: 4, its axes are the waist's,
else its legs' (level); 1, it turns to its prey, never past square to its legs; 2, its head
follows its prey too, up to 60°; 0x10, unmoved; 8, reset. It turns to its prey 0.05 a frame
(twice that in sequences 7, 11 and 14) until it is on it, then stays on it while it is
within 16° or so; back to its legs' way, 0.15.

### Goals (pvar +0x3E0, picked by `0x354790`)

Its path +0x384 (goal 2) while it has one; then its place +0x388 (4), its path +0x380 (3),
its cover (5), where it stands (4, with +0x398), or else its prey (1), which it runs at,
weaving 5–10° off, to swing.

### Sub-modes

- **0, calm:** with prey, 0–30 frames (+0x3D6), then state 10.
- **1, alert:** with prey, state 10; without, once +0x3D0 is out, calm.
- **2, fighting:** losing its prey, unless on goal 2, state 1 alert, its rifle still up
  (sequence 8), +0x3D0 580–600.
- **3, a hit's reaction:** dead, it dies; at its end, state 10, or 0x10 with its prey near.

### States

"Low" and "high" are line tests 3 u toward its prey, 0.5 and 2 u over its feet
(`0x3543F0`), its own class not counting. "Near" is within 3 u, its prey's height within
1.5 u of 1 u over its feet (`0x34F820`).

| State | What it does | Then |
|---|---|---|
| 1 stand | sequence 0 (2 alert), or its patrol path (+0x390) | one frame in 300: 2 |
| 2 look round | sequence 1 (3 alert) | at its end: 1 |
| 3–5, 7 hidden | waits for what brings it in | teleports in |
| 8, 9 | growing in from a ship; walking to a place | 1 or 10 |
| 10 go | sequence 6 along its goal. With +0x394, when its top's sequence ends with its prey before it, not near, and high clear: its top alone raises (7), then fires three (8), all at 2×, then runs on (6) | within 0.75 u of its place: 0xD with low blocked, else 0xB. Near: 0x10. Blocked for 61 frames: its place is where it is |
| 0xB take aim | with low blocked, or half the time with its prey 8 u off or more, it stands: raising (7), keeping its aim (8), or up from its crouch (14); else it crouches (11, or 12 if it is). It turns to its prey through 7, 11 and 14 | at its end: 0xC |
| 0xC aim | sequence 8, or 12 crouched; turns only to prey behind it | after 76 frames: 0xE. Near: 0x10. Its prey behind it, or 301 frames: 10 or 0xB |
| 0xD in cover | crouches (11, then 12), its top in 2 | after 120 frames up (14) if low is blocked, or two times in three with its prey 8 u off, else crouched, raising its rifle (its top in 7); then 0xC |
| 0xE fire | a shot, sequence 9 (13 crouched) at 12×, so one every 5 frames; five, the last at 1× | 0xC, or 0xD with low blocked; off goal 4, 0xF |
| 0xF lower | sequence 10 (14 crouched) | 10 |
| 0x10 swing | sequence 15 at 2×, turning to its prey; at frames 15 to 20 a 1.3 u ball midway between its top's points 0 and 1 | at its end, back to what it was doing |
| 0x11, 0x12 | taking off (18, then 19) and landing (20, within 0.05 u of the ground) | |

- **One at a time:** firing (0xC, 0xD, 0xE and the run's burst), it sets moby +0xBC on the
  others of its group (`0x34F978`), which then hold their fire until it is done
  (`0x34F9E0`). It also holds it behind another of its class (`0x3545A0`), though not
  behind a wall.

### Flying [code]

It is flying while its legs are in sequence 18 or 19 (`0x34F4F8`). With +0x3FC its set-up
puts them in 19 and its top in 2, takes gravity and the ground off its walker (+0xA8 |=
0x414) and makes it fire as it moves (+0x394). Its legs then stay in 19 and only its top
changes sequence; it turns as a whole, its top level and not aiming by itself. It differs
from the states above so:

- **State 10:** straight through the air, its distances in three dimensions, its top in 5.
  On goal 2 at +0x3BC, 0.00833 u/frame², turning at 0.00485 rad/frame² (1000°/s²) and
  at most 0.1454 rad/frame. It faces the point it is going to while that is over 5 u off,
  nearer than that the way to the next one, or past the last its prey; firing, its prey.
  After its burst its top goes to 2. It never swings, here or in 0xC.
- **0xB:** never 0xD. Its top to 8 over 20 frames, until that ends; then 0xC.
- **0xC and 0xE:** turned to its prey each frame. The five shots are its top's 9 alone.
- **0xF:** after the five, on goal 4 its top in 8 (over 3 frames), else 2 (over 20), until
  that ends; then 10, which at its place is 0xB at once.
- **2 look round:** its top's 3.
- **A hit:** its reaction moves it as any other's, so a big one drops it (20 u/s²) until its
  sequence 17 is over; its legs go back to 19 and it goes on from there, to state 10.
- With no goal left it holds where it is (goal 4).
- `0x354880`, `0x354BD0` and `0x354A68` draw its flames, sparks and glows at its top's
  points.

### The shot (class 0x1C33, spawned by `0x3AD6A8`, update 0x3AD5C0)

- From its top's point 0, 0.1 u on, straight at its target's place (a hero's feet), 0.1667
  u/frame (10 u/s) for 300 frames. One in four, when something stands between, goes 0.8–1.2
  u astray (`0x354628`).
- A line test each frame from where it was: the first thing it meets takes its damage, but
  its maker's class doesn't unless it is the target; then it is gone.

### Death

It explodes in pieces, its top with it, and is gone at once; no death sequence. It counts
toward the heavy's 40 kills on level 17 only when +0x47 is 0x87 or +0x60 is set.

### Where its points are [data, UYA NTSC, from the Crash Site's core]

At its classes' scales, ahead, right, up. Its legs' point 0: (0.31, 0.01, 1.08) in sequences
8 and 9 at frame 0, (−0.02, −0.06, 0.63) in 12 and 13, (0.12, 0, 1.71) in 19. Its top's point 0, the muzzle, from
there: (1.30, 0.26, 0.49) in all four. In sequence 15 at frame 18 its legs' point 0 is at
(0.38, 0.07, 1.14), and its top's points 0 and 1 at (1.84, 0.04, −0.99) and (0.86, 0.32,
−0.21) from it.

### In the kit

`rac_demo`'s `trooper.rs`, kind `Trooper`: goal 2 along its route, then goal 4 where that
ends, or where it starts without one; states 1, 2, 10 and 0xB to 0x10 with their numbers.
Its top is a second set of sequences and a turn (`TopMind`), its model on its legs' joint
(`EnemyModel::top`). Its shots are the kit's 0.2 u balls, aimed 0.5 u over its prey's feet
[stand-in]. Seen on Xvfb, the heavies' sight and its damage turned down for the run: one
ducks behind a low wall, stands, fires five and ducks again; the other runs its route firing
to its side.

Kind `TrooperFlying` is the same with a `Jet`: state 10 to 0xF as above, at 15 u/s along its
route (two of the 24 have that). Seen on Xvfb: hovering, then
flying off along its route with its legs trailing; its firing wasn't told apart from the
others' on a frame, so that is covered by tests alone.

### Not read yet

- Its hidden states (3 to 5, 7), growing in (8), and what its level areas are.
- Its walking on walls beyond the outline above.
- A trace.

## Marcadia's enemies [code, data, UYA NTSC, 2026-12-24]

- **The image:** `cache/ghidra/ee/uya-marcadia.ee.bin`, the EE memory of
  `uyantsc-marcadia-play.p2s` (level 4), in the Ghidra project `uya-marcadia`. Addresses are
  in `re/SCUS-97353/symbols-marcadia.toml`. `enemy_find_target` is at 0x463130. Of
  Veldin's 823 named functions 756 are in it once each, found by their first instructions
  with addresses masked out.
- **Its enemies**, the classes whose update reaches `enemy_find_target`:

  | Class | Count | Update | What it is |
  |---|---|---|---|
  | 5861 (0x16E5) | 39 | 0x35FD70 | a three-eyed biped with a gun, about 3 u tall: the bruiser, below |
  | 6802 (0x1A92) | 8 | 0x3CB450 | rangers firing over cover, the heroes' allies: the trench rangers, below |
  | 5821 (0x16BD), 6306 (0x18A2), 6317 (0x18AD), 6476 (0x194C), 7032 (0x1B78) | 116, 20, 10, 32, 12 | | Veldin's grunt, beamer, flyer, dropship's pilot and rangers' brains, above |

- **Class 7086 (0x1BAE)** is not one: it stands still, takes hits and breaks at no health
  (20), its update 0x3E4098. By where the 14 of them stand, about 19 u before the trench
  rangers, it looks like cover [inferred].

## Class 5861 (0x16E5), the bruiser [code, data, UYA NTSC, 2026-12-24; not traced]

The gunner's big kin (its group alert names it), and the most placed of the enemies: 301 on
levels 4, 9, 12, 13, 16, 18, 22, 26 and 29. It runs up, walks a burst of shots along the
ground at its prey, then fires four at it, and swipes at what comes close. The name is ours.
Its functions: `bruiser_update` (0x35FD70), `bruiser_init` (0x3601F8), `bruiser_pre_update`
(0x360DF0), `bruiser_post_update` (0x3616E8), `bruiser_fire` (0x360940), `bruiser_on_death`
(0x361560), `bruiser_alert_group` (0x3617C0). Its sub-modes and states are run from two
tables (0x1DD7E8, 0x2B32B0) by a shared function (0x4BD2B0).

### Numbers [data]

| Pvar | Value | What |
|---|---|---|
| +0x30 | 7 on Marcadia; 12, 22, 45 and 150 on others | health |
| +0x44 | 3 on Marcadia; 8, 9, 15, 35 and 75 on others | damage of an aimed shot; +0x45 the swipe's |
| +0x2E4, +0x2EC | 16 u, 32 u | sight calm, and otherwise, within 10 u of its height |
| +0x2E0, +0x2E8 | −1, or a level area | where it looks instead |
| +0x300 | −1, or a path | its patrol |
| +0x304 | −1, or a level point | its post, instead of where it stands |
| +0x308 | 0; 1 or −1 on 20 | it leans out of cover to that side, 2 whichever is nearer |
| +0x30C | −1, or a path | its way in |
| +0x318 | 1 on 155 | it stands (state 1) rather than wanders while calm |
| +0x38C | −1, or an area's points | places to fight from |
| +0x4E4 | 0; 1 on 14 | on a wall or ceiling |

Its model's scale is 1/3, half are mirrored. In its hand, on its point 0, is its gun, class
0x194E.

- **Its walker:** running 0.00444 u/frame² (16 u/s²), 0.1 u/frame (6 u/s), turning
  0.00698 rad/frame² and 0.209 rad/frame (720°/s); walking 0.00167 (6 u/s²) and 0.0333
  (2 u/s), its body turning 0.0291 rad/frame (100°/s) as it wanders.
- **Other models:** after the first game it wears class 0x1BA2's (health 45 and damage 35
  on levels 4, 9 and 16), on level 22 0x1F05's, and on 12, 13 and 16 0x1F04's.

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 1 calm | A target, once 0–40 frames are out: fighting (3), by its way in (state 9), to its post or a place to fight from (0xA), or straight at it (0xB). Alerted by its group: 2, for 480–600 frames |
| 2 alerted | A target: the same, at once |
| 3 fighting | Without a target: alerted for 580–600 frames, wandering (state 4), or walking back (7) if it was placed to stand |
| 4 | fights from the points of a second area while the hero is in it |
| 5 reacting | The reaction's flight; then back to its fight, or alerted. Dead at its end, or 120 frames in with no health |
| 6 guarding | calm, until a moby it names is dead or a group gone |
| 7, 8 | hidden for a dropship; jumping down (state 0x1B) |

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 2 patrol | walks its path, sequence 2 | at its end: 3 |
| 3 look | sequence 1, at 0.85–1.15 speed | at its end: 2 or 4 |
| 4 wander | walks to a point 2–6 u from its post, another within 0.75 u | after 300–530 frames: 3 |
| 7 | walks back to where it was placed | within 0.5 u: 8, standing |
| 9 way in | runs its path | at its end, or within 6 u of its target: 0xA or 0xB |
| 0xA to its post | runs there (in an area, to its point nearest the target that is over 2 u from itself) | within 0.5 u: 0xD, or 0x12 |
| 0xB **chase** | runs at its target | within 15 u and 10° of facing it: 0xD |
| 0xD **aim** | sequence 4, turning to its target | at its end: 0xE |
| 0xE **ready** | sequence 5, looped, turning to its target. At frames 3, 7, 11 and 15 a shot the way its gun points, dropped by 0.2, 0.15, 0.1 and 0.05 u a frame, so that they walk up along the ground; they do 1 | at frame 16: 0xF. While another of its group fires, and for its first 60 frames in a group, it holds its shots, and a target within 2.5 u gets the swipe (0x10) |
| 0xF **fire** | sequence 6: at frames 1, 5, 9 and 13 a shot (below) | at its end: 0x11, or, with places to fight from, one time in three the next (0xA) |
| 0x10 **swipe** | sequence 0x16: through frames 14 to 19 balls of 0.5 u on its gun's point 0 and its own hurt, push 1 | at its end: 0xD |
| 0x11 rest | sequence 0x13 at 0.9–1.5 speed | at frame 50: 0xD if its target is within 17 u, else 0xB (or its post) |
| 0x12 to 0x18 lean out | its back to cover with its target within 65° of behind it, it faces its post's way, steps 2 u aside (5 u/s, 200 u/s²; sequence 0xB or 7), fires six shots (frames 3, 7, … 23 of 0xD or 9) and steps back (8 u/s, 300 u/s²; 0xE or 0xA) | 0x12 again, or 0xD |
| 0x1B | jumps down: from 0xA, over an edge more than 2 u high, 6 u/s across and 1 up, sequence 0x10 | on landing: 0xA or calm |

- **One at a time:** starting its fire sets a flag (+0xBC) on every moby of its group
  (0x451EC8), and its end clears it; so does a hit on any of them.
- **A frame** is about 2.1 ticks: sequence 5's 28 frames last 60, 6's 36 80, 0x16's 32 68.

### The shot (class 0x198F)

`bruiser_shot_spawn` (0x3BE768; damage, shooter, velocity, from, flags) and
`bruiser_shot_update` (0x3BE3F8): from its gun's point 0 at 22 u/s (0x1DD724). The first of
the four goes at its target's place (pvar +0x220, a hero's middle), and each after a quarter
more toward the way its gun points; with its target over 60° off its facing, all go the
gun's way. With something between its gun and itself it doesn't fire. A shot stops at
whatever it meets but its shooter, in a small explosion, and after 240 frames.

### Hits and death

Its reaction block (pvar +0x160) has the grunt's numbers, with state 0x19 and sub-mode 5. Its
model carries its own launches:

| Sequence | Kind | Across, up | Rise, fall | Ease | Frames |
|---|---|---|---|---|---|
| 16 | 0 | 14.5, 6 | 42.5, 27 | 36 | 4–10 |
| 17 | 1 | 14.5, 16 | 65, 60 | 15 | 5–13 |
| 18 | 3 | 23, 17 | 47, 112 | 67 | 10–15 |

`bruiser_on_death` frees its gun and pays (`moby_killed`). A hit alerts its group
(`bruiser_alert_group`: its class +0x2F8, the grunts +0x2E8, class 0x1B39 +0x3E4).

### Not read

Its eight pieces of class 0x1BAF, its walking on walls (+0x4E4: 0x469998, 0x469700), the
steering round things (0x465410), state 0x1D, and the shot's trail.

## Class 6802 (0x1A92), the trench rangers [code, data, UYA NTSC, 2026-12-24; not traced]

Robot legs 1.6 u tall (22 joints, 19 sequences) with a top half of class 0x19C1, which plays
whatever sequence the legs play. Eight, all on Marcadia and all in group 13. They sign up as
targets on team 1, the heroes' side, like Veldin's rangers: they duck behind cover, stand up
to fire, and can come down on jets. The name is ours. `trench_ranger_update` is 0x3CB450.

- **They are scenery to a fight, as placed.** Two level areas decide whether they matter, and
  all eight have none (pvars +0x304, +0x308 at -1):
  - With no hero in the first, their bolts do no damage and go up to 0.5 u off on x and y, 1 u
    over their target's place. With one in it, 26 in 100 are aimed true and do pvar +0x44 (1).
  - With no hero in the second, their health (20) is filled up again every frame of a hit,
    just before it is checked.
- **Their prey:** within 32 u standing by (state 0), else 16 (pvars +0x2EC, +0x2E4). A placer's
  message can change the ranges and their home (0x3CDF30).
- **The placed ones are held back:** pvar +0x240 is 1, so the set-up hands each to class 0x19E1
  (one on most levels) and removes its top half. That class is not read.

### Sub-modes (+0x95)

| Sub-mode | What | Then |
|---|---|---|
| 0 ducked | state 3; with the hero within 16 u, state 9 first | with prey, after 0-45 frames: one time in five 2, else 1 |
| 1 up and firing | stands up (state 5), watches (4), and with prey for 60-120 frames raises its gun (6), turns (7) and fires (10), turning again before each of 3-5 shots | the shots done: stands by and begins again; no prey for 300-600 frames: 0 |
| 2 a gesture | turns to its prey (7), then state 8 | 1 |

### States (+0x20)

| State | Sequence | What |
|---|---|---|
| 3 | 0 | ducked |
| 4 | 12 | up, watching |
| 5 | 11, then 12 | standing up |
| 6 | 13 | raising its gun |
| 7 | 6 | turning until within 3° of its prey |
| 8 | 4 | a gesture; what it shows is not looked at |
| 9 | 5 | the hero close by |
| 10 | 2 | one bolt (`ranger_bolt_spawn`, red) as its top's sequence passes frame 0.5, from its top's point 0 |
| 12 | | hit; dead, it and its top break into pieces with an explosion |
| 13-19 | 7, 14-18 | coming down, below |

**Coming down** (state 13 set from outside, 0x3CDE10):

- It waits its time (13), then runs along its heading (+0x314) at 6 u/s (14).
- Past its edge and over 30 u up it leaps (15): 10 u/s along, 8 u/s up.
- It falls at 50 u/s², at most 11 u/s, steering for its own place on a ring round its home
  (radius +0x31C, angle +0x318) at up to 7 u/s across (16).
- Within 32 u of the ground, after 1-30 frames more, its jets light (17), and once they are
  lit it slows by 100 u/s² to 5 u/s (18).
- Within 0.5 u of the ground it lands (19) and ducks.

## Koros's enemies [code, data, UYA NTSC, 2026-12-28]

- **The image:** `cache/ghidra/ee/uya-koros.ee.bin`, the EE memory of
  `uyantsc-koros-play.p2s` (level 14), in the Ghidra project `uya-koros`. Addresses are in
  `re/SCUS-97353/symbols-koros.toml`. `enemy_find_target` is at 0x43E020.
- **Its enemies**, the classes whose update reaches `enemy_find_target`:

  | Class | Count | Update | What it is |
  |---|---|---|---|
  | 5834 (0x16CA) | 97 | 0x35D120 | a legless hovering robot with a gun: the drone, below |
  | 5785 (0x1699) | 5 | 0x353D78 | health 300, two legs under a turret: the strider, below |
  | 5669 (0x1625) | 49 | 0x34D4D8 | the Crash Site's trooper, above |
  | 6476 (0x194C) | 4 | 0x3ACA68 | the dropship's pilot, above |

- **Two more images** were made with it, for the classes still to read: the Command Center
  (level 22, `uya-command`: 0x16CA, 0x16E5, 0x1B39 with its update at 0x3CAC60, and two of
  0x1BA0) and Obani Gemini (level 11, `uya-gemini`: its enemies, below).

## Class 5834 (0x16CA), the drone [code, data, UYA NTSC, 2026-12-28; its paths, drift and fire traced]

97 on Koros and 22 at the Command Center. It floats out along a path, some firing sideways
as they go, then drifts round where it stopped, firing without a pause; more than half wait
hidden, and one appears as each of its group dies. The name is ours. Its functions:
`drone_update` (0x35D120), `drone_pre_update` (0x35E230), `drone_init` (0x35E470),
`drone_post_update` (0x35E6F0), `drone_line_clear` (0x35E860), `drone_wake_reserve`
(0x35D048), `drone_alert_group` (0x35E7A8).

### Numbers [data, all 119]

| Pvar | Value | What |
|---|---|---|
| +0x30 | 10 | health |
| +0x44 | 40 | its shot's damage |
| +0x2C0, +0x2C8 | −1, or a level area | where it looks, calm and otherwise |
| +0x2C4, +0x2CC | 32 u (one 48 u) | sight calm, and otherwise |
| +0x2DC | 0 for 95; up to 512 | frames from seeing its prey to noticing it |
| +0x2E0 | | set by its group's alert |
| +0x2E4 | 0–12 u | how far short of its path's end it stops |
| +0x2E8 | −1, or a path | its way in |
| +0x2EC | −1; a path for 2 | goes back and forth on it (states 7 and 8) |
| +0x2F0 | 1 for 38 | fires on its way |
| +0x2FC | | frames of clear line to its next shot |
| +0x300, +0x310 | | the point it drifts to, and the middle it drifts round |
| +0x320 | none | waits on another's death (state 10) |
| +0x328 | 1 for 55 | starts as a hidden reserve |
| +0x32C | | the dead one that called it |

Its model: 37 joints, 12 sequences, scale 0.1046, 0.26 to 1.94 u over its origin, a gun
for one arm and a hand on the other.

- **Its walker:** on its path 0.005 u/frame² (18 u/s²), 0.1 u/frame (6 u/s), turning
  0.00698 rad/frame² and 0.209 rad/frame (720°/s); drifting 0.00139 (5 u/s²) and 0.025
  (1.5 u/s), the same turning.

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 calm | state 1. A target, once +0x2DC is out: fighting |
| 1 alert | state 2. A target: fighting, at once |
| 2 fighting | without a target: 1 |
| 3 reacting | the reaction's flight, then back to its fight, or 1 |
| 4, 5 | waits for a trigger (none placed so) |
| 7 reserve | state 12, hidden. One of its group dying wakes the first of them, which teleports in where it was placed, fighting |

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 1, 2 stand | sequence 0; in 2, one chance in 100 a frame of sequence 1, looking round | |
| 6 **path** | follows its path. Firing on its way, it slides, facing its prey: sequence 5, and with a clear line 6 (blend 2), a shot on its first frame, then 5 again (blend 2); else it goes the way it faces | +0x2E4 short of the end: 4 |
| 7, 8 | back and forth on its second path | |
| 4 **drift** | slides, facing its prey, to a point 2–2.5 u from where it stopped, another within 0.5 u or once blocked for 20 frames. After 60 frames of clear line (counted only while it is clear) sequence 6, blend 3: a shot as it begins | on its shot: 0xB |
| 0xB | waits for frame 25 of sequence 6, then 4 with 120 frames to wait | never: see below |
| 12 | hidden | |

- **A clear line** (`drone_line_clear`) is one from its gun to its prey that meets neither
  the level nor another moby.
- **Firing without a pause** [verified by trace]: sequence 6 loops every 48 ticks
  without reaching 0xB's frame 25, so it fires at each loop, whatever stands in the way.

### The shot (class 0xF7A, spawned by 0x348BC8, update 0x348978)

From its gun's point 0, 0.25 u/frame (15 u/s) straight at its prey's place (+0x220), for 240
frames. It passes its shooter and hurts whatever else it meets, its own kind too, in a small
explosion.

### Hits and death

- Its model carries one launch, on sequence 8 (kind 0): 7 u/s across, 3 up, rising at 33 and
  falling at 53 u/s², easing at 6, frames 6–12.
- With no health it breaks into pieces in an explosion on the same frame, without a flight,
  and wakes a reserve. At the Command Center, the fifteenth infected one opens something
  [not read].

### Traced [verified on UYA NTSC, 2026-12-28, uyantsc-koros-drones-1 and -2]

Four drones attacking the hero at (283, 341, 197):
- On its path: a shot every 50 frames, sequence 6 for 48 and 5 for 2, at up to 6 u/s.
- Drifting: a shot every 48 frames from its first, at 1.50 u/s, to points 2.0–2.5 u out. It
  never leaves sequence 6 or reaches state 0xB.
- Its prey's place (+0x220) is 0.5 u over the hero's (0x1A4C60) in 1,157 of the 1,190 frames
  with a target.
- Three went from 10 to −30 health in one frame, from each other's shots, and were gone on
  that frame.

### Where its points are [data, UYA NTSC, from Koros's core]

As sequence 6 begins, its gun's muzzle (point 0, joint 36) is 1.10 u ahead of its origin, 0.58
to its right and 1.12 up. Point 1 is on joint 13 [not read].

### In the kit

`rac_demo/src/enemy/drone.rs`, on the grunt's hits and walker. Three drift at the south end
of the demo's level, with two in reserve. Stand-ins:
- It sees prey within its sight, not its level areas.
- It leaves a drift point it hasn't reached in 240 ticks, for the game's 20 frames blocked.
- Its death is one burst without pieces, and a reserve comes in without the teleport's look.

At the kit hero's 10 health, one of its shots (40) kills him, as it does on a new game's save
warped there.

### Not read, or not traced

Its second path (states 7 and 8), its group's alert, its pieces, and the shot's look. A
reserve coming in, a hit's flight and losing its prey are read but not traced.

## Class 5785 (0x1699), the strider [code, data, UYA NTSC, 2026-12-29; not traced]

A war machine on two legs, 6.1 u tall, five on Koros and one on level 6, with 300 health. It
keeps to a path, walks to a spot near it, and there fires its two guns in bursts or sends up
missiles that come down round its prey. The name is ours. It is two mobys: its legs (0x1699)
and its turret (0x169B), which its legs' update places on their point 0 each frame
(`strider_place_turret`) and which plays the same sequences. Addresses are in
`re/SCUS-97353/symbols-koros.toml`.

### Numbers [data, all 6]

| Pvar | Value | What |
|---|---|---|
| +0x30 | 300 | health |
| +0x44, +0x45 | 50, 75 | damage of its guns' shots and of its missiles (2 and 5 where 0) |
| +0x264 | −1, or a level area's cuboid | where it notices prey, calm |
| +0x268 | 20 (three), 10, 5, 0 | or this near across the ground; at least (+0x314 + +0x31C) ÷ 2 (40 u) once it has lost its prey |
| +0x26C | 1 for one | hidden until its group's alert calls it (0x35BC18) |
| +0x270 | 1 for one | it has no path and never leaves its place |
| +0x27C | 1 for two | calm, it patrols its path |
| +0x300 | a path; −1 for the one without | its path |
| +0x304 | 7 (three), 9, 5, 3 | how far off its path its spots may be |
| +0x308 | 0 (four), 0.4 (two) | it won't cross its path's gaps with more than this share of its health; 1 once the hero is in cuboid +0x30C |
| +0x310, +0x314 | 8, 16 or 0; 30, 32, 35 or 50 | near and far of its guns' spots from its prey |
| +0x318, +0x31C | 20 or 24; 50 | near and far of its missiles' spots; it looks for prey within twice +0x31C, within 15 u of its height |
| +0x328 | 0.2 (three), 0.4, 0 (two) | the chance of missiles when both would do; where 0, middling hits don't make it flinch, and no flinch ends in missiles |

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 calm | sequence 0. Prey in +0x264 or within +0x268, or a hit: 1, sequence 1 |
| 1 noticing | at the sequence's end: fighting, sequence 2 |
| 2 calming | sequence 4; at its end calm |
| 3 | walking in to a set place along its path (+0x338), then fighting [not placed on any] |
| 4 patrol | to its path's end at 5 u/s, sequence 3 there (328 ticks), and back; prey as in 0 |
| 5 **fighting** | with nothing under way (states 1, 0x16, 0x1D) it decides, every 30 frames (below). Without prey, or with its prey farther than +0x31C + +0x304 from its path, for 15 of those: 2 |
| 6, 7 | hidden, and coming out |

**Deciding** (`strider_decide`, 0x359020). Missiles need 300 frames since the last, a target
20–50 u off (+0x318, +0x31C), open sky for 64 u over it, and, nearer than 40 u, the chance
+0x328. Then:
- **farther than +0x31C:** missiles, if its path comes no nearer than +0x314 + +0x304 to its
  prey or they are allowed (at any distance); else its guns.
- **otherwise:** missiles if allowed, else its guns.

**Its spot** (`strider_pick_spot`, 0x3579C0, from 0x358A48 for its guns and 0x358D60 for its
missiles): a random point of the part of its path within near and far of its prey, up to
+0x304 to the side. Five are tried and the best taken, or the first over 750:

| For | Points |
|---|---|
| nothing between 5 u over the spot's ground and its prey (guns only) | 300 |
| in the camera's view: the cosine *c* off its middle, × 1.5 past 0.5, else squared | 250 × that |
| its own distance from its prey, from near to far (+0x310, +0x314) | 0 to 100 |
| more than 5 u (guns) or 16 u (missiles) from where it is | 150 |

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 3 | decides its next step along its path: a gap ahead, 5; for its guns, 0xB if they are down; for its missiles, 0xC if they are up; else 4 | |
| 4 **walk** | toward the point 5 u on along its path, from 20 u to 10 u of path short of its spot easing over to the spot itself. Guns down: sequence 5, 10 u/s, 15 u/s². Guns up: 5 u/s, 14 u/s², sequence 0x14, or backward in 0x15 when its way is more than 102° off its prey's (0x14 again within 84°). It turns at 1,440°/s² up to 720°/s | within 0.5 u: 3, then 0xF. Stuck for 45 frames: over the obstacle on its jets, 8 |
| 5, 6, 7 | off the ground on its jets (sequence 6), over the gap at its height along its path (sequence 7, 10 u/s, 10 u/s²), and down (sequence 8) | 3 |
| 8, 9, 0xA | the same over what it is stuck on, 2 u up | 3 |
| 0xB, 0x11 | guns up: sequence 9, turning its turret to its prey | 3, or 0x12 |
| 0xC | guns down: sequence 0xC | 3 |
| 0xF | at its spot | for its guns 0x12; for its missiles 0x17, or 0x12 with its prey within 15 u (¾ of +0x318) |
| 0x12 **aim** | sequence 0xA, its turret turning to its prey at 1,440°/s² up to 360°/s | within 5°, 30 frames on, and 90 to 120 since its last burst: 0x13 |
| 0x13 **burst** | below | after its shots: 0x14 |
| 0x14, 0x16 | 20 frames, then until it next decides | |
| 0x17 | sequence 0xD (58 ticks). With its prey within 15 u at first: 0x12 | 0x19 |
| 0x18 | the same at 1.5 times the speed, after a flinch | 0x1A |
| 0x19 | 30 frames | 0x1A |
| 0x1A **missiles** | sequence 0xF: 8, one every 20 frames; after 0x18 16 to 20, one every 12 | 0x1B |
| 0x1B, 0x1C | 30 frames, then sequence 0x10 (58 ticks) | 0x1D, and no more missiles for 300 frames |
| 0xD, 0x1E **flinch** | sequence 0x12 (78 ticks), standing | with +0x328 over 0: 0x18; else 1 |
| 0xE | a flinch on its jets: sequence 7 again | 3 |
| 0x1F **death** | sequence 0x13 (158 ticks), the screen shaking at frames 21 and 53; on its jets, at once | an explosion of 2.5 u and pieces of both parts |

- **On the move** to its guns' spot it fires bursts too, its turret alone playing sequence
  0xB, 90 to 120 frames after the last.
- **Prey staying near** (within +0x310 ÷ 2, or 7 u where that is less, or +0x310 itself
  where that is under 7, so never where it is 0) for 150 frames while it aims or fires: it
  finds another spot, half the time for its missiles if they are allowed.

### Its guns (class 0x1738, spawn 0x35EC80, update 0x35E978)

- **A burst** is 4 to 6 pairs: in sequence 0xB, entered at its seventh keyframe over 10
  frames, its right gun fires at frame 9 and its left at frame 1, two ticks after, and the
  sequence comes round every 18 ticks.
- **Walked over its prey:** it aims at a point on the line from it through its prey, from 5 u
  short of it at the burst's start to 5 u beyond at its end. Within 5.5 u it starts nearer,
  0.5 u beyond its own place.
- Each arm turns on its own (`strider_aim_arm`) to 0.75 u to its own side of that point, up
  to 60° up and down, 45° outward and 28° inward. Its shot goes along its barrel.
- **Its shot:** 35 u/s, 240 frames, a 0.05 u ball; it bursts for 0.5 u on whatever it meets,
  hurting for +0x44 and pushing away from the strider.

### Its missiles (class 0x1747, spawn 0x35F980, update 0x35F320)

1. Up from its tubes in turn, 11° forward of straight up, at 30 u/s for 100 frames, shrinking
   to nothing.
2. 10 frames out of sight. Then it picks where to land (`strider_missile_mark`): every fourth
   on its prey's own place, the others 1.75 u from it any way, 0.8 u short of a wall, eight
   tries, and never within 2 u of the strider or under a roof. With nowhere, it is gone.
3. A mark on the ground there, closing in for 60 frames, then 5 more.
4. Down from 24 u over the mark at 30 u/s, bursting for 1.5 u on what it meets, for +0x45.

So its prey has 113 frames to leave a place it was marked at.

### Its body hurts

- **Walking** (sequences 5, 0x14 and 0x15), a 0.8 u ball 0.4 u ahead of each foot (points 1
  and 2): 5, pushing along its way.
- **On its jets:** 2 u of ground under it, when that is within 5 u: 5, pushing outward; and
  within 3 u as it leaves the ground and lands: 1. Either breaks crates.

### Hits

Its set-up sets the reaction's thresholds to 0.1 and 0.2 of its most health (pvars +0x1B8,
+0x1BC). A hit of 0.2 (60) or more makes it flinch; one of 0.1 (30) does only where +0x328 is
over 0. It isn't thrown or turned by either, and nothing makes it flinch during a flinch or
the missiles after it.

### Where its points are [data, UYA NTSC, from Koros's image]

Its set-up doubles both parts' class scales (0.2963 and 0.1980). At that size, from its feet
(ahead, to its right, up):

| Point | Where |
|---|---|
| its turret (legs' point 0) | standing 1.86 up, fighting 2.85, guns up 3.14 |
| its right gun's muzzle, sequence 0xB frame 9 | 1.17, 2.09, 4.19 |
| its left gun's, frame 1 | 1.24, −2.17, 4.13 |
| where its missiles leave (turret's points 0 and 1, 0.35 u outward and 0.3 up), sequence 0xF | −2.2, 1.23, 5.41 and −2.2, −1.63, 5.3 |
| its feet walking (legs' points 1 and 2), the middle of their round in sequence 5 | −0.43, 0.67 and −0.42, −0.59, from 0.14 to 2.5 up |

A gun's muzzle is 0.5 u along its barrel, 0.775 u above and 0.3 u ahead of its point (7 right, 8
left) in that joint's axes, which its arms' aim turns: at rest the barrels point outward. The
turret's point 4 is where it looks from.

### In the kit

`rac_demo/src/enemy/strider.rs`, on the grunt's hits and walkers, its turret a top half
(`TopMind`) and its missiles a shot of their own kind (`Lob`). One stands in the demo's
south-east corner, its patrol's points its path, with the numbers most of Koros's five share.
Stand-ins:
- It notices prey within its distance, not in its level area, and looks for it within 100 u of
  its home, not of itself.
- Its spots are picked whatever the camera sees, and one too near its prey or too far, once
  moved to the side, is put back on its path.
- Stuck for 45 ticks, it takes where it is for its spot, where the game's goes over on its
  jets.
- Its guns' muzzles stay where its firing sequence has them, its arms' turn left out, and it
  aims 0.5 u over its prey's feet.
- Its shots are 0.5 u balls, their burst's size, and hurt only whoever they meet.
- On the move it starts a burst only with its turret on its prey [the game's own check isn't
  read].
- Its feet hurt where they are halfway through a stride.
- A missile is a plain capsule, and its mark a ring closing over half a second. The game's mark
  is a quad 0.8 u either way: blue, two of them closing from 1.2 and 0.4 u in the first 30
  frames, then orange.

Left out: its path's gaps, its jets and what they hurt, the one hidden until its group's
alert, walking in to a set place, its lights and smoke, the screen's shake as it falls, and
its sounds. At the kit hero's 10 health, one shot (50) or missile (75) kills him.

### Not read, or not traced

The jets' look, its lights and smoke, its group's alert's own trigger, and whether its shots
hurt other enemies (`coll_line`'s flags let them meet mobys [inferred]). Nothing here is
traced.

## Obani Gemini's enemies [code, data, UYA NTSC, 2026-12-28]

- **The image:** `cache/ghidra/ee/uya-gemini.ee.bin`, the EE memory of
  `uyantsc-gemini-play.p2s` (level 11), in the Ghidra project `uya-gemini`. Addresses are in
  `re/SCUS-97353/symbols-gemini.toml`. `enemy_find_target` is at 0x42B880.
- **Its ground is round:** a height is the distance from an asteroid's middle (0x426048),
  and up is away from it (0x425C88). On a flat level the same code works in z.
- **Its enemies:** 64 of class 0x1B6C and 18 of 0x1BF6 (below), and 3 of the Crash Site's
  heavy (0x1C08).
- **Class 7149 (0x1BED, update 0x3A75F8) isn't one**, though it looks for prey (2027-01-02):
  4 three-legged satellites of 100 health round the asteroid. Each has a path of eight points
  round it, and its code works out a step along the path but never takes it, so it hangs
  where it is placed, its feet to the asteroid's middle. It turns 2° a frame until it is hit,
  then opens, and from then on waits 4 s and turns for 1 s by turns. It has no attack. At no
  health it bursts into its pieces with an explosion for show. Not in the kit.

## Class 7020 (0x1B6C), the flying sparker [code, data, UYA NTSC, 2026-12-28; not traced]

The Crash Site's sparker (class 7132) in the air: the same skeleton, sequences and number of
triangles, and the same zaps (class 0x1B6F). 64 on Obani Gemini, in groups of up to 8. Its
functions: update 0x3A1278, pre-update 0x3A2678, set-up 0x3A28A8, post-update 0x3A2B60, death
0x3A2A68, group alert 0x3A2C28, zap spawn 0x3A3098 and update 0x3A3218.

### Numbers [data, all 64]

Health 1 (pvar +0x30), its zaps' damage 8 (+0x44). Sight 16 u calm (+0x2C4) and 32 u
otherwise (+0x2CC; 16 for 10 of them), 10 u above or below; no level areas (+0x2C0, +0x2C8)
and no paths (+0x2F0).

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 calm | stays where it was placed (state 1, sequence 0). A target, once 0–30 frames (+0x2D6) are out: state 6, sequence 3. One of its group hit (+0x2D8): alert, for 480–600 frames |
| 1 alert | a target: state 6. Its time (+0x2D0) out: calm |
| 2 fighting | without a target: calm, at once |
| 3 reacting | no health: dead. Else state 6, or alert for 580–600 frames |

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 4 | along its path (none has one) | 6 |
| 5 | wanders 4–8 u, then 2–6 u, from home while +0xBC is set, slowly | never entered in its update |
| 6 **approach** | sets +0xBC on its group; goes at its target at 16 u/s² and 3 u/s, easing its height to its target's | within 3 u, facing it within 15° and less than 2 u above or below: 7, sequence 0 |
| 7 charge | turns to its target, easing its height, sparks growing at its points 3 and 4 | 81 frames in: 8, sequence 4 |
| 8 strike | sinks to its target's height at 3 u/s, no nearer than 0.2 u to the ground; marks its target's place at frame 4, and at frame 8 zaps from both points as the sparker does | at the sequence's end, clears +0xBC on its group: 9, sequence 3 |
| 9 back off | toward a point within 0.5 u of home | within 3 u of it, or after 90–130 frames: 6 |

- **Easing its height:** at its speed up and down (+0x2DC), from 0: with its target 1 u or
  more above or below, 3 u/s² up to 4 u/s; within 1 u, 4 u/s² down to 0.5 u/s. It doesn't
  sink within 0.1 u of +0x100, its ground's height [inferred].
- **Death:** an explosion and debris on the same frame.
- Its points at frame 8 of sequence 4 are where the sparker's are [verified on the disc].

### In the kit

`sparker.rs`'s `Hover`, kind `SparkerFlying`. Three hang at the demo's south end. Its zap has
the sparker's stand-ins; its death is one burst.

### Not read, or left out

Its group's alert and +0xBC in the kit, its lights (0x3A2550), its sounds, and a trace.

## Class 7158 (0x1BF6), the arcer [code, data, UYA NTSC, 2026-12-29; not traced]

A lean biped in a spiked helmet, 2.27 u tall, only on Obani Gemini (18). It walks up, or goes
from one to another of a few places, charges for a second and sends an electric arc along the
ground, a bar across its way that widens as it goes. The name is ours. Its functions: update
0x3A81C8, pre-update 0x3A93A8, set-up 0x3A9580, post-update 0x3A98B8, death 0x3A9898, group
alert 0x3A9970; its arc's spawn 0x3ACE38 and update 0x3AD020.

### Numbers [data, all 18]

| Pvar | Value | What |
|---|---|---|
| +0x30 | 15 | health |
| +0x44 | 12 | its arc's damage |
| +0x2C0, +0x2C8 | −1 for 3 and 8, or a level area | where it looks, calm and otherwise |
| +0x2C4, +0x2CC | 16 u, 32 u | sight calm, and otherwise, within 10 u of its height |
| +0x2DC | −1 for 4, or a level area | its places: the area's 1 to 3 cuboids, 0.5 to 12 u from where it starts |
| +0x2E0 | −1 | a path to come in by (none has one) |
| +0x2E4 | −1; 11 and 16 for one each | a group: once all of it is gone, it comes out without seeing anyone |
| +0x2E8 | −1; 4 have one | its patrol, a path |
| +0x2EC | 1 for 11 | without a patrol it stands; 0, it wanders |
| +0x320 | −1 | an area to wander within |

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 calm | a target, or its group +0x2E4 gone, once 0–30 frames (+0x2D6, drawn once) are out: fighting, sequence 3, its path (8), else its places (7), else 4. One of its group hit (+0x2D8): alert, for 480–600 frames |
| 1 alert | state 3. A target: fighting. Its time (+0x2D0) out: calm, state 2 |
| 2 fighting | without a target, after the first frame: alert for 580–600 frames |
| 3 reacting | no health: dead. Else fighting, or alert for 580–600 frames |

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 2, 3 | no rules: it stands, in the sequence it was in (0 as placed) | |
| 9 patrol | sequence 2 along its path, 2 u/s, 8 u/s², turning as in 4, on to the next point within 0.5 u of each | at the end: 1 |
| 10 wander | sequence 2, the same speeds, turning at 1,440°/s² up to 480°/s, toward a point 5–8 u from home, then others 6–9 u from it, a new one within 2 u | after 400–530 frames: 1 |
| 1 look round | sequence 1, still | at its end: 9, back the way it came, or 10 |
| 4 **approach** | sequence 3 toward its target, 6 u/s, 16 u/s², turning at 1,600°/s² up to 900°/s | within 8 u across, facing it within 25°: 5, sequence 0x17 over 10 frames |
| 7 **to a place** | the same toward one of its places: over the list, one farther from its target than the last picked (or any, while that one is within 2 u of itself), and more than 2 u from itself | within 1 u: turns to its target; within 10°: 5, over 10–15 frames |
| 8 | the same along its path +0x2E0 | at its end: 4, or 7 with places |
| 5 **charge** | stands turning to its target, sparks growing at point 0 | from 60 frames, with nothing between its gun (0.5 u back from point 0's joint) and its target: 6, sequence 0x18 over 10 frames |
| 6 **fire** | at frame 3 its arc leaves its point 0 | at its end: 4, or 7 with places |

- **Without places it doesn't back off:** it charges again as soon as it is within 8 u.
- **In the savestate** the ones with a path are in state 9, those with +0x2EC in 2 and the
  others in 10, up to 3 u from where they were placed [checked in memory].

### The arc (class 0x1C55)

- **Its way** is from the muzzle to its target's place (+0x220), flattened to the ground, at
  17 u/s. It starts 0.75 u over the ground under the muzzle (sought 3 u up and down) and goes
  straight on for 200 frames, 57 u, through whatever is in its way.
- **Its bar** lies flat across its way. Each end is 0 from its middle at first and 1/30 u
  farther each frame, up to 1.5 u: 3 u wide after 45 frames.
- **It hurts** what the line from end to end meets, every frame, for its owner's +0x44 (1
  once its owner is gone), with a push straight up only (`damage_info_fill`'s, scaled by 0
  across). The hero's own time between hits keeps it to one.
- **Its look:** a jagged line of 32 points redrawn every 3–5 frames, with four short
  branches, and sparks at both ends. Twelve can be drawn at once.

### Hits and death

Thrown at 0.2 of its most health and more, by its model's launches. It dies at its flight's
end (`moby_killed`).

| Sequence | Kind | Across, up | Rise, fall | Ease | Frames |
|---|---|---|---|---|---|
| 14 | 0 | 10, 1 | 20, 30 | 3 | 6–13 |
| 18 | 3 | 10, 8 | 40, 40 | 9 | 7–13 |
| 20 | 3 | 10, 8 | 40, 40 | 9 | 7–13 |

### Where its points are [data, UYA NTSC, from Obani Gemini's core]

At frame 3 of sequence 0x18 (tick 6) its muzzle, point 0, is 0.69 u ahead of its origin, 0.03
to its right and 1.29 up. Point 1 is on joint 12 [not read].

### In the kit

`rac_demo/src/enemy/arcer.rs`, on the grunt's hits and walkers; its arc is a shot with a
`Bar`. Two stand east of the drones at the demo's south end, one of them patrolling, each
with two places. Stand-ins:
- It sees prey within its sight, not its level areas.
- Its places are its patrol's last points, and it gives up on one after 240 ticks.
- Its line of fire is taken from where its arc leaves, not from its gun as it charges.
- Alert, it stands in sequence 0, where the game's goes on in the one it was in.
- It wanders 6–9 u from the first, and turns on its patrol as it does wandering.
- Its arc passes a holo shield, and is drawn as a straight blue beam.

Left out: coming out once a group is gone, its group's alert, its sparks and its sounds. At
the kit hero's 10 health, its arc (12) kills him.

### Not read, or not traced

What its reaction block's +0x30 and +0x34 do (0.5 and 0.1, both 1.25 once dead), and whether
its arc hurts other enemies. Nothing here is traced.

## The Command Center's enemies [code, data, UYA NTSC, 2026-12-28]

- **The image:** `cache/ghidra/ee/uya-command.ee.bin`, the EE memory of
  `uyantsc-command-play.p2s` (level 22), in the Ghidra project `uya-command`. Addresses are in
  `re/SCUS-97353/symbols-command.toml`. `enemy_find_target` is at 0x459288.
- **Its enemies:** Koros's drone (0x16CA), the bruiser (0x16E5), 12 of class 0x1B39 (below),
  2 of 0x1BA0, which is the grunt (its update, 0x3CFF20, is `grunt_update`) in another model,
  and 2 of 0x1A4E [not read].

## Class 6969 (0x1B39), the marauder [code, data, UYA NTSC, 2026-12-28; not traced]

The bruiser's big four-eyed kin with a gun for its right arm: 66 on levels 13, 16, 18, 22 and
26. It goes from one to another of a few places near it, firing long bolts from each. A third
of them fly on a jetpack until a hit knocks it off, and fight on on foot. The name is ours.

### Numbers [data, all 66]

| Pvar | Value | What |
|---|---|---|
| +0x30 | 38 on level 13, 36 on 16, 70 on 18 and 26, 250 on 22 | health |
| +0x44, +0x45 | 22, 22, 45, 110 | its bolt's damage, and its swipe's |
| +0x370, +0x378 | −1, or a level area | where it looks, calm and otherwise |
| +0x374, +0x37C | 16 u, 32 u | sight calm, and otherwise, within 10 u of its height |
| +0x380 | −1, or a path (19 have one) | its way in |
| +0x384 | −1, or a path (10) | its patrol |
| +0x388 | −1 | a path for sub-mode 2 (none is placed so) |
| +0x38C | −1; 1 has some | cover to duck behind (states 0x17 to 0x1B) |
| +0x390, +0x394 | −1, or a level area | its places in the air, and on foot: the area's cuboids, 1 to 4 of them 3 to 8 u apart, mostly the same for both |
| +0x398, +0x39C | −1, or a group or moby | it waits for these to be gone |
| +0x3A0 | 10 to 60 (55 for 2, 50 for 2, 10 for 52) | its speed along its way in, u/s |
| +0x3A4 | 10 for 57, 15 for 7, 20 for 2 | its speed from place to place in the air, u/s |
| +0x3A8 | 0 for most; 25, 30, 110, 200 | frames from seeing its prey to noticing it |
| +0x3AB | 1 for 23 | it flies on its jetpack |
| +0x3AC | 1 for 8 | mirrored |
| +0x3AE | 1 for 3 | noticing its prey it drops from where it is (state 0x10), a ball of 1.5 u doing 1 under it, and lands (0x11, sequence 25) |
| +0x3C4 | 0.75 on level 16, 0.9 on others, 0.8 for 2 | its jetpack comes off with its health at this share of its most |

- **Other models:** on level 22 it wears class 0x1F07's; after the first game 0x1BA3's.
- **Its jetpack**, class 0x1C8E at 1.25 times its size, is held on its point 4.

### Sub-modes (+0x95)

| Sub-mode | Rules |
|---|---|
| 0 **on its jetpack** | states 1 to 0xF. No hit moves it (its thresholds are twice its health), until its health is down to +0x3C4 of its most: the jetpack flies off (class 0x1EA5) and it is thrown straight back (a grade 3 hit, state 0x10), and is on foot from then on |
| 1 **on foot** | states 4 to 6 and 0x13 to 0x22. A hit throws it at 0.2 of its most health, and alerts its group |
| 2 | along the path +0x388, once hurt |

### States on its jetpack

| State | Does | Ends |
|---|---|---|
| 1 hover | sequence 24, bobbing 0.3 u, a sine at 180°/s | a target, once +0x3A8 is out: 8, or without a way in, its next place |
| 2, 3 | along its patrol, and back along its way in, at 10 u/s | as 1 |
| 8 **way in** | along its path at +0x3A0, gathering that speed in a second, facing its target | at its end: its next place. No target: 9 |
| 10 **to its next place** | the same at +0x3A4 | within 0.5 u: 0xD, sequence 26 over 12 frames. No target: 9 |
| 0xD **fire** | still, turning to its target: a bolt at frame 57 of each round of sequence 26 (frames 45 to 73, 60 ticks) | after four rounds: 0xF, sequence 24 over 16 frames |
| 0xF | hovers through sequence 24 | at its end: its next place, or 9 |
| 9 lost it | hovers for 300 to 374 frames | a target: as 1. Else calm |
| 0xB, 0xC, 0xE | charging, as on foot | never entered |

- **Its walker** turns at 90°/s² up to 360°/s, and slides whichever way it faces.
- **Without places** it fires from where it is, again and again.

### States on foot

| State | Does | Ends |
|---|---|---|
| 4 stand | sequence 0; every 1,200 to 1,499 frames sequence 1, looking round | a target, once +0x3A8 is out: 0x13, or without a way in, its next place |
| 5, 6 | walks its patrol, or back along its way in: sequence 2, 3.5 u/s, 28 u/s² | the same |
| 0x13 way in | runs its path: sequence 3, 9 u/s, 18 u/s² | at its end: its next place |
| 0x15 **to its next place** | the same | there: its attack, if it faces its target within 25°, else 0x16. No target: 0x14 |
| 0x16 **turn** | turns where it is (360°/s, 720°/s²), sequence 2 | within 12.5°: its attack |
| 0x1C raise | sequence 9 from its fourth key, over 16 frames | at its end: 0x1D |
| 0x1D charge | sequence 10 for 35 to 42 frames | 0x1E |
| 0x1E **fire** | sequence 11 from its last key: a bolt at the end of each round, three of them, the first at once | at the end of the fourth: 0x1F |
| 0x1F lower | sequence 12 | at frame 33: its next place, or 0x14 |
| 0x21 **swipe** | sequence 13, in place of its gun, with its target within 3.5 u: through frames 17 to 24, balls of 1.3 u at its gun and its hand (point 3), push 1 | at its end: its next place, or 0x14 |
| 0x14 lost it | looks round (sequence 1), then stands 100 to 124 frames, and again | after 300 to 374 frames: 4 |
| 0x17 to 0x1B | runs to cover, ducks (sequences 6, 7, 8) for 60 to 74 frames, comes up and attacks | |
| 0x22 hit | its flight; dead at its end with no health | its next place |

- **Its next place** (`marauder_pick_place`): of its places but the last, the one with the
  most d² to its target less half its d² to itself: far from its prey, near itself.
- **From the waist:** through 0x1C to 0x1F it stands still and its body turns to its target,
  up to 60° to its gun's side and 5° to the other, by a spring (0.03 and 0.3 a frame).

### The bolt (class 0x1BF4)

From its gun's point 2 toward its target's place (+0x130), but no more than 30° off the way
the gun points, across or up and down. It is a line, not a ball: its head goes 0.75 u a frame
(45 u/s) and its tail stays at the gun for 10 frames, then follows as fast. It hurts what the
line meets, and its head stops at the level; its tail then comes up to 2.5 u from it, and it
lies there until its 80 frames are out, still hurting, thinning over the last 16. On level 16
it doesn't fire with the level between its gun and 1 u behind that.

### Hits and death

Its model carries its own launches. Without one for grade 3, losing its jetpack plays 15.

| Sequence | Kind | Across, up | Rise, fall | Ease | Frames |
|---|---|---|---|---|---|
| 15 | 0 | 11, 10 | 61, 70 | 0 | 6–10 |
| 17 | 3 | 28, 8 | 20, 40 | 49 | 9–18 |

Dead, it is gone at its flight's end. At the Command Center the fifteenth infected one opens
something, as the drone's [not read].

### Where its points are [data, UYA NTSC, from Metropolis's core]

Ahead of its origin, to its right and up, in units:

| When | Point 2, its gun's muzzle | The gun points | Point 3, its hand |
|---|---|---|---|
| sequence 26, frame 57 (tick 24): firing in the air | 2.89, 0.39, 2.36 | ahead, 14° down | 0.59, 0.58, 2.14 |
| sequence 11, tick 59: firing on foot | 4.07, 0.39, 2.53 | 2° to its left, 12° down | 1.77, 0.42, 2.16 |
| sequence 13, frame 17.5: its swipe begins | −1.70, −1.94, 4.15 | behind it, 26° up | −1.89, −0.25, 2.65 |
| frame 20 | −0.76, 4.37, 3.08 | to its right | 0.14, 2.48, 1.83 |
| frame 21 | 4.25, 0.34, 0.37 | 32° to its right, 31° down | 1.88, −0.38, 1.01 |
| frame 23.5: its last ball | 2.63, −3.62, 0.93 | 44° to its left, 25° down | 1.23, −1.57, 1.17 |

- Its swipe comes round from behind over its right side in three ticks (frames 19 to 20.5)
  and on past its front to its left. The ball at its gun is 0.75 u back along the gun from
  the muzzle.
- Sequence 9's fourth key is 22 ticks in, 10 before its end, and sequence 11's last 58, two
  before its end.
- Point 0 is its waist, point 4 where its jetpack is held.

### In the kit

`rac_demo/src/enemy/marauder.rs`, on the grunt's hits and walker, with Metropolis's numbers.
One hovers at the south edge of the demo's level, with one point to come in by and three
places. Stand-ins:
- It sees prey within its sight, not its level areas.
- Its places are its patrol's last points, the same in the air and on foot.
- It leaves a place it hasn't reached in 240 ticks.
- Its bolts are drawn as the kit's beams.
- Its jetpack vanishes from its back as it comes off, in place of flying away.

Left out: its cover, its patrol while calm, the ones that drop in or teleport, what some wait
for, its group's alert, the mirrored ones, the check before firing on level 16, and its
jetpack's flames.

### Not read, or not traced

Sub-mode 2, states 0x23 to 0x26 (coming in by a teleport, hidden), its jetpack's flight
(0x1EA5) and flames, its lean as it flies (up to 20°), and its other joint layers (points 5 to
8, its antennae). Nothing here is traced.

## Qwark's Hideout's enemies [code, data, UYA NTSC, 2027-01-02]

- **The image:** `cache/ghidra/ee/uya-hideout.ee.bin`, the EE memory of
  `uyantsc-hideout-play.p2s` (level 19), in the Ghidra project `uya-hideout`. Addresses are
  in `re/SCUS-97353/symbols-hideout.toml`. `enemy_find_target` is at 0x447C40.
- **Its enemies:** 60 of class 0x1C13 and 45 of 0x1AB8 (below).
- **Its moby table** is at the pointer 0x1E7E48.

## Class 7187 (0x1C13), the gnome [code, data, UYA NTSC, 2027-01-02; not traced]

A garden gnome about 1 u tall, in a propeller hat, a clipper blade on each hand, only on
Qwark's Hideout (60). Many lie buried and pop up all together. They run at their prey, cut
twice, hop back and round to its front, and dance once the hero is dead. Any hit kills one.
The name is ours. Its functions: update 0x3BEBB0, pre-update 0x3C0090, set-up 0x3C0500, its
walk 0x3C07A0, its blades 0x3C0920, post-update 0x3C0AA8, removal 0x3C0B48, death 0x3C0B98,
group alert 0x3C0C10.

### Numbers [data, all 60]

| Pvar | Value | What |
|---|---|---|
| +0x30 | 1 | health |
| +0x44 | 25 | its blades' damage |
| +0x410 | −1; 4 have one | a moby it goes for, instead of looking for prey |
| +0x420, +0x428 | −1, or a level area | where it looks, calm or buried, and otherwise |
| +0x424 | 8 u (50), 4 (6), 32 (4) | sight calm or buried, within 3 u of its height |
| +0x42C | 16 u (52), 8 (4), 32 (4) | sight otherwise |
| +0x430 | −1; 2 have one | its patrol, a path |
| +0x434 | 1 for 2 | it walks while calm (its patrol, or round home), rather than idling |
| +0x43C | 8 u, one 3 | how far round home |
| +0x440 | 1 for 23 | it starts buried |
| +0x444 | 1 | it comes back through a spawner, out of play until then |

- A new sighting needs a clear line from 0.5 u over its origin to 0.5 u over its prey.
- **Gone at the start** if the hero is within 9 u as it is set up.
- **Its gaits** (0x1DE840 to 0x1DE8BC): walking 0.75 u/s, 7.5 u/s²; chasing 1.5 u/s,
  10 u/s², both times its run's rate, 1.5 (so 2.25 u/s and 15 u/s²). It turns at 720°/s² up
  to 360°/s, times the rate. Its body's radius is 0.2 u, and it arrives within 0.25 u.
- Mirrored one time in three.

### Sub-modes (+0x95)

1 gone, 2 buried, 4 calm, 5 alert (600 frames, then calm), 6 fighting, 7 dying. Seeing prey
in any but 7: fighting, state 9, and its whole group is alerted: the buried come up (state 4),
the calm turn alert (state 8).

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 1 | out of play | its spawner |
| 2 buried | not drawn, sequence 2 | seeing prey, or its group alerted: 4 |
| 3 | waits 30–90 frames | 4 |
| 4 **comes up** | sequence 3, rising 0.1333 × (1 − frame/10)² u a frame to frame 10; sequence 4, falling at 5 u/s² to where it was placed; sequence 5 | frame 28 of 5: 9 |
| 5 | thrown in by its spawner [not read] | |
| 6 idle | sequence 0 for 180–360 frames, then 1, over again | |
| 7 walk | sequence 9 for 360–480 frames, from point to point round home or along its path, then 1 | at its end: again |
| 8 alert | sequence 1, then 0 for 60–180 frames, over again | |
| 9 **chase** | sequence 10 to a point 0.75 u short of its prey | within 0.25 u of it: 10. Against another gnome: 0xB, 0xC or 0xD at random |
| 10 **cuts** | sequence 0 for 10 frames, then 12 (over 6): its left blade from frame 9. If that didn't hit the hero, sequence 13 (no blend): its right from frame 20. It doesn't turn | the end of 12 if it hit, else frame 40 of 13: prey within 2 u, 0xB; else 9 |
| 0xB **hops back** | sequence 14 (over 6): off at frame 6, 4.5 u/s back and 4.5 up; lands at 20 | frame 28: prey beyond 2 u, 9; else 0xC or 0xD, whichever goes round toward its prey's front |
| 0xC, 0xD **hop aside** | left in sequence 8, right in 7: off at frame 6, 4.5 u/s aside and 4.5 up; lands at 23 | frame 42: 9. With no room 1 u to that side: 9 at once |
| 0xE | sequence 11 to frame 36 | never entered |
| 0xF **dances** | the hero dead: sequence 15, facing him, the killer at once and the others after 15–60 frames | frame 70: calm |

- Its hops fall at 19.6 u/s² (2 × 9.8).
- **Its blades** are balls midway between two points, as wide as the points are apart: 3 and 4
  for the first cut, 1 and 2 for the second.

### Hits and death

Reaction block: small 0.1, big 1, but any hit kills. Its model has no launches of its own, so
it flies by the block: 15 u/s across, 1.25 up, rise 15, fall 25, ease 2; sequence 17 two
times in three, 18 one.

### Where its points are [data, UYA NTSC, from Qwark's Hideout's core]

Its blades' balls, 0.47 u in radius, in u from its origin (ahead, right, up):

| Cut | Frame | Ball |
|---|---|---|
| first (sequence 12) | 9 | −0.38, 0.18, 0.71 |
| | 11 | 0.59, 0.29, 0.64 |
| | 13 | 0.59, −0.38, 0.23 |
| | 15, 17 | 0.40, −0.51, 0.21 |
| second (13) | 20 | −0.34, −0.06, 0.66 |
| | 24 | −0.01, −0.51, 0.52 |
| | 26 | 0.41, −0.42, 0.38 |
| | 28 to 40 | 0.44–0.65, 0.41–0.64, 0.16–0.22 |

Point 0 is on joint 10, 1 on 35, 2 on 62, 3 on 50 and 4 on 63.

### In the kit

`rac_demo/src/enemy/gnome.rs`, on the grunt's hits and walkers. Six lie buried west of the
drones at the demo's south end. Stand-ins:
- It sees prey within its sight, not its level areas, and its line to it isn't checked.
- Its squad comes up on seeing one of it fight, rather than by a call; a squad is those with
  the same `calls` in the level's spawns.
- It dances for any hero dead within its sight.

Left out: those that come back through a spawner, the ones that go for a given moby, the
mirrored ones, the earth they throw up and their sounds. At the kit hero's 10 health, one cut
(25) kills them.

### Not read, or not traced

Its spawner and being thrown in (states 1 and 5). Nothing here is traced.

## Class 6840 (0x1AB8), the hover guard [code, data, UYA NTSC, 2027-01-02; not traced]

A robot in Captain Qwark's likeness hovering on a jet, a gun for each hand, only on his Hideout
(45). It goes to a place, aims, and when its group's turn comes round to it fires six shots; up
close it swipes. It loses pieces as it is hurt, and about a third of those killed go on as a
torso that drags itself along on its arms. The name is ours. Its functions: update 0x3AE060,
pre-update 0x3B0198, set-up 0x3AFAE0, post-update 0x3AFE10, where to go 0x3B0508, the line at a
height 0x3B0608, fire 0x3B08B0, blowing up 0x3B0AB8, its own kind in the way 0x3B0BF0, a piece
off 0x3B0CD8, pieces by health 0x3B0FB8, becoming a torso 0x3B1070; the group's turn 0x3ADE18
(its own and cooled down), 0x3ADE38 (take) and 0x3ADE98 (give up).

### Numbers [data, all 45]

| Pvar | Value | What |
|---|---|---|
| +0x30 | 108 | health |
| +0x44, +0x45 | 40, 40 | damage: its shots', its swipe's |
| +0x350, +0x358 | −1, or a level area | where it looks, calm and otherwise |
| +0x354 | 16 u | sight calm, within 10 u of its height |
| +0x35C | 48 u (32), 64 (10), 32 (3) | sight otherwise |
| +0x360 | −1; 8 have one | a path to go to an end of |
| +0x364 | −1; 28 have one | its way in, a path flown once |
| +0x368 | −1; 2 have one | a cuboid to go to |
| +0x36C | −1; 4 have one | an area whose cuboids are its places |
| +0x374 | 1 for 43 | it keeps its place, rather than chasing |
| +0x37C, +0x388 | −1; 18 have one; 10–180 frames | it waits for that moby to die (or become a torso), then that long |
| +0x384 | 180 | frames between its bursts |
| +0x3A0 | 0; 120 for 4 | frames it waits once alerted |
| +0x3A4 | 30 | percent of those killed that become a torso |
| +0x3A8 | 1 for 5 | it starts underground |
| +0x3AA | 1 for 10 | it starts asleep |
| +0x3AC | 1 for 2 | it goes back and forth on its path, firing only on its turn |

Its walker: 15 u/s², 7.5 u/s, turning at 1,440°/s² up to 720°/s, moving once it faces its way
within 95°. Fighting, it always turns to its prey, up to 1,440°/s.

### Sub-modes (+0x95)

0 calm, 1 alert, 2 fighting, 3 reacting (state 0x1D), 4 waiting for another's death, 5 a
torso. Seeing prey, or being alerted, wakes its whole group.

### States (+0x20)

| State | Does | Ends |
|---|---|---|
| 1 idle | sequence 0, one time in 300 sequence 1 | |
| 2 | waits for its moby +0x37C | |
| 4 asleep | sequence 2; after 480 frames now and then sequence 1 | |
| 5 underground | 4 u down | |
| 6 alert | sequence 1 | after 1,200 frames: 1 or 4 |
| 8 wakes | sequence 3 at 0.75 | 0xC |
| 9 **pops up** | its height −4 + 18.3t² u for 27 frames | 10 |
| 10, 0xB | 15t − 25t² u over its place (sequence 4), then lands (5) | 0xC |
| 0xC **where to** | its way in (0xD); then its path, to the farther end (0xE), or back and forth (0xF, 0x10); its area's cuboid farthest from its prey and not the last (0x12); its cuboid, or its own place (0x11); else 0x13 | |
| 0xD to 0x12 | there, turning to its prey | within 1 u: 0x14 |
| 0x13 **chase** | at its prey, round what is in the way | within 4 u: 0x19 |
| 0x14 **aims** | sequence 8 (over 10), or 6, its body raised, when the line 0.5 u up isn't clear | its turn, cooled down, at the sequence's end: takes the turn, 0x17; from 6 first 0x16 |
| 0x16 | sequence 8 at 10 times its speed | 0x17 |
| 0x17 **fires** | sequence 9 at twice its speed, three times, a shot at frame 4 from its right gun and at 12 from its left; then sequence 8 | 0x1A. One of its own kind in the way: stops |
| 0x1A | sequence 10; its cool-down starts | 0x18 |
| 0x18 | gives up the turn | back to the state it came from |
| 0x19 **swipes** | sequence 7, hurting through frames 13–15 | as 0x18 |
| 0x1B **laughs** | sequence 11, after a shot of its own hit the hero | as 0x18 |
| 0x1D | a hit's reaction | 0xC |

- **Turns to fire** (+0xBC of each of the group): one of a group at a time. It gives the turn
  up when it is done, hurt, dead or a torso.
- **Prey within 4 u** across and 1.5 u of its height plus 1 takes it from any of these to
  0x13.
- **Its swipe** is a ball of 1.4 u at 0.6 of the way out to its point 3, 0.3 u up, pushing at
  2.4.
- It breaks class 0x1CB7 in its way (0x3B06E8), and spawns a class 0x1D62 under itself whose
  update does nothing.

### The shot (class 0x1DE0, spawn 0x3D04E8, update 0x3D0420)

15 u/s in a straight line for 400 frames, from 0.3 u toward its prey and 0.1 u along the
muzzle's axis. It goes at its prey's place (+0x220), or its feet when those are more than 5 u
below the robot. One in four is aimed 0.8–1.2 u off in x and in y, either way.

### Hits, pieces and death

- **Reactions:** small 0.3, big 2. Its model's launches: sequence 12 kind 0 (none), 13 kind 1
  (up 2, rise 27, fall 58, ease 7, frames 7–15), 14 kind 3 (none).
- **Pieces:** its body is bangles (moby +0x7C), whole 0x1EFF: bits 0–7 and 9–12. Each 13.33%
  of its health lost takes one of 1, 2 (and 3 with it), 4, 5, 6 and 7 at random; losing 1
  shows 8, what was under it.
- **Killed,** it explodes at its point 4; or, 31 times in 100, becomes a torso, once.
- **The torso** (head, chest and bare arms): mask 0x701 (bits 0, 8, 9 and 10), a tenth of its
  health, body radius 1.5, walker 30 u/s², 1.5 u/s, turning at about 20°/s² up to 288°/s.

| State | Does | Ends |
|---|---|---|
| 0x1E | falls (sequence 14) | 0x1F |
| 0x1F | sequence 15 at twice its speed | prey in sight: 0x20 |
| 0x20 | sequence 16 at its prey | within 2.8 u across and 1.5 of height, the line 0.2 u up clear: 0x21 |
| 0x21 **swipes** with its left hand | sequence 17, hurting through frames 9–13: a ball of 0.8 u at 0.7 of the way out to point 2, 40 damage, pushing at 2.4 | 0x1F |

### Where its points are [data, UYA NTSC, from Qwark's Hideout's core]

In u from its origin (ahead, right, up):

| Point (joint) | When | Where |
|---|---|---|
| 3 (23), right gun | frame 4 of sequence 9 | 1.62, 1.20, 1.85 |
| 2 (18), left gun | frame 12 of 9 | 1.38, −1.34, 1.92 |
| 3 | 13, 14 and 15 of 7 | −2.06, 0.44, 2.42; 4.30, 1.33, 0.84; 2.59, −2.29, 1.62 |
| 2 | 9, 11 and 13 of 17 | 4.33, −1.65, 0.79; 3.30, 1.53, 0.59; 2.57, 1.78, 0.63 |
| 4 (9), its middle | at rest | 0.25, 0, 1.96 |

The others: 0 on joint 0, 1 on 24, 5 on 13, 6 to 10 on 25 to 29, 11 on 5, 12 on 8 and 13
on 20.

### In the kit

`rac_demo/src/enemy/guard.rs`, on the grunt's hits and walker. Three are between the bruisers
and the arcers at the demo's south end, all of one squad, two with a way in, and a fourth
waits to come in for one that dies. Its bangles are parts of its model the kit shows by its
mask (`EnemyModel::pieces`). Stand-ins:
- It sees prey within its sight, not its level areas, and 32 u off when roused, not 48.
- Its squad is alerted by seeing one of it fight, hit or killed, rather than by a call.
- Its places (for a kind with some) are its patrol's last points, the rest its way in.
- It goes straight, not round what is in its way.
- What waits for one to die comes in alert, without a wait of its own (+0x388).
- A torso's second death pays its XP again [not read whether the game's does].
- Killed by a gun that swallows, sucks in or freezes it, or as a duck, it never becomes a
  torso.

Left out: the two that go back and forth on a path, its laugh, class 0x1CB7's breaking, its
lean, its pieces' flight as they come off, its explosion's look, its glow and its voice. At the
kit hero's 10 health, one shot (40) kills them.

### Not read, or not traced

Its voice lines (0x3ADEF0) and the glow it draws (0x3B1218). Nothing here is traced.

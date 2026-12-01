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
  isn't read beyond 5821:

  | Class | Count | Update | Note |
  |---|---|---|---|
  | 5821 (0x16BD) | 58 | 0x34FC70 | the grunt, below |
  | 5860 (0x16E4) | 12 | 0x353358 | the grunt's death alerts 0x16E4 and 0x16E5 (pvar +0x2F8) |
  | 6306 (0x18A2) | 18 | 0x39F150 | |
  | 6886 (0x1AE6) | 28 | 0x3C7618 | high up (z about 296) |
  | 7693 (0x1E0D) | 11 | 0x3DFEB8 | |
  | 6776 (0x1A78), 7303 (0x1C87) | 10, 6 | 0x3B7330 | one update for both |
  | 500, 501, 511 | 131, 14, 41 | 0x33A5C0 | crates (`crate_update`) |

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
   count up, and the walker's ground and gravity step runs (0x44EB78, 2.5).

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
  and sub-mode (+0x48: 4), plays the reaction's sequence (from the class's own table,
  0x450D80, or the block's: +0x16 for death, 7 or 8 at random for the grunt) over 3
  frames, and launches it: across at the push's ground direction × block +0x1C (0.25
  u/frame, 15 u/s), up at the push's height × block +0x20 (0.0167 u/frame); grade 2
  takes half of both, grade 3 three quarters, grade 5 one and a half. The push is held
  to at least 1 across and 1 up, so every hit of 1 or less knocks the same. It turns to
  face back along the push.
- **The flight** (`enemy_react_update`, 0x451430, run by sub-mode 4 through
  `enemy_effects_update`): its rise slows by block +0x24 a frame (0.00694 u/frame², 25
  u/s²), then falls by +0x28 (0.00972, 35 u/s²); its speed across eases toward 0.033
  u/frame by +0x2C (0.000556) a frame. The sequence's speed is set so that its frames
  +0x72 to +0x73 (11 to 17 for death) span the time in the air; on landing it slides,
  slowed by 10% a frame for 3 frames. Outside the 2–1021 u box, or when the reaction is
  over, it reports back to `grunt_update`: chase or stand, or die (the death list).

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
  the class's own reaction table (0x450D80) and the grades' sequences for 1 to 3; the
  gun effects' kinds 1–4 in the reaction block (+0x18, run by 0x445F50, 0x446E68,
  0x446A00, 0x446480); the end of `enemy_react_update` (from 0x4518A0).
- The path functions (0x455E98, 0x455C88, 0x457440, 0x455FB8, 0x4560C8) and what pvar
  +0x2D0's 0x42 selects in the target search.
- The ground and gravity step (0x44EB78) and the contact test (0x3F9498).
- Its sounds and effects (none called directly by the update: they may be in the class's
  sequences or the shared functions).
- A trace to check the walker's numbers and the swing's timing in play: `uyantsc-veldin-
  play.p2s` has two grunts near the start (`docs/re-setup.md`, the ledge and death rows).

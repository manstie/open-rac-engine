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
  isn't read beyond 5821 and 5860:

  | Class | Count | Update | Note |
  |---|---|---|---|
  | 5821 (0x16BD) | 58 | 0x34FC70 | the grunt, below |
  | 5860 (0x16E4) | 12 | 0x353358 | the gunner, below; the grunt's death alerts it (pvar +0x2F8) |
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
4. `gunner_post_update`: timers +0x2F0 and +0x2F4, frames in the state, the ground and
   gravity step (0x44EB78, 2.5), and, with a gun, its glint (a lens flare of 0.4 by 0.3 at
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

- The class's own reaction table (0x450D80) for hits below a kill, the trail and glow
  effects of the shot and what it does on hitting (0x3CC220, 0x3CC4F0), the drop's fall
  (0x458F98), states 0x11 and 0x17, the path code, and the 0x16E5 class its group alert
  names.

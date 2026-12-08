//! The hero kit's input layer (PLAN.md P1.3, G3).
//!
//! - [`Action`]s are bound to keys, mouse buttons, the wheel and gamepad buttons through
//!   [`InputSettings`], which the app loads from and saves to the player's settings.
//! - Every simulation tick, [`PlayerInputPlugin`] fills [`PlayerInputs`] with one compact
//!   [`PlayerInput`] per player, in `rac_sim::SimSet::Input`. That is all the simulation
//!   reads, and all that replays record and the netcode sends.
//! - Menus read [`ActionState`] instead, once a frame.
//! - [`PadLayout`] moves the pad's buttons as UYA does in its gun cameras.
//! - A controls screen changes bindings by [`Slot`] ([`InputSettings::assign`], which
//!   settles clashes), and catches the button to bind with a [`BindingCapture`].
//! - [`InputSource`] switches the simulation between the local devices and a replay of an
//!   [`InputRecording`]; an [`InputRecorder`] captures one.
//!
//! The crate has no dependency on the games' discs or formats.

mod action;
mod player_input;
mod rebind;
mod recording;
mod sampling;
mod settings;

use bevy::{input::InputSystems, prelude::*};
use rac_sim::SimSet;

pub use action::{Action, Buttons};
pub use player_input::{ANGLE_UNITS_PER_TURN, LocalPlayer, MAX_PLAYERS, PlayerInput, PlayerInputs};
pub use rebind::{BindingCapture, Caught, Change, Control, RebindError, SLOTS, Slot};
pub use recording::{InputRecorder, InputRecording, InputSource, RecordingError};
pub use sampling::{ActionState, LocalSampler, PadLayout, reset_inputs};
pub use settings::{
    Binding, Device, InputSettings, MoveKey, MoveKeys, WheelDirection, apply_dead_zone,
};

/// Samples the local devices each frame and latches [`PlayerInputs`] each tick.
///
/// Insert [`InputSettings`] before adding the plugin to use saved settings; otherwise the
/// defaults apply.
pub struct PlayerInputPlugin;

impl Plugin for PlayerInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InputSettings>()
            .init_resource::<ActionState>()
            .init_resource::<LocalSampler>()
            .init_resource::<PlayerInputs>()
            .init_resource::<LocalPlayer>()
            .init_resource::<InputSource>()
            .init_resource::<BindingCapture>()
            .init_resource::<PadLayout>()
            .add_systems(PreUpdate, sampling::sample_devices.after(InputSystems))
            .add_systems(
                FixedUpdate,
                sampling::latch_tick_inputs.in_set(SimSet::Input),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
        time::TimeUpdateStrategy,
    };
    use rac_sim::{SimPlugin, TICK_HZ};
    use std::time::Duration;

    /// An app with one tick per update and no window. The device resources are added by
    /// hand rather than by Bevy's `InputPlugin`, which would clear the presses the tests
    /// make before the sampler saw them.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, SimPlugin, PlayerInputPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<AccumulatedMouseScroll>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / TICK_HZ,
            )));
        app.update(); // Starts the clock.
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
    }

    fn release(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(key);
    }

    fn local_input(app: &App) -> PlayerInput {
        app.world().resource::<PlayerInputs>().get(0)
    }

    #[test]
    fn keys_become_a_tick_input() {
        let mut app = app();
        press(&mut app, KeyCode::Space);
        press(&mut app, KeyCode::KeyW);
        press(&mut app, KeyCode::KeyD);
        app.update();
        let input = local_input(&app);
        assert!(input.held(Action::Jump));
        assert!(input.pressed(Action::Jump));
        // Keys push both axes fully, like a PS2 stick in a corner.
        assert_eq!(input.move_stick, [127, 127]);
        assert!(
            app.world()
                .resource::<ActionState>()
                .just_pressed(Action::UiAccept)
        );

        // Still held at the next tick, but no longer newly pressed.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.update();
        let input = local_input(&app);
        assert!(input.held(Action::Jump));
        assert!(!input.pressed(Action::Jump));

        release(&mut app, KeyCode::Space);
        app.update();
        assert!(!local_input(&app).held(Action::Jump));
    }

    #[test]
    fn a_replay_reproduces_a_recording() {
        let mut app = app();
        app.insert_resource(InputRecorder(InputRecording::new(2)));
        let script = [
            Some(KeyCode::Space),
            None,
            Some(KeyCode::KeyF),
            Some(KeyCode::KeyA),
            None,
        ];
        let mut live = Vec::new();
        for key in script {
            if let Some(key) = key {
                press(&mut app, key);
            }
            app.update();
            live.push(local_input(&app));
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .release_all();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .clear();
        }
        let recording = app
            .world_mut()
            .remove_resource::<InputRecorder>()
            .unwrap()
            .0;
        assert_eq!(recording.ticks(), script.len());

        let mut replay = self::app();
        replay.insert_resource(InputSource::replay(recording));
        // Local keys must have no effect during a replay.
        press(&mut replay, KeyCode::Space);
        let mut replayed = Vec::new();
        for _ in 0..script.len() {
            replay.update();
            replayed.push(local_input(&replay));
        }
        assert_eq!(replayed, live);
        assert!(replay.world().resource::<InputSource>().is_finished());
        replay.update();
        assert_eq!(local_input(&replay), PlayerInput::default());
    }

    fn pad(app: &mut App, pad: Entity, buttons: &[GamepadButton]) {
        let mut entity = app.world_mut().entity_mut(pad);
        let mut gamepad = entity.get_mut::<Gamepad>().unwrap();
        gamepad.digital_mut().reset_all();
        for &button in buttons {
            gamepad.digital_mut().press(button);
        }
    }

    #[test]
    fn both_triggers_lock_on_and_one_strafes() {
        let mut app = app();
        let gamepad = app.world_mut().spawn(Gamepad::default()).id();
        pad(&mut app, gamepad, &[GamepadButton::LeftTrigger2]);
        app.update();
        let input = local_input(&app);
        assert!(input.held(Action::Strafe));
        assert!(!input.held(Action::LockOn));

        pad(
            &mut app,
            gamepad,
            &[GamepadButton::LeftTrigger2, GamepadButton::RightTrigger2],
        );
        app.update();
        let input = local_input(&app);
        assert!(input.held(Action::LockOn) && input.pressed(Action::LockOn));
        assert!(input.held(Action::Strafe));

        // Held on, the second tick is no new press.
        let mut entity = app.world_mut().entity_mut(gamepad);
        entity.get_mut::<Gamepad>().unwrap().digital_mut().clear();
        app.update();
        let input = local_input(&app);
        assert!(input.held(Action::LockOn) && !input.pressed(Action::LockOn));
    }

    #[test]
    fn the_gun_cameras_move_the_shoulder_buttons_as_uya_does() {
        use GamepadButton::{LeftTrigger, LeftTrigger2, RightTrigger, RightTrigger2};
        let mut app = app();
        let gamepad = app.world_mut().spawn(Gamepad::default()).id();
        let held_with = |app: &mut App, buttons: &[GamepadButton]| {
            pad(app, gamepad, buttons);
            app.update();
            local_input(app)
        };
        // As they are: R1 crouches, L1 looks.
        let input = held_with(&mut app, &[RightTrigger]);
        assert!(input.held(Action::Crouch));
        let input = held_with(&mut app, &[LeftTrigger]);
        assert!(input.held(Action::FirstPerson) && !input.held(Action::Jump));

        app.insert_resource(PadLayout::GunCameras);
        let input = held_with(&mut app, &[RightTrigger]);
        assert!(!input.held(Action::Crouch));
        let input = held_with(&mut app, &[RightTrigger2]);
        assert!(input.held(Action::Crouch) && input.held(Action::Strafe));
        let input = held_with(&mut app, &[LeftTrigger2]);
        assert!(input.held(Action::FirstPerson));
        let input = held_with(&mut app, &[LeftTrigger]);
        assert!(input.held(Action::Jump) && !input.held(Action::FirstPerson));
        let input = held_with(&mut app, &[GamepadButton::South]);
        assert!(input.held(Action::Jump));
        // The keys stay where they were.
        pad(&mut app, gamepad, &[]);
        press(&mut app, KeyCode::ControlLeft);
        app.update();
        assert!(local_input(&app).held(Action::Crouch));
    }

    #[test]
    fn keys_and_the_mouse_never_lock_on() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<InputSettings>()
            .bindings
            .insert(
                Action::LockOn,
                vec![
                    Binding::Key(KeyCode::KeyL),
                    Binding::Mouse(MouseButton::Middle),
                ],
            );
        press(&mut app, KeyCode::KeyL);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Middle);
        app.update();
        assert!(!local_input(&app).held(Action::LockOn));
    }

    #[test]
    fn a_button_caught_for_binding_presses_nothing() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<BindingCapture>()
            .listen(Device::KeyboardMouse);
        press(&mut app, KeyCode::Space);
        app.update();
        assert!(!local_input(&app).pressed(Action::Jump));
        assert!(
            !app.world()
                .resource::<ActionState>()
                .just_pressed(Action::UiAccept)
        );
        assert_eq!(
            app.world_mut().resource_mut::<BindingCapture>().take(),
            Some(Caught::Binding(Binding::Key(KeyCode::Space)))
        );
    }

    #[test]
    fn nothing_is_saved_up_while_paused() {
        let mut app = app();
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        press(&mut app, KeyCode::Space);
        app.update();
        app.world_mut().resource_mut::<Time<Virtual>>().unpause();
        release(&mut app, KeyCode::Space);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.update();
        assert!(!local_input(&app).pressed(Action::Jump));
    }
}

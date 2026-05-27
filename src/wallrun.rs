//! Implements wallrunning primarily inspired by the Titanfall series, but which should
//! work pretty well for more grounded-in-reality titles.
//!
//! Implementation is primarily intended for horizontal wallruns; however, by tweaking the force
//! parameters and the way wish_velocity is interpreted, it can make for a convincing vertical or
//! directional wallrun as well.

use std::time::Duration;

use crate::prelude::*;
use bevy_time::Stopwatch;

/// Insert this on the same entity your [crate::kcc::CharacterController] is on in
/// order to add wallrunning to that character.
#[derive(Component, Copy, Reflect, PartialEq, Clone, Debug)]
#[require(WallrunState)]
#[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serialize", reflect(Serialize, Deserialize))]
pub struct WallrunConfig {
    pub speed: f32,
    pub acceleration_hz: f32,
    pub friction_hz: f32,
    /// Value from 0.0-1.0 for how much gravity affects the character while wallrunning compared to
    /// normally.
    /// Closer to 1.0 will feel more restrictive and relistic,
    /// closer to 0.0 will feel more floaty and sci-fi.
    pub gravity_ratio: f32,
    /// In unit/s, initial vertical kick to give the character when a wallrun begins, giving it an
    /// arc in combination with [Self::gravity_ratio].
    /// This can be altered by entering the wallrun with significant vertical velocity, i.e. while
    /// falling.
    /// Large values will result in a heavy arc, which combined with a high gravity ratio feels
    /// more realistic.
    /// Small values will result in an artifically supported, sci-fi feel.
    pub initial_vertical_vel_bump: f32,
    /// Constant acceleration applied to "stick" us to the wall when we start to come off of it,
    /// i.e. from rounding a convex corner or going over a bump. This works in-tandem with
    /// stair-stepping style stay-on-wall logic, and is required to round tight corners.
    /// Can be zero to prevent character from rounding tight corners.
    pub magnetism_acceleration_hz: f32,
    /// Velocity bump to apply when transitioning between two concave walls of different angles.
    /// This prevents players from getting stuck in corners and simulates a "kickoff" from the old
    /// wall. Can be zero.
    ///
    /// This is independent of [Self::concave_restart_angle_rad], and instead uses [Self::different_wall_angle_rad].
    pub concave_transition_bump: f32,
    /// If you transition between two walls with a concave angle sharper than this, the wallrun
    /// completely restarts, as though you jumped off the old wall and attached to the new one.
    ///
    /// Should always be positive. Set to Zero or NaN to disable transition-restarting behavior.
    pub concave_restart_angle_rad: f32,
    /// Two walls are considered to be separate (instead of the same, curved wall) if they differ
    /// by at least this much.
    ///
    /// Needs to be >0 as this is checked every frame.
    pub different_wall_angle_rad: f32,
    /// How long a wallrun on a single wall can last before you are forcibly detached (gravity wins
    /// and you fall off)
    pub duration: Duration,
    /// How long from the last wallrun before you can wallrun again.
    /// This only applies to walls of similar angles (determined by [Self::different_wall_angle_rad]). If
    /// you try to wallrun on a different wall,
    pub cooldown_time: Duration,
    /// A very brief delay where after falling off a wall you cannot re-enter a wallrun no matter what.
    /// Prevents state flickering.
    pub hysteresis_time: Duration,
    /// If you accidentally detach, you can re-enter the same wall "for free" for this
    /// amount of time as though you never fell off. It's like coyote time but for wallruns.
    /// [Self::magnetism_acceleration_hz] is applied for the duration of this grace time while detached.
    pub falloff_grace_time: Duration,
    /// **Horizontal** velocity bump in unit/s to apply when jump off of a wall.
    /// This is in the direction of ``wish_velocity``.
    pub walljump_horizontal_bump: f32,
    /// Vertical component of walljump height; determines vertical component of walljump bump.
    /// Leave as none to just use default jump behavior.
    pub walljump_height_vertical: Option<f32>,
    /// How much of the player's pure speed at the time of wallbounce we should redirect into
    /// the wallbounce direction. This ratio is responsible for the sense of "maintaining
    /// momentum". Set to lower for a more resalistic experience, higher for more action-movie.
    pub walljump_redirect_ratio: f32,
    /// Does the pitch of the camera influence the pitch of the walljump? 1.0 is full influence,
    /// 0.0 is none.
    pub walljump_vertical_modulation_ratio: f32,
    /// If true, upon pressing crouch, players will immediately fall off the wall as though their
    /// wallrun timed out.
    pub detach_on_crouch: bool,
    /// Players must hold/keep the sprint input toggled in order to not fall off the wall as thoug
    /// their wallrun timed out.
    pub detach_when_not_sprinting: bool,
    /// If the player's wish direction differs by this angle or more from the wall, we detach them
    /// from it on purpose. This allows players to "walk away" from wallruns intuitively, and
    /// pushes them to hold their input into the wall.
    pub detachment_wish_angle_rad: f32,
    /// Small velocity bump to apply when detaching from a wall under any condition (on purpose,
    /// losing contact with wall, timing out). Simulates a small "kick-off" people naturally do
    /// when wallrunning so they don't scrape the wall the whole way down.
    pub detachment_bump: f32,
    /// By default, [Self::cooldown_time] only applies if the wall you are trying to run on is of a similar angle to
    /// the previous wall.
    ///
    /// Set this to true to disable chaining, essentially meaning that characters can only wallrun
    /// on one wall before needing to touch the ground again.
    ///
    /// More complex limitation behavior should probably be tackled with a stamina bar or external
    /// counter.
    pub disable_different_angle_chaining: bool,
    /// By default, touching the ground allows you to immediately wallrun on any wall, including
    /// one of similar angle to the last one.
    ///
    /// Set this to true to prevent this behavior.
    pub disable_refresh_cooldown_on_ground: bool,
    /// By default, wallrunning will refresh the airjump counter as though you had touched the ground.
    ///
    /// Set this to true to prevent this behavior.
    pub disable_refresh_airjump: bool,
    /// Set this to Some to override the base [CharacterController] coyote time for walljumps.
    pub walljump_coyote_time: Option<f32>,
}

impl WallrunConfig {
    /// Implements a Titanfall-inspired preset for wallrunning
    pub fn default_arcade() -> Self {
        Self {
            speed: 16.,
            acceleration_hz: 8.,
            friction_hz: 4.,
            gravity_ratio: 0.2,
            initial_vertical_vel_bump: 2.,
            magnetism_acceleration_hz: 12.,
            concave_transition_bump: 10.,
            concave_restart_angle_rad: 75.0_f32.to_radians(),
            different_wall_angle_rad: 10.0_f32.to_radians(),
            duration: Duration::from_secs_f32(1.75),
            cooldown_time: Duration::from_secs(2),
            hysteresis_time: Duration::from_secs_f32(0.05),
            falloff_grace_time: Duration::from_secs_f32(0.3),
            walljump_horizontal_bump: 5.5556,
            walljump_height_vertical: None,
            walljump_redirect_ratio: 0.5,
            walljump_vertical_modulation_ratio: 0.,
            detach_on_crouch: true,
            detach_when_not_sprinting: false,
            detachment_wish_angle_rad: 50.0_f32.to_radians(),
            detachment_bump: 2.,
            disable_different_angle_chaining: false,
            disable_refresh_cooldown_on_ground: false,
            disable_refresh_airjump: false,
            walljump_coyote_time: None,
        }
    }
    /// Implements a more grounded, more controllable preset for wallrunning
    pub fn default_realistic() -> Self {
        // TODO: These values are the same as arcade, experiment and find more realistic values.
        Self {
            speed: 12.,
            acceleration_hz: 3.,
            friction_hz: 4.,
            gravity_ratio: 0.2,
            initial_vertical_vel_bump: 4.,
            magnetism_acceleration_hz: 4.,
            concave_transition_bump: 10.,
            concave_restart_angle_rad: 75.0_f32.to_radians(),
            different_wall_angle_rad: 10.0_f32.to_radians(),
            duration: Duration::from_secs_f32(3.),
            cooldown_time: Duration::from_secs_f32(0.5),
            hysteresis_time: Duration::from_secs_f32(0.05),
            falloff_grace_time: Duration::from_secs_f32(0.2),
            walljump_horizontal_bump: 4.,
            walljump_height_vertical: None,
            walljump_redirect_ratio: 0.4,
            walljump_vertical_modulation_ratio: 0.8,
            detach_on_crouch: true,
            detach_when_not_sprinting: false,
            detachment_wish_angle_rad: 50.0_f32.to_radians(),
            detachment_bump: 3.,
            disable_different_angle_chaining: false,
            disable_refresh_cooldown_on_ground: false,
            disable_refresh_airjump: false,
            walljump_coyote_time: None,
        }
    }
}

impl Default for WallrunConfig {
    fn default() -> Self {
        WallrunConfig::default_arcade()
    }
}

#[derive(Component, Default, Reflect, PartialEq, Clone, Debug)]
#[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serialize", reflect(Serialize, Deserialize))]
struct WallrunState {
    is_wallrunning: bool,
    /// Used to apply cooldowns for wallruns on a wall of similar normal.
    last_wallrun: Stopwatch,
    /// How long we've spent in this wallrun
    time_in: Stopwatch,
    /// Intermediate stopwatch used to keep track of reattachment and hysteresis behaviors. How
    /// long since we've detached from the wall but are still considered "in" the wallrun due to
    /// grace periods.
    grace: Stopwatch,
}

/// Insert this on the same entity as your [crate::camera::CharacterControllerCameraOf] in order to
/// add a tilt away from the wall, as though your character's feet are touching it but the head is
/// leaning away. Requires [WallrunConfig] to work
#[derive(Component, Default, Copy, Reflect, PartialEq, Clone, Debug)]
#[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serialize", reflect(Serialize, Deserialize))]
pub struct WallrunCameraTilt {
    /// In radians, how far the camera tilts away from the wall at max tilt
    pub camera_tilt_angle: f32,
    /// Factor to multiply delta by when altering camera tilt. Higher values = faster tilt.
    pub camera_tilt_coefficient: f32,
}

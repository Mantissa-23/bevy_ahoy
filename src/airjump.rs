//! Double, triple, etc. jumps, when the Character is in the air.
//! Consumes a counter which is restored, by default, when entering any non-air state, i.e.
//! grounded, craning, water, wallrun, etc.

use std::time::Duration;

use crate::prelude::*;

/// How airjumps interact with the character controller's current vertical velocity.
#[derive(Default)]
enum OverwriteVerticalVelocityMode {
    /// Airjumps never overwrite vertical velocity, only sum with it.
    /// Rare but some games like Destiny 2 do this.
    Never,
    /// Airjumps only overwrite falling velocity, and sum with rising velocity.
    /// This is expected behavior for most games with an airjump.
    #[default]
    FallOnly,
    /// Airjumps only overwrite rising velocity and sum with falling velocity.
    /// I don't think any games do this but it's here for completeness :)
    RiseOnly,
    /// Airjumps always overwrite vertical velocity, and never sum.
    /// More common in 2d games like Celeste than 3d game.
    Always,
}

#[derive(Component)]
pub struct AirjumpConfig {
    /// Number of airjumps one can perform before needing to return to ground to recharge.
    pub airjump_count: u16,
    /// Jump height specifically for airjumps. Leave as None to just use the base
    /// CharacterController jump height instead.
    pub airjump_height: Option<f32>,
    /// See [OverwriteVerticalVelocityMode]
    pub overwrite_vertical_velocity: OverwriteVerticalVelocityMode,
    /// If you spend this much time in the air without airjumping, you will not be allowed to.
    /// Resets with each airjump (for multiple jumps).
    /// Leave <= 0 for unlimited timeout.
    pub airjump_timeout: Duration,
}

impl Default for AirjumpConfig {
    fn default() -> Self {
        Self {
            airjump_count: 1,
            airjump_height: default(),
            overwrite_vertical_velocity: default(),
            airjump_timeout: default(),
        }
    }
}

#[derive(Component)]
pub struct AirjumpState {
    /// How many airjumps you can perform before running out.
    ///
    /// This is left public so players can alter the counter using their own logic, i.e. Celeste-style
    /// boost recharges, restoring jumps on kill, or removing airjumps in a downdraft.
    pub remaining_airjumps: u16,
    /// If this timer expires, the character will no longer be allowed to airjump
    pub timeout: Timer,
}

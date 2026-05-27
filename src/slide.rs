//! Implements ground-sliding. The state of sliding works as such:
//! 1. If the character crouches above a certain speed (usually >sprint speed is what is desired for
//!    most games), they will enter a slide instead of a crouch.
//! 2. They will receive a "slideboost" which goes on cooldown when it activates, if it isn't
//!    already on cooldown. This only triggers from ground->slide, not from air->slide.
//! 3. Once the character drops below a threshold speed (usually <=crouch speed), they enter the
//!    crouch state instead of the slide state.
//!
//! Slides can be entered directly from an in-air state when transitioning to a grounded state.
//! Sliding disables certain other transitions such as wallrunning, ledge clambering, etc.
//!
//! Characters automatically exit slides when uncrouching.
use std::time::Duration;

use crate::prelude::*;

/// Add to a character controller to enable sliding when crouching above a certian speed. See
/// [crate::slide] for more details.
#[derive(Component, Copy, Reflect, PartialEq, Clone, Debug)]
#[require(SlideState)]
#[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serialize", reflect(Serialize, Deserialize))]
pub struct SlideConfig {
    /// in unit/s, the character has to be going at least this fast when crouching to slide
    /// instead of crouch. Leave as None to use sprint speed.
    enter_threshold_speed: Option<f32>,
    /// in unit/s, the character has to be going at least this slow while sliding to be forced to
    /// leave a slide. Leave as none to use base ground speed.
    exit_threshold_speed: Option<f32>,
    slide_friction_hz: f32,
    /// in unit/s, the speed bump the character gets in the current velocity (note: not wish
    /// velocity) in the direction of movement.
    slideboost_bump: f32,
    /// how long it takes after triggering a slideboost before it can be triggered again.
    slideboost_cooldown: Duration,
}

impl Default for SlideConfig {
    fn default() -> Self {
        Self {
            enter_threshold_speed: None,
            exit_threshold_speed: None,
            slide_friction_hz: 4.,
            slideboost_bump: 3.,
            slideboost_cooldown: Duration::from_secs(3),
        }
    }
}

#[derive(Component, Default)]
pub struct SlideState {
    is_sliding: bool,
}

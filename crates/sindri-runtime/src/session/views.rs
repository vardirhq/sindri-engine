//! What a host reads off a session to draw a frame: the runtime state kept
//! beside the world.

use sindri_scene::ScreenUi;

use super::Session;

impl Session {
    /// The screen UI as the last step read it: what is focused, where each
    /// element was laid out.
    #[must_use]
    pub const fn screen_ui(&self) -> &ScreenUi {
        &self.screen_ui
    }

    /// The live flecks, for whatever draws the frame.
    pub const fn effects(&self) -> &sindri_scene::Effects2d {
        &self.effects
    }

    /// The meshes the scripts have built, for whatever draws the frame.
    #[must_use]
    pub const fn meshes(&self) -> &sindri_scene::BuiltMeshes {
        &self.meshes
    }
}

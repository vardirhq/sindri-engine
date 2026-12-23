//! The whole screen for the game: no status or navigation bar until a player
//! swipes for one, and the strips beside a camera cut-out drawn on too.
//!
//! Only a window's Java half has these, and only Android's own thread may ask
//! for them.

use jni::objects::{JObject, JValue};
use jni::refs::Global;
use jni::{JavaVM, jni_sig, jni_str};
use sindri_player::AndroidApp;

/// `View.SYSTEM_UI_FLAG_*`: hide the navigation bar and the status bar, lay
/// the game out as if neither were there, and hide them again after a swipe.
const BARS_AWAY: i32 = 0x2 | 0x4 | 0x100 | 0x200 | 0x400 | 0x1000;

/// `LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_*` for an Android version:
/// `ALWAYS`, as Android 15 has it for every app, from Android 11, and before
/// that `SHORT_EDGES`, where a phone's camera is. Android 8 has no cut-outs.
const fn beside_the_camera(version: i32) -> Option<i32> {
    match version {
        30.. => Some(3),
        28.. => Some(1),
        _ => None,
    }
}

/// Asks for it. A phone that will not give it still has the game to play.
pub fn fill(app: &AndroidApp) {
    let activity = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        if let Err(error) = ask(&activity) {
            log::warn!("the system bars stay: {error}");
        }
    }));
}

#[allow(unsafe_code)] // Two pointers `AndroidApp` hands out, wrapped as it says to.
fn ask(app: &AndroidApp) -> jni::errors::Result<()> {
    // SAFETY: the pointer is the process's one Java virtual machine.
    let java = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    java.attach_current_thread(|env| -> jni::errors::Result<()> {
        let raw = app.activity_as_ptr().cast();
        // SAFETY: a global reference, valid for as long as `app` is, which
        // outlives this call and is only borrowed.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let window = env
            .call_method(
                activity.as_ref(),
                jni_str!("getWindow"),
                jni_sig!("()Landroid/view/Window;"),
                &[],
            )?
            .l()?;
        if let Some(mode) = beside_the_camera(AndroidApp::sdk_version()) {
            let layout = env
                .call_method(
                    &window,
                    jni_str!("getAttributes"),
                    jni_sig!("()Landroid/view/WindowManager$LayoutParams;"),
                    &[],
                )?
                .l()?;
            env.set_field(
                &layout,
                jni_str!("layoutInDisplayCutoutMode"),
                jni_sig!("I"),
                JValue::Int(mode),
            )?;
            env.call_method(
                &window,
                jni_str!("setAttributes"),
                jni_sig!("(Landroid/view/WindowManager$LayoutParams;)V"),
                &[JValue::Object(&layout)],
            )?;
        }
        let view = env
            .call_method(
                &window,
                jni_str!("getDecorView"),
                jni_sig!("()Landroid/view/View;"),
                &[],
            )?
            .l()?;
        env.call_method(
            &view,
            jni_str!("setSystemUiVisibility"),
            jni_sig!("(I)V"),
            &[JValue::Int(BARS_AWAY)],
        )?;
        Ok(())
    })
}

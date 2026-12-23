//! The player as Android starts one.
//!
//! An APK made by `sindri project export --target android` has no Java in it:
//! Android's own `NativeActivity` loads this library and calls `android_main`
//! on a thread of its own. Everything after that is `sindri-player`, but for
//! the few calls into Java that clear the system off the screen.

#[cfg(target_os = "android")]
mod screen;

#[cfg(target_os = "android")]
#[allow(unsafe_code)] // The name the system looks for.
#[unsafe(no_mangle)]
extern "Rust" fn android_main(app: sindri_player::AndroidApp) {
    screen::fill(&app);
    sindri_player::run_android(app);
}

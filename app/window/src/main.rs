#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! The window of umvc2-naomi: two ROMs go in, a key is pressed, and one comes out.

mod app;
#[cfg(feature = "dev")]
mod dev;
mod ink;
mod opening;
mod pointer;
mod words;

#[allow(clippy::all)]
mod screens {
    slint::include_modules!();
}

use std::process::ExitCode;

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    #[cfg(windows)]
    allow_windows_own_drawing();
    match app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            log::error!("cannot start: {problem:#}");
            // Started from a folder there is no terminal to read, and nothing at all would seem to happen.
            #[cfg(windows)]
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("umvc2-naomi")
                .set_description(format!("This app cannot start on this computer.\n\n{problem}"))
                .show();
            ExitCode::FAILURE
        }
    }
}

/// Windows can draw without a graphics driver, slower. Slint does not use that unless it is told to, and a virtual
/// machine has nothing else. Where there is a real graphics chip, that one is still taken.
#[cfg(windows)]
#[allow(unsafe_code)]
fn allow_windows_own_drawing() {
    // SAFETY: Windows guards its environment itself, so this is sound there at any time.
    unsafe { std::env::set_var("SLINT_WGPU_CPU", "1") };
}

//! Undertone: themes your Mac from its wallpaper.
mod button;
mod chip;
mod cli;
mod dot;
mod paint;
mod radio;
mod setup;
mod stage;
mod welcome;
mod window;
mod worker;

use std::path::PathBuf;
use undertone_macos::Mac;

/// The color helper sits beside this program.
fn mac() -> undertone_core::Result<Mac> {
    let exe = std::env::current_exe().and_then(|p| p.canonicalize()).map_err(|e| e.to_string())?;
    Mac::new(exe.parent().map(PathBuf::from).unwrap_or_default().join("undertone-colors"))
}

/// Where copies of locked wallpapers are kept. macOS may clear it.
fn kept() -> PathBuf {
    std::env::home_dir().unwrap_or_default().join("Library/Caches/io.github.undertone.Undertone/wallpapers")
}

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if args.is_empty() || args[0].starts_with("-psn") {
        window::run();
    } else if let Err(why) = {
        // Stop quietly when the output goes to a program that closes early, such as `head`.
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
        cli::run(&args)
    } {
        eprintln!("undertone: {why}");
        std::process::exit(1);
    }
}

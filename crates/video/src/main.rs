//! See decoder.rs. anytux-session starts this.

#[cfg(target_os = "linux")]
fn main() {
    if let Err(e) = anytux_video::decoder::main() {
        eprintln!("anytux-video: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("anytux-video runs on Linux");
    std::process::exit(1);
}

//! The viewer on its own, for run-test.ps1. `anytux.exe show` is the same.

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    anytux_host::run(std::env::args_os())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("anytux-host runs on Windows");
    std::process::exit(1);
}

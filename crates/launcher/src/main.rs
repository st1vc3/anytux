//! The program people start. Without arguments it is a window with a button
//! that starts the desktop, or first installs what that needs. The same
//! program does each of these when it is told to, in a process of its own:
//!   anytux setup    installs what is missing
//!   anytux add      gets another distro ready for the desktop
//!   anytux update   updates all of Linux
//!   anytux upgrade  replaces itself with the newest release
//!   anytux start    runs the desktop
//!   anytux show     is the window that shows the desktop
//!   anytux uninstall removes it again
//!   anytux licenses prints the licenses of all that is inside
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod guests;
#[cfg(windows)]
mod install;
#[cfg(windows)]
mod progress;
#[cfg(windows)]
mod servers;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod start;
#[cfg(windows)]
mod upgrade;
#[cfg(windows)]
mod window;
#[cfg(windows)]
mod wsl;

#[cfg(not(windows))]
fn main() {
    eprintln!("the launcher runs on Windows");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    std::process::exit(app::main());
}

#[cfg(windows)]
mod app {
    use crate::wsl::Wsl;
    use crate::{guests, install, setup, start, upgrade, window};
    use clap::{Parser, Subcommand};
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};

    /// Anytux's license, and the notices that others' work in it asks for.
    pub const LICENSES: &str = concat!(
        "Anytux\n\n",
        include_str!("../../../LICENSE"),
        "\n",
        include_str!("../../../THIRD-PARTY.txt")
    );

    #[derive(Parser)]
    #[command(name = "anytux", version)]
    struct Args {
        #[command(subcommand)]
        what: Option<What>,
        /// The WSL distro to use, if not Anytux's own.
        #[arg(long, global = true)]
        distro: Option<String>,
        /// For tests: a program in place of wsl.exe.
        #[arg(long, global = true, hide = true)]
        wsl: Option<std::path::PathBuf>,
        /// For tests: another name in the Start menu, or none for no entry.
        #[arg(long, global = true, hide = true, default_value = "Anytux")]
        entry: String,
        /// For tests: a server in place of GitHub.
        #[arg(long, global = true, hide = true)]
        releases: Option<String>,
        /// For tests: the version this takes itself for.
        #[arg(long, global = true, hide = true)]
        own_version: Option<String>,
        /// Says that this was just upgraded.
        #[arg(long, hide = true)]
        upgraded: bool,
    }

    #[derive(Subcommand)]
    enum What {
        /// Install what is missing.
        Setup {
            /// Read a user name and a password for Linux, each on a line of
            /// its own. An empty name is the user that is there already.
            #[arg(long)]
            account: bool,
        },
        /// Install another WSL distro, or look whether one that is there can be
        /// used, so that `start --with` can have its programs in the desktop.
        Add {
            name: String,
            /// Read a user name and a password for it, as for `setup`.
            #[arg(long)]
            account: bool,
        },
        /// List the WSL distros that there are to add.
        Distros,
        /// Update Arch and all programs in it.
        Update,
        /// Replace this program with the newest Anytux.
        Upgrade,
        /// Say what is missing.
        Check,
        /// Run the desktop.
        Start(start::Options),
        /// Remove Anytux, and its Linux if you want.
        Uninstall,
        /// Print the licenses of Anytux and all that is inside.
        Licenses,
        /// Show a desktop that runs already.
        #[command(disable_help_flag = true)]
        Show,
    }

    fn result(r: anyhow::Result<i32>) -> i32 {
        r.unwrap_or_else(|e| {
            println!("Error: {e:#}");
            1
        })
    }

    fn read_account(wanted: bool) -> anyhow::Result<Option<setup::Account>> {
        if !wanted {
            return Ok(None);
        }
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)?;
        setup::Account::from_lines(&text).map(Some)
    }

    fn add(wsl: &Wsl, name: &str, account: bool) -> anyhow::Result<i32> {
        guests::add(wsl, name, read_account(account)?.as_ref())?;
        println!("> Ready");
        Ok(0)
    }

    fn list(wsl: &Wsl) -> i32 {
        let lists = guests::lists(wsl);
        lists.installed.iter().for_each(|name| println!("{name:<32}installed"));
        lists
            .offered
            .iter()
            .for_each(|(name, friendly)| println!("{name:<32}{friendly}"));
        0
    }

    fn set_up(wsl: &Wsl, account: bool) -> anyhow::Result<i32> {
        setup::run(wsl, read_account(account)?.as_ref())?;
        println!("> Ready");
        Ok(0)
    }

    fn update(wsl: &Wsl) -> anyhow::Result<i32> {
        match setup::check(wsl) {
            setup::Check::Ready(_) => {}
            setup::Check::Cannot(why) => anyhow::bail!(why),
            setup::Check::Needs(_) => {
                println!("Error: Linux has to be set up first. Open anytux.exe, or run: anytux setup");
                return Ok(start::NEEDS_SETUP);
            }
        }
        // The window shows this last step.
        match setup::update(wsl)? {
            0 => println!("> Linux is up to date. There was nothing new."),
            1 => println!("> Linux is up to date. One package was updated."),
            n => println!("> Linux is up to date. {n} packages were updated."),
        }
        Ok(0)
    }

    pub fn main() -> i32 {
        let mut args = std::env::args_os();
        if args.len() > 1 {
            // SAFETY: plain calls. Started from a console, this should be
            // heard there, unless its output goes elsewhere.
            unsafe {
                if GetStdHandle(STD_OUTPUT_HANDLE).is_ok_and(|h| h.is_invalid() || h.0.is_null()) {
                    let _ = AttachConsole(ATTACH_PARENT_PROCESS);
                }
            }
        }
        if std::env::args_os().nth(1).is_some_and(|a| a == "show") {
            args.next();
            return result(anytux_host::run(args).map(|()| 0));
        }
        let args = Args::parse();
        let wsl = Wsl::new(args.distro, args.wsl);
        // An older version that replaced itself with this one says it so.
        let entry = if args.entry == install::OLD_NAME {
            "Anytux".into()
        } else {
            args.entry
        };
        let releases = upgrade::Releases::new(args.releases, args.own_version.as_deref());
        match args.what {
            None => match window::main(wsl, entry, releases, args.upgraded) {
                Ok(()) => 0,
                Err(e) => {
                    window::complain(&format!("{e:#}"));
                    1
                }
            },
            Some(What::Start(options)) => result(start::run(&wsl, &options)),
            Some(What::Setup { account }) => result(set_up(&wsl, account)),
            Some(What::Add { name, account }) => result(add(&wsl, &name, account)),
            Some(What::Distros) => list(&wsl),
            Some(What::Upgrade) => result(releases.upgrade().map(|()| 0)),
            Some(What::Update) => result(update(&wsl)),
            Some(What::Check) => {
                match setup::check(&wsl) {
                    setup::Check::Ready(_) => println!("Everything is there."),
                    setup::Check::Cannot(why) => println!("Error: {why}"),
                    setup::Check::Needs(all) => {
                        all.iter().for_each(|n| println!("It's necessary to {}.", n.describe()))
                    }
                }
                0
            }
            Some(What::Uninstall) => install::remove(&wsl, &entry),
            Some(What::Licenses) => {
                use std::io::Write;
                // Whoever reads this may stop early, which is no error.
                let _ = std::io::stdout().write_all(LICENSES.as_bytes());
                0
            }
            Some(What::Show) => 1, // handled above
        }
    }
}

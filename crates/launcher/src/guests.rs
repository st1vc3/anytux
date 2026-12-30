//! Other WSL distros whose programs open in the desktop: all that Windows
//! offers, and any that is there already. Hyprland itself always runs in our
//! own Arch, as most distros have none, or one that is too old.

use crate::setup::{Account, distros, set_guest_password};
use crate::wsl::{NO_CONSOLE, Wsl, explain};
use anyhow::{Context, Result, bail, ensure};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// As anytux-session has it too. The names go into commands without quotes.
pub fn fine_name(name: &str) -> bool {
    let fine = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    !name.is_empty() && !name.starts_with('-') && name.chars().all(fine)
}

/// What there is to choose from.
#[derive(Clone, Default)]
pub struct Lists {
    pub installed: Vec<String>,
    /// Those that aren't: what WSL calls them, and what people do.
    pub offered: Vec<(String, String)>,
}

/// The table that `wsl --list --online` prints below some words in the
/// system's language: first the names of its columns, then the distros.
fn table(text: &str) -> Vec<(String, String)> {
    let rows = text.lines().filter_map(|line| {
        let (name, friendly) = line.split_once("  ")?;
        fine_name(name).then(|| (name.to_owned(), friendly.trim().to_owned()))
    });
    rows.skip(1).collect()
}

pub fn lists(wsl: &Wsl) -> Lists {
    let mut installed = distros(wsl).unwrap_or_default();
    installed.retain(|d| !d.eq_ignore_ascii_case(&wsl.distro) && fine_name(d) && !d.starts_with("docker-desktop"));
    // Comes from the internet, without which there are none.
    let online = wsl.ask(&["--list", "--online"]).ok().filter(|out| out.fine);
    let mut offered = online.map(|out| table(&out.text)).unwrap_or_default();
    offered.retain(|(name, _)| !installed.iter().any(|d| d.eq_ignore_ascii_case(name)));
    Lists { installed, offered }
}

/// Whether an app is that of a distro: OracleLinux79.exe is OracleLinux_7_9's.
fn is_app_of(file: &str, distro: &str) -> bool {
    let plain = |s: &str| s.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "");
    file.strip_suffix(".exe").is_some_and(|f| plain(f) == plain(distro))
}

/// The program of a distro that is installed as an app.
fn app(distro: &str) -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\WindowsApps");
    let mut files = std::fs::read_dir(folder).ok()?.flatten();
    files
        .find(|f| is_app_of(&f.file_name().to_string_lossy(), distro))
        .map(|f| f.path())
}

/// Makes a distro ready for the desktop, and installs it first if it isn't
/// there. Of one that was there nothing is changed.
pub fn add(wsl: &Wsl, name: &str, account: Option<&Account>) -> Result<()> {
    ensure!(fine_name(name), "{name:?} is no name of a distro.");
    ensure!(!name.eq_ignore_ascii_case(&wsl.distro), "{name} is the desktop's own.");
    let there = |all: &[String]| all.iter().any(|d| d.eq_ignore_ascii_case(name));
    let before = distros(wsl)?;
    let guest = Wsl {
        distro: name.to_owned(),
        ..wsl.clone()
    };
    if there(&before) {
        println!("> Looking at {name}");
        let out = Wsl::run(guest.inside().args(["getent", "passwd", "1000"]), b"", |_| {})?;
        ensure!(
            out.fine && out.text.contains(":1000:"),
            "{name} has no user yet. Open it once from the Start menu, where it asks for one, and then choose it again."
        );
        return Ok(());
    }
    let account = account.context("a new distro needs a user name and a password")?;
    let user = account.name.as_deref().context("a new distro needs a user name")?;
    println!("> Downloading and installing {name}. This takes a few minutes.");
    let out = Wsl::run(wsl.command().args(["--install", name, "--no-launch"]), b"", |l| {
        println!("{l}")
    })?;
    ensure!(out.fine, "{}", explain(&out.text));
    let mut after = distros(wsl)?;
    // Some come as an app, which has to unpack them.
    if !there(&after)
        && wsl.real
        && let Some(app) = app(name)
    {
        println!("> Unpacking {name}");
        let mut command = Command::new(app);
        command.args(["install", "--root"]).creation_flags(NO_CONSOLE);
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let out = Wsl::run(&mut command, b"", |l| println!("{l}"))?;
        ensure!(out.fine, "{}", explain(&out.text));
        after = distros(wsl)?;
    }
    if !there(&after) {
        bail!(
            "{name} is installed, but Windows only sets it up when you open it. Do that once from the Start menu, then choose it here."
        );
    }
    // The user's own choice stays, whatever WSL makes of a new one.
    if let Some(default) = before.first().filter(|d| after.first() != Some(d)) {
        wsl.ask(&["--set-default", default])?;
    }
    println!("> Adding your user to {name}");
    // The name was checked, so it needs no quotes.
    let script = format!(
        "set -e
export LC_ALL=C PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
if ! getent passwd 1000 > /dev/null; then
    shell=/bin/sh; [ ! -x /bin/bash ] || shell=/bin/bash
    useradd --create-home --uid 1000 --shell $shell {user}
fi
name=$(getent passwd 1000 | cut -d: -f1)
for group in sudo wheel video render; do
    ! getent group $group > /dev/null || usermod -a -G $group \"$name\"
done
if ! grep -q '^\\[user\\]' /etc/wsl.conf 2> /dev/null; then
    printf '\\n[user]\\ndefault=%s\\n' \"$name\" >> /etc/wsl.conf
fi
echo \"user=$name\"
"
    );
    let said = guest
        .script(&script, |_| {})
        .with_context(|| format!("adding a user to {name}"))?;
    let user = said
        .lines()
        .find_map(|l| l.strip_prefix("user="))
        .context("there is no Linux user")?;
    set_guest_password(&guest, user, &account.password)?;
    // It reads who the usual user is when it starts.
    wsl.ask(&["--terminate", name])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offer_is_read_in_any_language() {
        let text = "Nachstehend finden Sie eine Liste.\nInstallieren Sie mit 'wsl.exe --install <Distro>'.\n\
                    NAME                            ANZEIGENAME\nUbuntu                          Ubuntu\n\
                    SUSE-Linux-Enterprise-15-SP7    SUSE Linux Enterprise 15 SP7\n";
        let all = table(text);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].0, "SUSE-Linux-Enterprise-15-SP7");
        assert_eq!(all[1].1, "SUSE Linux Enterprise 15 SP7");
        assert!(table("").is_empty());
    }

    #[test]
    fn apps_are_told_apart() {
        assert!(is_app_of("OracleLinux79.exe", "OracleLinux_7_9"));
        assert!(is_app_of(
            "SUSE-Linux-Enterprise-15-SP6.exe",
            "SUSE-Linux-Enterprise-15-SP6"
        ));
        assert!(!is_app_of("OracleLinux810.exe", "OracleLinux_8_1"));
        assert!(!is_app_of("ubuntu.exe", "Ubuntu-24.04"));
    }

    #[test]
    fn odd_names_are_refused() {
        assert!(["Ubuntu-24.04", "OracleLinux_9_5"].iter().all(|n| fine_name(n)));
        assert!(!["", "-d", "a b", "a;b", "$(id)", "a\"b"].iter().any(|n| fine_name(n)));
    }
}

//! The programs of other WSL distros. All distros run on one kernel and share
//! `/mnt/wsl`, where the desktop's sockets are, so programs of any of them can
//! open their windows here. They are started through Windows' wsl.exe.

use anyhow::{Context, Result, ensure};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

/// The program that runs another in a distro; see linux/in.sh.
pub const IN: &str = "/usr/lib/winarny/in";

/// As the launcher has it too. The names go into commands without quotes.
pub fn fine_name(name: &str) -> bool {
    let fine = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    !name.is_empty() && !name.starts_with('-') && name.chars().all(fine)
}

/// What a program says about itself, changed so that it is started in its
/// distro and can be told from the same one of another.
fn rewrite(entry: &str, distro: &str) -> String {
    let mut out = String::new();
    for line in entry.lines() {
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        let (key, value) = (key.trim_end(), value.trim_start());
        match key {
            // Both are about what is in this distro.
            "TryExec" | "DBusActivatable" => continue,
            "Exec" => out += &format!("Exec={IN} {distro} {value}"),
            "Path" => continue,
            _ if key == "Name" || key.starts_with("Name[") => out += &format!("{key}={value} ({distro})"),
            _ => out += line,
        }
        out.push('\n');
    }
    out
}

/// The files in what linux/programs.sh printed. The first of a name counts.
fn files(text: &str) -> Vec<(&str, &str)> {
    let mut all: Vec<(&str, &str)> = Vec::new();
    for part in format_parts(text) {
        let (name, entry) = part.split_once('\n').unwrap_or((part, ""));
        let name = name.trim();
        let plain = name.ends_with(".desktop") && !name.contains('/') && !name.starts_with('.');
        if plain && !all.iter().any(|(n, _)| *n == name) {
            all.push((name, entry));
        }
    }
    all
}
fn format_parts(text: &str) -> impl Iterator<Item = &str> {
    let text = text.strip_prefix("@file ").unwrap_or("");
    text.split("\n@file ").filter(|p| !p.is_empty())
}

/// Opens a terminal with the distro's shell. Its title would be the path of
/// wsl.exe otherwise.
pub fn shell(distro: &str) -> String {
    format!("foot -o locked-title=yes -T {distro} {IN} {distro}")
}

fn terminal(distro: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Terminal ({distro})\nExec={}\n\
         Icon=foot\nCategories=System;TerminalEmulator;\n",
        shell(distro)
    )
}

/// Starts a distro, puts its programs into the desktop's list, and keeps it
/// running: WSL stops one that has nothing to do, and each start takes the
/// graphics device from the desktop. `regain` is to get that back. Returns when
/// the distro has ended.
pub fn host(wsl: &str, distro: &str, runtime: &Path, regain: impl Fn()) -> Result<()> {
    let to = runtime.join("share/applications");
    fs::create_dir_all(&to)?;
    fs::write(to.join(format!("{distro}-terminal.desktop")), terminal(distro))?;
    // Its input stays open as long as this process lives.
    let mut child = Command::new(wsl)
        .args(["-d", distro, "-u", "root", "--exec", "/bin/sh"])
        .arg(runtime.join("guest/programs"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("starting wsl.exe")?;
    let _open = child.stdin.take();
    let mut from = BufReader::new(child.stdout.take().context("no output")?);
    let (mut text, mut line) = (String::new(), Vec::new());
    while from.read_until(b'\n', &mut line)? > 0 {
        match &*String::from_utf8_lossy(&line) {
            "@end\n" => {
                regain();
                let files = files(&text);
                for (name, entry) in &files {
                    fs::write(to.join(format!("{distro}-{name}")), rewrite(entry, distro))?;
                }
                println!("{distro}: {} programs", files.len());
                text.clear();
            }
            "@started\n" => regain(),
            other => text += other,
        }
        line.clear();
    }
    // What wsl.exe itself says has two bytes for each letter.
    ensure!(child.wait()?.success(), "{}", text.replace('\0', "").trim());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_started_in_their_distro() {
        let entry = "[Desktop Entry]\nName=Firefox\nName[de]=Feuerfuchs\nGenericName=Browser\nTryExec=firefox\n\
                     Exec=firefox --name \"a b\" %u\nDBusActivatable=true\n[Desktop Action new]\nName=New\nExec = firefox -n\n";
        assert_eq!(
            rewrite(entry, "Debian"),
            "[Desktop Entry]\nName=Firefox (Debian)\nName[de]=Feuerfuchs (Debian)\nGenericName=Browser\n\
             Exec=/usr/lib/winarny/in Debian firefox --name \"a b\" %u\n[Desktop Action new]\nName=New (Debian)\n\
             Exec=/usr/lib/winarny/in Debian firefox -n\n"
        );
    }

    #[test]
    fn files_are_told_apart() {
        let text =
            "@file a.desktop\nName=A\n\n@file ../b.desktop\nx\n@file a.desktop\nName=B\n@file c.desktop\nName=C\n";
        assert_eq!(files(text), [("a.desktop", "Name=A\n"), ("c.desktop", "Name=C\n")]);
        assert!(files("").is_empty() && files("sh: not found\n").is_empty());
    }

    #[test]
    fn odd_names_are_refused() {
        assert!(["Ubuntu-24.04", "OracleLinux_9_5"].iter().all(|n| fine_name(n)));
        assert!(!["", "-d", "a b", "a;b", "$(id)", "a/b"].iter().any(|n| fine_name(n)));
    }
}

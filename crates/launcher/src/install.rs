//! Anytux's place in Windows: a copy of the program where it can stay, its
//! entry in the Start menu, and the one under "Installed apps" that removes
//! all of it again. Only for the user, so Windows needs no permission.

use crate::wsl::{DISTRO, NO_CONSOLE, OLD_DISTRO, Wsl, explain};
use anyhow::{Context, Result, bail, ensure};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCWSTR, w};

/// What else the launcher writes, in its own folder.
const FILES: [&str; 3] = ["settings.txt", "log.txt", "licenses.txt"];

/// What Anytux was called before.
pub const OLD_NAME: &str = "Winarny";

struct Places {
    /// Where the copy of the program goes.
    program: PathBuf,
    shortcut: PathBuf,
    settings: PathBuf,
    key: HSTRING,
}

impl Places {
    fn new(name: &str) -> Result<Places> {
        let folder = |variable| {
            let path = std::env::var_os(variable).with_context(|| format!("Windows has no {variable}"))?;
            anyhow::Ok(PathBuf::from(path))
        };
        let local = folder("LOCALAPPDATA")?;
        Ok(Places {
            program: local.join("Programs").join(name).join(if name == OLD_NAME {
                "winarny.exe"
            } else {
                "anytux.exe"
            }),
            shortcut: folder("APPDATA")?
                .join(r"Microsoft\Windows\Start Menu\Programs")
                .join(format!("{name}.lnk")),
            settings: local.join(if name == OLD_NAME { "winarny" } else { "anytux" }),
            key: format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}").into(),
        })
    }
}

impl Places {
    /// Takes all away but the program. What isn't there needs no removing.
    fn clear(&self) {
        let _ = std::fs::remove_file(&self.shortcut);
        for file in FILES {
            let _ = std::fs::remove_file(self.settings.join(file));
        }
        let _ = std::fs::remove_dir(&self.settings); // only if empty
        // SAFETY: a plain call; the key's name lives across it.
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &self.key) };
    }

    /// A program can't delete itself while it runs, so this waits for the end.
    /// The path goes in a variable, which needs no quoting.
    fn delete_program_later(&self) -> Result<()> {
        if self.program.exists() {
            Command::new("cmd.exe")
                .raw_arg(r#"/d /c "ping -n 3 127.0.0.1 >nul & del "%PROGRAM%" "%PROGRAM%.old" & rmdir "%FOLDER%"""#)
                .env("PROGRAM", &self.program)
                .env("FOLDER", self.program.parent().context("no folder")?)
                .current_dir(std::env::temp_dir())
                .creation_flags(NO_CONSOLE)
                .spawn()
                .context("deleting the program")?;
        }
        Ok(())
    }
}

/// Takes over the settings from before Anytux had this name.
pub fn adopt_settings(folder: &Path) {
    let old = folder.with_file_name("winarny").join(FILES[0]);
    let new = folder.join(FILES[0]);
    if !new.exists() && old.exists() {
        // Not worth a message, as there are only a few switches in it.
        let _ = std::fs::create_dir_all(folder);
        let _ = std::fs::copy(old, new);
    }
}

/// Removes what was there under the old name, once there is something under
/// the new one. The program stays if it is the one that runs; the next start
/// comes from the new place, and then it goes too.
fn forget_old_name() -> Result<()> {
    let old = Places::new(OLD_NAME)?;
    old.clear();
    let _ = std::fs::remove_file(&old.program);
    let _ = std::fs::remove_file(old.program.with_extension("exe.old"));
    let _ = std::fs::remove_dir(old.program.parent().context("no folder")?); // only if empty
    Ok(())
}

/// Makes or renews both entries. The program that was opened last is the one
/// that stays.
pub fn add(name: &str) -> Result<()> {
    let to = Places::new(name)?;
    let folder = to.program.parent().context("no folder")?;
    std::fs::create_dir_all(folder)?;
    let own = std::env::current_exe()?;
    let same = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
    if !same(&own, &to.program) {
        // Never half a program, whatever happens in between.
        let new = to.program.with_extension("new");
        let done = std::fs::copy(&own, &new).and_then(|_| std::fs::rename(&new, &to.program));
        if done.is_err() {
            let _ = std::fs::remove_file(&new);
        }
        done?;
    }
    link(&to)?;
    let size = std::fs::metadata(&to.program)?.len().div_ceil(1024) as u32;
    let program = to.program.display();
    let entry = if name == "Anytux" {
        String::new()
    } else {
        format!(" --entry \"{name}\"")
    };
    for (what, value) in [
        (w!("DisplayName"), name.into()),
        (w!("DisplayVersion"), env!("CARGO_PKG_VERSION").into()),
        (w!("DisplayIcon"), format!("{program}")),
        (w!("InstallLocation"), format!("{}", folder.display())),
        (w!("UninstallString"), format!("\"{program}\" uninstall{entry}")),
    ] {
        let value = HSTRING::from(value);
        let bytes = (value.len() + 1) * 2;
        set(&to.key, what, REG_SZ, value.as_ptr().cast(), bytes)?;
    }
    for (what, value) in [(w!("EstimatedSize"), size), (w!("NoModify"), 1), (w!("NoRepair"), 1)] {
        set(&to.key, what, REG_DWORD, (&raw const value).cast(), 4)?;
    }
    if name == "Anytux" { forget_old_name() } else { Ok(()) }
}

fn set(key: &HSTRING, what: PCWSTR, kind: REG_VALUE_TYPE, value: *const std::ffi::c_void, bytes: usize) -> Result<()> {
    // SAFETY: the callers' values live across the call and are that long.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, what, kind.0, Some(value), bytes as u32) }.ok()?;
    Ok(())
}

fn link(to: &Places) -> Result<()> {
    std::fs::create_dir_all(to.shortcut.parent().context("no folder")?)?;
    // SAFETY: plain COM calls; the texts live across them.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(to.program.as_path()))?;
        link.SetDescription(w!("A Linux desktop in a window"))?;
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(to.shortcut.as_path()), true)?;
    }
    Ok(())
}

fn ask(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    // SAFETY: the texts live across the call.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            w!("Uninstall Anytux"),
            style | MB_SETFOREGROUND,
        )
    }
}

/// Asks, and removes what is wanted. Says itself how it went.
pub fn remove(wsl: &Wsl, name: &str) -> i32 {
    match try_remove(wsl, name) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(e) => {
            ask(&format!("{e:#}"), MB_ICONERROR);
            1
        }
    }
}

fn try_remove(wsl: &Wsl, name: &str) -> Result<bool> {
    let from = Places::new(name)?;
    for class in [
        w!("anytux-launcher"),
        w!("anytux"),
        w!("winarny-launcher"),
        w!("winarny"),
    ] {
        // SAFETY: looks for a window by its class.
        if unsafe { FindWindowW(class, None) }.is_ok() {
            bail!("Anytux is open. Close it and its desktop first, then uninstall it again.");
        }
    }
    // Only ever a distro of ours, whatever --distro says.
    let ours = [DISTRO, OLD_DISTRO].iter().any(|d| wsl.distro.eq_ignore_ascii_case(d)) && wsl.exe.exists();
    let linux = ours
        && crate::setup::distros(wsl)?
            .iter()
            .any(|d| d.eq_ignore_ascii_case(&wsl.distro));
    let delete = if linux {
        let text = format!(
            "Anytux will be removed. Do you also want to delete its Linux ({0})?\n\n\
             Yes: delete {0} too, with ALL files, programs and browser data in it. This can't be undone.\n\n\
             No: keep {0}. Installing Anytux again will use it.\n\n\
             WSL and your other Linux systems stay either way.",
            wsl.distro
        );
        match ask(&text, MB_YESNOCANCEL | MB_ICONWARNING | MB_DEFBUTTON2) {
            IDYES => true,
            IDNO => false,
            _ => return Ok(false),
        }
    } else {
        if ask("Anytux will be removed from this PC.", MB_OKCANCEL | MB_ICONQUESTION) != IDOK {
            return Ok(false);
        }
        false
    };
    if delete {
        // First, so that all is still there to try again if this fails.
        let out = wsl.ask(&["--unregister", &wsl.distro])?;
        ensure!(out.fine, "Linux could not be deleted: {}", explain(&out.text));
    }
    let mut all = vec![from];
    if name == "Anytux" {
        // An older version may just have replaced itself with this.
        all.push(Places::new(OLD_NAME)?);
    }
    all.iter().for_each(Places::clear);
    ask("Anytux was removed.", MB_ICONINFORMATION);
    all.iter().try_for_each(Places::delete_program_later)?;
    Ok(true)
}

//! The menu that chooses whose programs are in the desktop.

use super::*;
use crate::guests::Lists;

/// Which distros are wanted besides our own Arch, as the settings keep them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub distros: Vec<String>,
    /// The one that the terminal opens in; empty for Arch.
    pub terminal: String,
}

impl Choice {
    pub fn read(settings: &str) -> Choice {
        let value = |name: &str| settings.lines().find_map(|l| l.strip_prefix(name)).unwrap_or("").trim();
        let distros = value("distros=").split(',').filter(|d| crate::guests::fine_name(d));
        let mut choice = Choice {
            distros: distros.map(str::to_owned).collect(),
            terminal: value("terminal=").to_owned(),
        };
        choice.tidy();
        choice
    }

    fn tidy(&mut self) {
        if !self.distros.contains(&self.terminal) {
            self.terminal.clear();
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.distros.iter().any(|d| d.eq_ignore_ascii_case(name))
    }

    /// The first one that is added also gets the terminal, as whoever chooses a
    /// distro wants to work in it.
    pub fn add(&mut self, name: &str) {
        if !self.has(name) {
            self.distros.push(name.to_owned());
        }
        if self.distros.len() == 1 {
            self.terminal = name.to_owned();
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.distros.retain(|d| !d.eq_ignore_ascii_case(name));
        self.tidy();
    }

    pub fn describe(&self) -> String {
        match &self.distros[..] {
            [] => "Distros: Arch Linux".into(),
            [one] => format!("Distros: Arch Linux, {one}"),
            more => format!("Distros: Arch Linux and {} more", more.len()),
        }
    }
}

pub enum Pick {
    Remove(String),
    /// One that is installed.
    Add(String),
    Install(String),
    Terminal(String),
}

/// Shows the menu below the button. The launcher isn't borrowed meanwhile, as
/// its window goes on living.
pub fn ask(owner: HWND, button: HWND, choice: &Choice, lists: &Lists) -> Result<Option<Pick>> {
    let mut picks = Vec::new();
    // SAFETY: Win32 calls whose arguments live across them. Destroying the menu
    // destroys those in it.
    unsafe {
        let menu = CreatePopupMenu()?;
        let mut add = |menu: HMENU, text: &str, on: bool, pick: Option<Pick>| {
            let mut flags = if on { MF_CHECKED } else { MF_UNCHECKED };
            let id = pick.map_or(0, |pick| {
                picks.push(pick);
                picks.len()
            });
            if id == 0 {
                flags |= MF_GRAYED;
            }
            AppendMenuW(menu, flags, id, &HSTRING::from(text))
        };
        add(menu, "Arch Linux (runs the desktop)", true, None)?;
        // Also one that is gone, or it could never be taken out.
        let gone = choice.distros.iter().filter(|d| !lists.installed.contains(d));
        for name in lists.installed.iter().chain(gone) {
            let on = choice.has(name);
            let pick = if on { Pick::Remove } else { Pick::Add };
            add(menu, name, on, Some(pick(name.clone())))?;
        }
        let more = CreatePopupMenu()?;
        for (name, friendly) in &lists.offered {
            add(more, friendly, false, Some(Pick::Install(name.clone())))?;
        }
        if lists.offered.is_empty() {
            add(more, "Windows gives no list. Is there a connection?", false, None)?;
        }
        let terminal = CreatePopupMenu()?;
        for name in std::iter::once("").chain(choice.distros.iter().map(String::as_str)) {
            let text = if name.is_empty() { "Arch Linux" } else { name };
            add(
                terminal,
                text,
                choice.terminal == name,
                Some(Pick::Terminal(name.into())),
            )?;
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
        AppendMenuW(menu, MF_POPUP, more.0 as usize, w!("Install another"))?;
        AppendMenuW(menu, MF_POPUP, terminal.0 as usize, w!("Terminal opens in"))?;
        let mut area = RECT::default();
        GetWindowRect(button, &mut area)?;
        let flags = TPM_RETURNCMD | TPM_NONOTIFY;
        let id = TrackPopupMenu(menu, flags, area.left, area.bottom, None, owner, None).0 as usize;
        let _ = DestroyMenu(menu);
        Ok(id.checked_sub(1).map(|at| picks.swap_remove(at)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_survives_the_settings() {
        let choice = Choice::read("firefox=true\ndistros=Debian,Ubuntu-24.04\nterminal=Debian\n");
        assert_eq!(choice.distros, ["Debian", "Ubuntu-24.04"]);
        assert_eq!(choice.terminal, "Debian");
        assert_eq!(Choice::read("fullscreen=true\n"), Choice::default());
        assert_eq!(Choice::read("distros=a b,;\nterminal=x\n"), Choice::default());
    }

    #[test]
    fn the_terminal_follows_the_choice() {
        let mut choice = Choice::default();
        choice.add("Debian");
        choice.add("Ubuntu");
        choice.add("debian");
        assert_eq!((choice.distros.len(), &*choice.terminal), (2, "Debian"));
        choice.remove("Debian");
        assert_eq!((choice.distros.len(), &*choice.terminal), (1, ""));
    }
}

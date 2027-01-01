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

    /// Whose programs are in the desktop.
    pub fn describe(&self) -> String {
        match &self.distros[..] {
            [] => "Arch Linux".into(),
            [one] => format!("Arch Linux, {one}"),
            more => format!("Arch Linux and {} more", more.len()),
        }
    }
}

/// One of the things in the row to choose an OS from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tile {
    Arch,
    Distro(String),
    Add,
}

impl Tile {
    pub fn is_chosen(&self, choice: &Choice) -> bool {
        match self {
            Tile::Arch => choice.terminal.is_empty(),
            Tile::Distro(name) => choice.terminal == *name,
            Tile::Add => false,
        }
    }

    /// Whether its programs are in the desktop.
    pub fn is_there(&self, choice: &Choice) -> bool {
        !matches!(self, Tile::Distro(name) if !choice.has(name))
    }

    /// Its name, and its version for the line below.
    pub fn label(&self) -> (String, String) {
        let name = match self {
            Tile::Arch => return ("Arch Linux".into(), String::new()),
            Tile::Add => return ("Add".into(), String::new()),
            Tile::Distro(name) => name,
        };
        let digit = |at: usize| name[at + 1..].starts_with(|c: char| c.is_ascii_digit());
        let end = name.match_indices(['-', '_']).map(|(at, _)| at).find(|at| digit(*at));
        let (first, second) = name.split_at(end.unwrap_or(name.len()));
        let first = first.replace(['-', '_'], " ");
        let second = second.get(1..).unwrap_or("").replace('_', ".").replace('-', " ");
        let (start, rest) = first.split_at(first.len().min(1));
        (start.to_uppercase() + rest, second)
    }

    /// What a screen reader says.
    pub fn describe(&self, choice: &Choice) -> String {
        match self {
            Tile::Arch | Tile::Distro(_) => {
                let (first, second) = self.label();
                let chosen = if self.is_chosen(choice) { ", chosen" } else { "" };
                format!("{}{chosen}", format!("{first} {second}").trim())
            }
            Tile::Add => "Add another operating system".into(),
        }
    }

    /// The one that the distro itself uses, more or less.
    pub fn color(&self) -> COLORREF {
        let Tile::Distro(name) = self else {
            return color(0x1793d1);
        };
        let known = [
            ("ubuntu", 0xe95420),
            ("debian", 0xc70a4d),
            ("fedora", 0x3c6eb4),
            ("kali", 0x2b6cf0),
            ("opensuse", 0x5fa31f),
            ("suse", 0x0c8a4f),
            ("alma", 0x1b6fc2),
            ("oracle", 0xc74634),
            ("rocky", 0x10a870),
            ("nixos", 0x5277c3),
            ("arch", 0x1793d1),
            ("azure", 0x0078d4),
        ];
        let name = name.to_lowercase();
        color(known.iter().find(|k| name.starts_with(k.0)).map_or(0x7d7aff, |k| k.1))
    }
}

/// What to show in that many places: our own Arch, others, and a way to more.
/// The chosen one is always there.
pub fn tiles(choice: &Choice, lists: &Lists, places: usize) -> Vec<Tile> {
    let mut all = names(choice, lists);
    let room = places.saturating_sub(2);
    if let Some(at) = all.iter().position(|n| *n == choice.terminal).filter(|at| *at >= room) {
        all.swap(at, room.saturating_sub(1));
    }
    all.truncate(room);
    let others = all.into_iter().map(Tile::Distro);
    std::iter::once(Tile::Arch).chain(others).chain([Tile::Add]).collect()
}

/// The distros that are installed, and those that are chosen but gone, or they
/// could never be taken out.
fn names(choice: &Choice, lists: &Lists) -> Vec<String> {
    let gone = choice.distros.iter().filter(|d| !lists.installed.contains(d));
    lists.installed.iter().chain(gone).cloned().collect()
}

pub enum Pick {
    Remove(String),
    /// One that is installed.
    Add(String),
    /// Also one that is installed, to work in.
    Switch(String),
    Install(String),
}

/// A menu that gives what was picked in it.
struct Menu {
    menu: HMENU,
    picks: Vec<Pick>,
}

impl Menu {
    fn new() -> Result<Menu> {
        // SAFETY: a plain call.
        let menu = unsafe { CreatePopupMenu()? };
        Ok(Menu {
            menu,
            picks: Vec::new(),
        })
    }

    /// Without a pick it can't be chosen.
    fn add(&mut self, text: &str, on: bool, pick: Option<Pick>) -> Result<()> {
        let mut flags = if on { MF_CHECKED } else { MF_UNCHECKED };
        let mut id = 0;
        match pick {
            Some(pick) => {
                self.picks.push(pick);
                id = self.picks.len();
            }
            None => flags |= MF_GRAYED,
        }
        // SAFETY: our own menu; the text lives across the call.
        unsafe { AppendMenuW(self.menu, flags, id, &HSTRING::from(text))? };
        Ok(())
    }

    /// Shows it below the button. The launcher isn't borrowed meanwhile, as
    /// its window goes on living.
    fn show(mut self, owner: HWND, button: HWND) -> Result<Option<Pick>> {
        let mut area = RECT::default();
        // SAFETY: our own windows and menu.
        let id = unsafe {
            GetWindowRect(button, &mut area)?;
            let flags = TPM_RETURNCMD | TPM_NONOTIFY;
            TrackPopupMenu(self.menu, flags, area.left, area.bottom, None, owner, None).0 as usize
        };
        Ok(id.checked_sub(1).map(|at| self.picks.swap_remove(at)))
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        // SAFETY: nothing uses it after this.
        let _ = unsafe { DestroyMenu(self.menu) };
    }
}

/// Asks whose programs are to be in the desktop.
pub fn ask(owner: HWND, button: HWND, choice: &Choice, lists: &Lists) -> Result<Option<Pick>> {
    let mut menu = Menu::new()?;
    menu.add("Arch Linux (runs the desktop)", true, None)?;
    for name in names(choice, lists) {
        let on = choice.has(&name);
        let pick = if on { Pick::Remove } else { Pick::Add };
        menu.add(&name.clone(), on, Some(pick(name)))?;
    }
    menu.show(owner, button)
}

/// Asks for an OS that has no tile: one for which there was no room, or a new
/// one.
pub fn ask_more(owner: HWND, button: HWND, tiles: &[Tile], choice: &Choice, lists: &Lists) -> Result<Option<Pick>> {
    let mut menu = Menu::new()?;
    for name in names(choice, lists) {
        if !tiles.contains(&Tile::Distro(name.clone())) {
            menu.add(&name.clone(), false, Some(Pick::Switch(name)))?;
        }
    }
    if lists.offered.is_empty() {
        menu.add("Windows gives no list. Is there a connection?", false, None)?;
    } else {
        menu.add("Download and install", false, None)?;
    }
    for (name, friendly) in &lists.offered {
        menu.add(friendly, false, Some(Pick::Install(name.clone())))?;
    }
    menu.show(owner, button)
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

    #[test]
    fn the_chosen_one_has_a_tile() {
        let lists = Lists {
            installed: ["A", "B", "C", "D", "E"].map(str::to_owned).to_vec(),
            ..Lists::default()
        };
        let distro = |name: &str| Tile::Distro(name.into());
        let mut choice = Choice::default();
        let few = tiles(&choice, &Lists::default(), 5);
        assert_eq!(few, [Tile::Arch, Tile::Add]);
        let all = tiles(&choice, &lists, 5);
        assert_eq!(all, [Tile::Arch, distro("A"), distro("B"), distro("C"), Tile::Add]);
        choice.add("E");
        let all = tiles(&choice, &lists, 5);
        assert_eq!(all, [Tile::Arch, distro("A"), distro("B"), distro("E"), Tile::Add]);
        assert!(all[3].is_chosen(&choice) && !all[0].is_chosen(&choice) && !all[1].is_there(&choice));
    }

    #[test]
    fn names_are_split_for_people() {
        let label = |name: &str| Tile::Distro(name.into()).label();
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(label("Ubuntu-24.04"), pair("Ubuntu", "24.04"));
        assert_eq!(label("Debian"), pair("Debian", ""));
        assert_eq!(label("OracleLinux_9_5"), pair("OracleLinux", "9.5"));
        assert_eq!(
            label("SUSE-Linux-Enterprise-15-SP7"),
            pair("SUSE Linux Enterprise", "15 SP7")
        );
        assert_eq!(label("kali-linux"), pair("Kali linux", ""));
    }
}

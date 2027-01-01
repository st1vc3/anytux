//! Runs a Hyprland desktop without a monitor, and the agent in it, until
//! either ends or whoever started this is gone. `anytux.exe start` runs it:
//!   wsl -d anytux-arch -u root --exec /usr/lib/anytux/anytux-session
//! The input has the key on its first line, then options as name=value, then
//! an empty line. After that it only has to stay open.
//!
//! Hyprland needs a graphics device to allocate its pictures on. WSL has only
//! vgem, which has no outputs, and Hyprland's own headless mode doesn't accept
//! one. So it starts as a window of labwc, which does, and then makes itself a
//! headless monitor. labwc shows nothing.

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("anytux-session runs on Linux");
    std::process::exit(1);
}

#[cfg(target_os = "linux")]
mod guests;

#[cfg(target_os = "linux")]
fn main() {
    match linux::main() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("Error: {e:#}");
            std::process::exit(1);
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use crate::guests;
    use anyhow::{Context, Result, bail, ensure};
    use std::ffi::CString;
    use std::fs::{self, DirBuilder, File};
    use std::io::{BufRead, Read, Write};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, chown};
    use std::os::unix::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    const PORT: u16 = 47800;
    /// The desktop runs as this user, which setup made.
    const USER: u32 = 1000;
    /// All distros share the folder this is in, so that their programs reach the
    /// desktop's sockets. Only this user may look inside.
    const RUNTIME: &str = "/mnt/wsl/anytux";

    /// What this ends with if the desktop is to start again, as
    /// crates/launcher/src/start.rs has it too.
    const RESTART: i32 = 5;

    /// Set when it is time to leave.
    static LEAVE: AtomicBool = AtomicBool::new(false);
    extern "C" fn leave(_: libc::c_int) {
        LEAVE.store(true, Ordering::Relaxed);
    }

    pub fn main() -> Result<i32> {
        if std::env::args().nth(1).is_some_and(|a| a == "grant") {
            return grant().map(|()| 0);
        }
        // SAFETY: only asks.
        if unsafe { libc::getuid() } == 0 {
            Err(as_root()?)
        } else {
            desktop()
        }
    }

    fn output(program: &str, args: &[&str]) -> Result<String> {
        let out = Command::new(program)
            .args(args)
            .env("LC_ALL", "C.UTF-8") // some of it is read here
            .stdin(Stdio::null())
            .output();
        let out = out.with_context(|| format!("starting {program}"))?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        let why = String::from_utf8_lossy(&out.stderr);
        ensure!(out.status.success(), "{program} failed: {} {text}", why.trim());
        Ok(text)
    }

    /// The language that is set for the system.
    fn language(settings: &str) -> &str {
        let set = settings
            .lines()
            .filter_map(|l| l.trim().strip_prefix("LANG="))
            .next_back();
        set.map(|l| l.trim_matches(['"', '\'']))
            .filter(|l| !l.is_empty())
            .unwrap_or("C.UTF-8")
    }

    /// Every distro that starts resets the owner of this device to its own idea
    /// of the video group, so access is granted to the user, and each time.
    fn grant() -> Result<()> {
        for card in fs::read_dir("/sys/class/drm")?.flatten() {
            let file = card.file_name();
            let Some(file) = file
                .to_str()
                .filter(|f| f.starts_with("card") || f.starts_with("renderD"))
            else {
                continue;
            };
            if fs::canonicalize(card.path().join("device")).is_ok_and(|d| d.ends_with("vgem")) {
                output("setfacl", &["-m", &format!("u:{USER}:rw"), &format!("/dev/dri/{file}")])?;
            }
        }
        Ok(())
    }

    /// The same for the user, who has to come in again as root for it.
    fn regain(wsl: &str) {
        let own = std::env::var("WSL_DISTRO_NAME").unwrap_or_default();
        let this = "/usr/lib/anytux/anytux-session";
        if let Err(e) = output(wsl, &["-d", &own, "-u", "root", "--exec", this, "grant"]) {
            eprintln!("programs may be without the GPU: {e:#}");
        }
    }

    /// Does what needs root, then starts this again as the user. Returns only
    /// if that failed.
    fn as_root() -> Result<anyhow::Error> {
        let user = output("getent", &["passwd", &USER.to_string()]).context("there is no user for the desktop")?;
        let [name, _, _, group, _, home, ..] = user.split(':').collect::<Vec<_>>()[..] else {
            bail!("what the system says about the user makes no sense");
        };
        let group: u32 = group.parse()?;
        output("modprobe", &["vgem"]).context("loading the virtual graphics device")?;
        grant()?;
        let mut private = DirBuilder::new();
        private.mode(0o700);
        if private.create(RUNTIME).is_ok() {
            chown(RUNTIME, Some(USER), Some(group))?;
        }
        // Anyone may make a folder there, so one that is there already could be
        // a trap.
        let there = fs::symlink_metadata(RUNTIME).context("making a folder for the desktop")?;
        ensure!(
            there.is_dir() && there.uid() == USER && there.mode() & 0o077 == 0,
            "{RUNTIME} belongs to someone else"
        );
        // What earlier ones could not remove, as something was still open there.
        for old in fs::read_dir(RUNTIME)?.flatten() {
            let number = old.file_name().to_str().and_then(|n| n.parse::<u32>().ok());
            if number.is_some_and(|n| !Path::new(&format!("/proc/{n}")).exists()) {
                let _ = fs::remove_dir_all(old.path());
            }
        }
        let runtime = format!("{RUNTIME}/{}", std::process::id());
        let _ = fs::remove_dir_all(&runtime); // of an earlier one with this number
        private.create(&runtime).context("making a folder for the desktop")?;
        chown(&runtime, Some(USER), Some(group))?;
        let who = CString::new(name)?;
        // SAFETY: plain calls with addresses of locals. There are no other
        // threads, and nothing after this counts on being root.
        unsafe {
            // Sound breaks up under load unless it may go before other work.
            for (what, most) in [(libc::RLIMIT_RTPRIO, 88), (libc::RLIMIT_NICE, 31)] {
                let limit = libc::rlimit {
                    rlim_cur: most,
                    rlim_max: most,
                };
                libc::setrlimit(what, &limit);
            }
            let changed = libc::initgroups(who.as_ptr(), group) == 0
                && libc::setresgid(group, group, group) == 0
                && libc::setresuid(USER, USER, USER) == 0;
            ensure!(changed, "becoming the user {name}: {}", std::io::Error::last_os_error());
        }
        let failed = Command::new("dbus-run-session")
            .arg("--")
            .arg(std::env::current_exe()?)
            .current_dir(home)
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .envs([
                ("XDG_RUNTIME_DIR", &*runtime),
                ("HOME", home),
                ("USER", name),
                ("LOGNAME", name),
            ])
            // Without this, file managers offer the disks of all other distros,
            // and one that is used by two of them gets damaged.
            .env("GVFS_REMOTE_VOLUME_MONITOR_IGNORE", "1")
            .env(
                "LANG",
                language(&fs::read_to_string("/etc/locale.conf").unwrap_or_default()),
            )
            .exec();
        Ok(anyhow::Error::new(failed).context("starting dbus-run-session"))
    }

    struct Options {
        key: String,
        size: (u32, u32),
        fps: u32,
        bitrate: u32,
        layout: String,
        microphone: bool,
        /// Which GPU, by a part of its name.
        gpu: String,
        /// A command to run in the desktop.
        run: String,
        /// Other distros, whose programs are wanted too.
        distros: Vec<String>,
        /// The one that the terminal opens in; empty for this one.
        terminal: String,
        /// Where Windows has its wsl.exe.
        wsl: String,
    }

    fn read_options(mut from: impl BufRead) -> Result<Options> {
        let mut o = Options {
            key: String::new(),
            size: (1920, 1080),
            fps: 60,
            bitrate: 200,
            layout: "windows".into(),
            microphone: false,
            gpu: "NVIDIA".into(),
            run: String::new(),
            distros: Vec::new(),
            terminal: String::new(),
            wsl: String::new(),
        };
        from.read_line(&mut o.key)?;
        loop {
            let mut line = String::new();
            ensure!(from.read_line(&mut line)? > 0, "the options ended early");
            let line = line.trim_end_matches(['\r', '\n']);
            if line.is_empty() {
                return Ok(o);
            }
            let (name, value) = line.split_once('=').context("an option has no value")?;
            match name {
                "width" => o.size.0 = value.parse()?,
                "height" => o.size.1 = value.parse()?,
                "fps" => o.fps = value.parse()?,
                "bitrate" => o.bitrate = value.parse()?,
                "layout" => o.layout = value.into(),
                "microphone" => o.microphone = value == "true",
                "gpu" => o.gpu = value.into(),
                "run" => o.run = value.into(),
                "distro" | "terminal" if !guests::fine_name(value) => bail!("{value} is no name of a distro"),
                "distro" => o.distros.push(value.into()),
                "terminal" => o.terminal = value.into(),
                "wsl" => o.wsl = value.into(),
                _ => bail!("there is no option {name}"),
            }
        }
    }

    /// All that was started here. They are stopped with this, last one first.
    struct Session {
        runtime: PathBuf,
        logs: PathBuf,
        children: Vec<(&'static str, Child)>,
    }

    impl Drop for Session {
        fn drop(&mut self) {
            for (_, child) in self.children.iter().rev() {
                // SAFETY: a child that was not waited for, unless it ended by
                // itself just now, and then its number isn't used again yet.
                unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
            }
            let end = Instant::now() + Duration::from_secs(4);
            for (_, child) in &mut self.children {
                while Instant::now() < end && matches!(child.try_wait(), Ok(None)) {
                    std::thread::sleep(Duration::from_millis(20));
                }
                let _ = child.kill();
                let _ = child.wait();
            }
            let _ = fs::remove_dir_all(&self.runtime);
        }
    }

    impl Session {
        /// Starts a program that writes to a log of its own.
        fn start(&mut self, name: &'static str, command: &mut Command) -> Result<()> {
            let log = File::create(self.logs.join(format!("{name}.log")))?;
            command.stdout(log.try_clone()?).stderr(log);
            self.start_heard(name, command)
        }

        fn start_heard(&mut self, name: &'static str, command: &mut Command) -> Result<()> {
            // SAFETY: only one call, which may be made there. This thread
            // lives as long as the process, which it is about.
            unsafe {
                command.pre_exec(|| {
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                    Ok(())
                });
            }
            let child = command.stdin(Stdio::null()).spawn();
            self.children
                .push((name, child.with_context(|| format!("starting {name}"))?));
            Ok(())
        }

        /// Waits until something is there, unless a program that was started
        /// here has ended by then.
        fn wait(&mut self, seconds: u64, what: &str, there: impl Fn() -> bool) -> Result<()> {
            let end = Instant::now() + Duration::from_secs(seconds);
            while !there() {
                ensure!(!LEAVE.load(Ordering::Relaxed), "stopped while starting");
                ensure!(Instant::now() < end, "gave up waiting for {what}");
                if let Some((name, how)) = self.ended() {
                    bail!("{name} failed ({how}); see {}/{name}.log", self.logs.display());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(())
        }

        fn ended(&mut self) -> Option<(&'static str, std::process::ExitStatus)> {
            let optional = |name| ["pipewire", "wireplumber", "pipewire-pulse", "video", "run"].contains(&name);
            self.children
                .iter_mut()
                .filter(|(name, _)| !optional(name))
                .find_map(|(name, c)| Some((*name, c.try_wait().ok()??)))
        }

        /// WSL has no sound card. This makes a pretend one, which the agent
        /// records.
        fn start_sound(&mut self, microphone: bool) -> Result<()> {
            let dir = self.runtime.clone();
            self.start("pipewire", &mut Command::new("pipewire"))?;
            self.wait(5, "pipewire", || dir.join("pipewire-0").exists())?;
            self.start("wireplumber", &mut Command::new("wireplumber"))?;
            self.start("pipewire-pulse", &mut Command::new("pipewire-pulse"))?;
            self.wait(5, "pipewire-pulse", || dir.join("pulse/native").exists())?;
            // The services find each other in their own time, and refuse some
            // things until then.
            let pactl = |args: &[&str]| {
                let end = Instant::now() + Duration::from_secs(3);
                loop {
                    let done = output("pactl", args);
                    if done.is_ok() || Instant::now() > end {
                        return done;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            };
            pactl(&[
                "load-module",
                "module-null-sink",
                "sink_name=anytux",
                "rate=48000",
                "channels=2",
                "sink_properties=device.description=Windows",
            ])?;
            pactl(&["set-default-sink", "anytux"])?;
            if microphone {
                pactl(&[
                    "load-module",
                    "module-pipe-source",
                    "source_name=anytux-mic",
                    &format!("file={}", dir.join("anytux-mic").display()),
                    "format=s16le",
                    "rate=48000",
                    "channels=1",
                    "source_properties='device.description=\"Windows microphone\"'",
                ])?;
                pactl(&["set-default-source", "anytux-mic"])?;
            }
            Ok(())
        }
    }

    /// Where Windows can reach this.
    fn address() -> Result<String> {
        // Without the usual network of its own, WSL shares Windows' addresses.
        let shared = output("wslinfo", &["--networking-mode"]).is_ok_and(|mode| mode != "nat");
        if shared {
            return Ok(format!("127.0.0.1:{PORT}"));
        }
        let all = output("ip", &["-4", "-o", "addr", "show", "eth0"])?;
        let mut words = all.split_whitespace().skip_while(|w| *w != "inet");
        let ip = words.nth(1).and_then(|a| a.split('/').next());
        Ok(format!("{}:{PORT}", ip.context("WSL has no network")?))
    }

    /// Puts what other distros need into the folder that they share.
    fn invite(here: &Path, runtime: &Path) -> Result<()> {
        let guest = runtime.join("guest");
        fs::create_dir_all(&guest)?;
        for file in ["enter", "programs", "for-programs.so", "anytux_drv_video.so"] {
            fs::copy(here.join(file), guest.join(file)).with_context(|| format!("copying {file}"))?;
        }
        Ok(())
    }

    /// Lets Thunar's "Open Terminal Here" open the desktop's terminal. As it
    /// comes, it only finds that of Xfce. Leaves alone what the user changed.
    fn give_files_a_terminal(home: &Path) -> Result<()> {
        let own = home.join(".config/Thunar/uca.xml");
        let from = if own.exists() {
            &*own
        } else {
            Path::new("/etc/xdg/Thunar/uca.xml")
        };
        let Ok(old) = fs::read_to_string(from) else {
            return Ok(()); // no Thunar
        };
        let new = old.replace(
            "exo-open --working-directory %f --launch TerminalEmulator",
            "foot --working-directory %f",
        );
        if new != old {
            fs::create_dir_all(own.parent().context("no folder")?)?;
            fs::write(&own, new).context("writing its settings")?;
        }
        Ok(())
    }

    fn desktop() -> Result<i32> {
        for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            // SAFETY: the handler only sets a flag.
            unsafe { libc::signal(signal, leave as *const () as libc::sighandler_t) };
        }
        let mut input = std::io::BufReader::new(std::io::stdin());
        let o = read_options(&mut input)?;
        std::thread::spawn(move || {
            // Ends when the Windows side has gone, however that happened.
            let _ = std::io::copy(&mut input.by_ref(), &mut std::io::sink());
            LEAVE.store(true, Ordering::Relaxed);
        });

        let here = std::env::current_exe()?;
        let here = here.parent().context("no folder")?.to_owned();
        let home = PathBuf::from(std::env::var_os("HOME").context("no home folder")?);
        let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").context("no runtime folder")?);
        ensure!(
            runtime.as_os_str().as_bytes().starts_with(RUNTIME.as_bytes()),
            "start this as root"
        );
        // From before Anytux had this name.
        for folder in [".config", ".local/share"] {
            let (old, new) = (home.join(folder).join("winarny"), home.join(folder).join("anytux"));
            if old.exists()
                && !new.exists()
                && let Err(e) = fs::rename(&old, &new)
            {
                eprintln!("{} keeps its old name: {e}", old.display());
            }
        }
        let logs = home.join(".local/share/anytux/logs");
        fs::create_dir_all(&logs)?;
        fs::create_dir_all(home.join(".cache/hyprland"))?; // for Hyprland's crash reports
        if let Err(e) = give_files_a_terminal(&home) {
            eprintln!("the file manager gets no terminal: {e:#}");
        }
        let for_programs = here.join("for-programs.so");
        let pulse = format!("unix:{}", runtime.join("pulse/native").display());
        let mode = format!("{}x{}@{}", o.size.0, o.size.1, o.fps);
        let mut wsl = String::new();
        if !o.distros.is_empty() {
            invite(&here, &runtime)?;
            wsl = output("wslpath", &["-u", &o.wsl]).context("finding wsl.exe")?;
        }
        fs::write(runtime.join("os"), &o.terminal)?; // for linux/os.sh, which may change it
        let terminal = format!("{} terminal", here.join("os").display());
        let data = std::env::var("XDG_DATA_DIRS").unwrap_or("/usr/local/share:/usr/share".into());
        let data = format!("{}:{data}", runtime.join("share").display());
        // SAFETY: the other thread only reads its input.
        unsafe {
            for name in ["WAYLAND_DISPLAY", "DISPLAY"] {
                std::env::remove_var(name);
            }
            for (name, value) in [
                ("XDG_CURRENT_DESKTOP", "Hyprland"),
                ("LD_LIBRARY_PATH", "/usr/lib/wsl/lib"),
                ("GALLIUM_DRIVER", "d3d12"),
                ("LIBVA_DRIVER_NAME", "d3d12"),
                ("MESA_D3D12_DEFAULT_ADAPTER_NAME", &o.gpu),
                ("PULSE_SERVER", &pulse),                 // in place of WSL's own sound
                ("XDG_DATA_DIRS", &data),                 // with the programs of other distros
                ("ANYTUX_WSL", &wsl),                     // for linux/in.sh
                ("ANYTUX_DISTROS", &o.distros.join(" ")), // for linux/os.sh
                ("ANYTUX_TERMINAL", &terminal),
                ("ANYTUX_SESSION", &std::process::id().to_string()), // for linux/power.sh
                ("ANYTUX_MODE", &mode),                              // for hyprland.lua, as is the next
                ("ANYTUX_PRELOAD", for_programs.to_str().context("an odd folder")?),
            ] {
                std::env::set_var(name, value);
            }
        }

        let mut s = Session {
            runtime: runtime.clone(),
            logs,
            children: Vec::new(),
        };
        let key_file = runtime.join("key");
        File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&key_file)?
            .write_all(o.key.as_bytes())?;
        if let Err(e) = s.start_sound(o.microphone) {
            eprintln!("no sound: {e:#}");
        }
        // Firefox has this decode video for it.
        s.start("video", &mut Command::new(here.join("anytux-video")))?;
        s.start(
            "labwc",
            Command::new("labwc").args(["-C", "/nonexistent"]).envs([
                ("WLR_BACKENDS", "headless"),
                ("WLR_LIBINPUT_NO_DEVICES", "1"),
                ("WLR_RENDERER", "gles2"),
                ("WLR_RENDER_DRM_DEVICE", "/dev/dri/renderD128"),
            ]),
        )?;
        s.wait(10, "labwc", || runtime.join("wayland-0").exists())?;
        s.start(
            "hyprland",
            Command::new("Hyprland")
                .arg("--config")
                .arg(here.join("hyprland.lua"))
                .env("WAYLAND_DISPLAY", "wayland-0")
                .env("LD_PRELOAD", here.join("for-hyprland.so")),
        )?;
        s.wait(10, "Hyprland", || runtime.join("wayland-1").exists())?;
        let instance = || Some(fs::read_dir(runtime.join("hypr")).ok()?.next()?.ok()?.file_name());
        s.wait(5, "Hyprland's folder", || instance().is_some())?;
        // SAFETY: as above.
        unsafe {
            std::env::set_var("HYPRLAND_INSTANCE_SIGNATURE", instance().unwrap_or_default());
            std::env::set_var("WAYLAND_DISPLAY", "wayland-1");
        }
        // Its display socket is there before it listens for commands.
        s.wait(10, "Hyprland's answer", || output("hyprctl", &["version"]).is_ok())?;
        output("hyprctl", &["output", "create", "headless", "anytux"])?;
        output(
            "hyprctl",
            &["eval", "hl.monitor({ output = \"WAYLAND-1\", disabled = true })"],
        )?;
        println!(
            "desktop ready: WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR={}",
            runtime.display()
        );
        // Not waited for, as they may take some seconds to start.
        for distro in o.distros.clone() {
            let (wsl, to) = (wsl.clone(), runtime.clone());
            std::thread::spawn(move || {
                if let Err(e) = guests::host(&wsl, &distro, &to, || regain(&wsl)) {
                    eprintln!("{distro} can't be used: {e:#}");
                }
            });
        }
        if !o.run.is_empty() {
            s.start(
                "run",
                Command::new("sh").args(["-c", &o.run]).env("LD_PRELOAD", &for_programs),
            )?;
        }
        let mut agent = Command::new(here.join("anytux-agent"));
        agent.env("LC_ALL", "C.UTF-8"); // it reads what pactl says
        agent.args(["--desktop", "--once", "--listen", &address()?, "--layout", &o.layout]);
        agent.args(["--fps", &o.fps.to_string(), "--bitrate", &o.bitrate.to_string()]);
        agent.arg("--key-file").arg(&key_file);
        if o.microphone {
            agent.arg("--microphone");
        }
        s.start_heard("agent", &mut agent)?;
        while !LEAVE.load(Ordering::Relaxed) {
            if let Some((name, how)) = s.ended() {
                if !how.success() {
                    eprintln!("Error: {name} failed ({how})");
                }
                return Ok(i32::from(!how.success()));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        // From linux/power.sh. Read before the folder is removed.
        Ok(if runtime.join("restart").exists() { RESTART } else { 0 })
    }

    #[cfg(test)]
    mod tests {
        use super::read_options;

        #[test]
        fn the_language_is_found() {
            assert_eq!(super::language("LC_TIME=x\nLANG=\"de_AT.UTF-8\"\n"), "de_AT.UTF-8");
            assert_eq!(super::language("LANG=\n"), "C.UTF-8");
            assert_eq!(super::language(""), "C.UTF-8");
        }

        #[test]
        fn options_are_read() {
            let o = read_options(&b"abc\nwidth=3840\r\nrun=sh -c 'a=1; b'\nmicrophone=true\n\nleft alone"[..]).unwrap();
            assert_eq!(o.key.trim(), "abc");
            assert_eq!((o.size, o.fps, o.microphone), ((3840, 1080), 60, true));
            assert_eq!(o.run, "sh -c 'a=1; b'");
            assert!(read_options(&b"abc\nwidth=1\n"[..]).is_err());
            assert!(read_options(&b"abc\ncolour=red\n\n"[..]).is_err());
            let o = read_options(&b"abc\ndistro=Ubuntu-24.04\ndistro=Debian\nterminal=Debian\n\n"[..]).unwrap();
            assert_eq!((o.distros.len(), &*o.terminal), (2, "Debian"));
            assert!(read_options(&b"abc\ndistro=a;b\n\n"[..]).is_err());
        }
    }
}

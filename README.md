# Anytux

*Called Winarny until 0.1.5.*

A real Linux desktop (Arch Linux with Hyprland) in a window on Windows, at up
to 4K and 240 Hz. Linux runs in WSL 2 and draws on the GPU. Its picture is
encoded there, sent over an encrypted local connection and decoded by the
Windows program. Programs of [any other WSL distro](#other-distros) can be in it too.

> **Tested on one PC so far**, the one it's made on, and not yet on one without WSL. If
> something goes wrong, please
> [open an issue](https://github.com/st1vc3/anytux/issues).

**[Download anytux.exe](https://github.com/st1vc3/anytux/releases/latest/download/anytux.exe)**
(the [latest release](https://github.com/st1vc3/anytux/releases/latest), for Windows 11 with an NVIDIA graphics card)

Windows may warn you when you open it, because the program isn't signed. If you
downloaded it from here and want to run it, choose **More info** and then **Run anyway**.

![The Linux desktop with Firefox, a terminal and the file manager](docs/desktop.png)

A video plays in Firefox while more windows open. This recording shows 15 pictures a
second; the desktop itself ran at 60 here, and can do up to 240.

![A video playing in Firefox while a terminal, the file manager and the program starter open](docs/demo.webp)

## Use

<img src="docs/launcher.png" width="460" alt="The launcher, with its Start desktop button">

Open `anytux.exe` and press **Start desktop**. If WSL, Arch or programs in it
are missing, the button says **Install** and the window lists what it will do.
A first installation asks for a Linux user name and a password, and downloads
about 500 MB. It takes the fastest of Arch's servers, after trying each for a few
seconds, and the button shows how far it is.

**Update Linux** brings Arch and everything in it, such as Firefox, up to date.
Nothing does that by itself, so press it now and then, with the desktop closed. An
update can't be undone with a button. If something no longer works after one, the
packages from before may still be in `/var/cache/pacman/pkg`, and `pacman -U`
installs them again.

**A newer Anytux:** the launcher asks GitHub for one each time it opens, and then shows
a button that downloads it, compares its checksum with the one on GitHub, replaces the
program and opens it again. Without a connection it just doesn't ask. To turn this off,
change `updates=true` to `updates=false` in `%LOCALAPPDATA%\anytux\settings.txt`, or
write that line into a new file there.

Needs an NVIDIA graphics card with a current driver, and Windows 11.

| Keys | |
|---|---|
| Win+Shift+Q | Close the desktop **and everything open in it**, without asking |
| Ctrl+Alt+Home | Back to Windows; the desktop keeps running |
| Win+Q, Win+Enter | Terminal |
| Win+Space, Win+R | Start a program |
| Win+O | Switch the OS that terminals open in |
| Win+E | Files (Thunar) |
| Win+C | Close a window |
| Win+V | Let a window float, or put it back |
| Win+arrows | Go to another window |
| Win+1 … 0 | Go to a workspace; with Shift, move the window there |

- **Status bar:** click the OS at its left to switch to another, or a workspace's number
  to go there. It lists those that have windows, and the one you are on.
- **Power button**, at the right of the bar: restarts the desktop or shuts it down, **with
  everything open in it** and without asking. Windows goes on.
- **Wallpaper:** put a picture at `~/.config/anytux/wallpaper.jpg` in Linux, or `.png`. It
  fills the screen from the desktop's next start. Without one it's Anytux's.
- **Held keys** repeat as set in Windows, not in Hyprland, whose `repeat_rate`
  is 0 on purpose: over remote control a key's release can come late or never,
  and Linux would go on repeating it. Shortcuts with the Windows key happen once,
  however long they are held.
- **Ctrl+scroll** zooms one step for each notch of the wheel. The small movements
  of a trackpad or fine wheel are collected until they make a notch. Without
  Ctrl they scroll as they come.
- **Keyboard layout:** that of Windows. The desktop gets every key, so switch in the
  taskbar, or with the Windows keys after Ctrl+Alt+Home, and Linux follows. A
  layout that Linux doesn't have becomes the usual one of its language. To choose
  one yourself, use Linux' name for it: `.\run-desktop.ps1 -Fullscreen -Layout de`.
- **Clipboard:** text, images and files, both ways, while the desktop is in
  front.
- **Sound:** Linux plays through Windows.
- **Microphone:** open only while a Linux program records. The launcher has a
  switch; while it is on, any Linux program may record.
- **Firefox** decodes video on the GPU with its sandbox on.
- **Language:** that of Windows. To choose another, add it to `/etc/locale.gen`, run
  `locale-gen` and name it in `/etc/locale.conf`.
- **Also installed:** the Thunar file manager, `git`, `fastfetch`, `wl-clipboard` to
  copy and paste in the terminal (`wl-copy`, `wl-paste`), and the Nerd Fonts symbols,
  which the status bar needs for its icons.

Your own Hyprland settings go in `~/.config/anytux/hyprland.lua` in Linux, and those
for the status bar and the starter, which replace Anytux's, in `~/.config/waybar` and
`~/.config/fuzzel/fuzzel.ini`. The
launcher keeps its settings and log in `%LOCALAPPDATA%\anytux`, and the desktop
keeps logs in `~/.local/share/anytux/logs`.

### Other distros

Under **Operating system** in the launcher, click the one to work in: Arch Linux or a
distro you have in WSL. Terminals (Win+Q) then open in it, and its programs are in the
desktop too. **Add** has all that `wsl --list --online` offers, and installs the one you
choose, which needs a user name and a password of its own. **Programs from** chooses whose
programs are there besides, from any number of distros. All this counts from the desktop's
next start. While it runs, Win+O switches between the distros that are in it, until you
close it.

- The programs are in the starter (Win+Space) with the distro's name behind theirs, and
  so is a terminal for each distro. What you start in such a terminal also opens in the
  desktop.
- Arch Linux is always installed and runs the desktop itself, as most distros have no
  Hyprland, or one that is too old. **Update Linux** and **Account** are only for this Arch.
- A distro you had before isn't changed. It needs a user with the number 1000, which
  the first one has. All chosen distros' users with that number can reach the desktop.
- Programs draw on the GPU if the distro's Mesa has the `d3d12` driver, and on the
  processor otherwise. Firefox decodes video on the GPU only in Arch.
- The chosen distros run as long as the desktop does. Starting yet another one meanwhile
  takes the GPU from programs that are opened after that, until the desktop's next start.
- While the desktop runs, a chosen distro's own time service is off: all distros share one
  clock, which WSL keeps at Windows' time. If Windows' clock is a second or more wrong,
  sound can still be distorted for up to a minute after such a distro starts. Setting
  Windows' clock right avoids that.
- Files copied in another distro's file manager can't be pasted in Windows. Text and
  images can.
- Taking a distro out of **Programs from**, or uninstalling Anytux, doesn't delete it.
  `wsl --unregister <name>` does, **with all files in it**.

Tried with a window from every distro that WSL offered in December 2026, 25 of them at
once: AlmaLinux, Arch, Azure Linux, Debian, eLxr, Fedora, Kali, openSUSE, Oracle Linux
(from 7.9), Rocky Linux Plus, SUSE Linux Enterprise and Ubuntu. Small ones may lack
fonts or graphics libraries that a program needs; install those with the distro's own
package manager.

### Linux user and password

Linux asks for the password when you use `sudo`, for example to install a program:
`sudo pacman -S gimp`. The desktop itself starts without it. **Account** in the
launcher sets a new password, also if you forgot the old one, or if your Linux
is from before Anytux asked for one. It doesn't change the user's name.

Anytux doesn't keep the password. It doesn't protect Linux from others who use your
Windows account, as `wsl -u root` needs no password.

### Start menu and uninstalling

Pressing **Install** or **Start desktop** also puts Anytux in the Start menu, for
your Windows user only. The entry opens a copy in `%LOCALAPPDATA%\Programs\Anytux`,
so the downloaded file can go. If you open a newer `anytux.exe` from elsewhere and press
the button there, it replaces the copy.

To remove it, choose **Uninstall** under *Settings > Apps > Installed apps*, or run
`.\anytux.exe uninstall`. It asks whether to delete `anytux-arch` too, **with all
files in it**, or to keep it for a later installation. WSL and other distros stay.
So do copies of `anytux.exe` elsewhere, and shortcuts made by hand.

### Processor and memory

Linux can use all processor cores, shared with Windows, and up to about half of
the memory. These are WSL's defaults. To change them, create `.wslconfig` in your
Windows user folder, for example:

```ini
[wsl2]
processors=12
memory=40GB
```

It counts for all WSL distros together, and from the next start of WSL.
`wsl --shutdown` stops it, and closes everything open in every distro.

### If you had Winarny

Winarny updates itself to Anytux like to any newer version. Your settings, your Linux and
all in it stay; its distro keeps the name `winarny-arch`, so use that wherever this file
says `anytux-arch`. In Linux, `~/.config/winarny` becomes `~/.config/anytux`, and
`~/.local/share/winarny` becomes `~/.local/share/anytux`. The old entries in Windows go
once you press the button in Anytux.

### From a console

```powershell
.\anytux.exe check                              # what is missing
.\anytux.exe setup                              # install it, without a password for sudo
.\anytux.exe update                             # update all of Linux
.\anytux.exe distros                            # other distros there are to add
.\anytux.exe start --with Debian --terminal Debian | Out-Host   # with its programs
.\anytux.exe upgrade | Out-Host                 # replace anytux.exe with the newest one
.\run-desktop.ps1 -Fullscreen -Run "firefox"    # start, and wait for the end
```

`run-desktop.ps1` only passes its options to `anytux.exe start`, and exists
because PowerShell doesn't wait for a program without a console.

`.\anytux.exe licenses` prints the licenses of all that is in the program; the
**Licenses** button shows them too.

## Limits

- Not tested: turning on or updating WSL on a PC that needs it, copy-protected
  streaming, voice calls.
- Images on the clipboard can have up to 24 MB as PNG and 50 megapixels.
- Broken video data can still crash the decoder now and then, inside Mesa.
  Firefox then goes on with the CPU.

## To do: less delay

It takes 17 to 19 ms from Linux drawing a picture to it being on the screen.
Measured on 2026-12-24 with 0.1.5, in 4K at 240 Hz on an RTX 4070 Ti (medians):

| Step | Time | Name in the output |
|---|---|---|
| Drawn until encoded | 9 ms | `encode` |
| To Windows | 0.2 ms | `send` |
| Handing it to the decoder | 0.3 ms | `decode call` |
| Finishing it and waiting for the screen | 6 to 9 ms | `decoded to on screen` |

To measure it again, with nothing else open. The mouse moves by itself:

```powershell
.\run-desktop.ps1 -Fullscreen -NoMicrophone -Seconds 14 -Run 'foot' -HostOptions '--demo','pause','--ahead','2'
```

Compare `TOTAL drawn to on screen`, and also `time between shown frames` and
`decoded but replaced`, which show whether it got less smooth.

What to try, in this order:

1. **Encoding** (`crates/agent/src/nvenc.rs`). First find out how much of the 9 ms
   is encoding, and how much is copying and waiting: a new picture comes every
   4.2 ms, so several overlap. Then set `splitEncodeMode`, which lets two encoder
   units share a picture. We don't set it yet; the driver may do so by itself.
2. **Waiting for the screen** (`crates/host/src/screen.rs`). `--ahead 1` instead of 2
   saved 2 to 3 ms, but skipped about 60 of 2,400 pictures instead of 10. It could
   become a "low delay" switch in the launcher.
3. **Not waiting for the refresh**, by presenting with tearing allowed. Only as a
   choice, as the picture can then show breaks in fast movement.

A guess at what is possible: 12 to 14 ms. After a change, also run `check.sh` and the
YouTube test (`.\bin\browser-test.ps1 youtube -Seconds 60`), for smooth video and GPU
decoding.

## Security

- Every start makes a new random 256-bit key. Both sides need it, and all that
  is sent is encrypted (Noise protocol, `snow`).
- The video decoder is a process of its own that can't read your files, use the
  network or start programs.
- None of this protects against malware that already runs as you.

## Parts

| Folder | |
|---|---|
| `crates/launcher` | `anytux.exe`: the window, setup and start |
| `crates/host` | The window that shows the desktop, input, sound, clipboard |
| `crates/proto` | The messages between both sides, and their encryption |
| `crates/session` | Starts and stops all that the desktop needs in Linux |
| `crates/agent` | Captures, encodes and sends the desktop |
| `crates/video` | The locked-in video decoder |
| `crates/driver` | The VA-API driver that passes Firefox's video to it |
| `crates/for-hyprland`, `crates/for-programs` | Loaded into Hyprland and its programs so that they use WSL's GPU |
| `crates/sys` | Definitions generated from C headers |
| `linux` | Settings for Hyprland and the status bar, what starts programs of other distros, and the video tests |
| `bin` | Tests of the running desktop |
| `docs` | The pictures and the recording in this file |

## Build

Everything is built in the `anytux-arch` distro, the Windows program too:

```powershell
wsl -d anytux-arch sh ./check.sh
```

That builds, tests, lints and puts a new `anytux.exe` here, with the Linux
programs inside. It needs these packages, and a Rust toolchain with the
`x86_64-pc-windows-gnu` target; `env.sh` says where that is kept:

    base-devel rustup mingw-w64-gcc ffnvcodec-headers mesa libva libdrm libxkbcommon wayland

GitHub runs the same `check.sh` on every push and pull request, in an Arch Linux
container, and then fails if it changed any code, which means the code wasn't formatted.

More tests, for a machine with the GPU:

```powershell
wsl -d anytux-arch bash linux/video/test.sh      # compares with CPU decoding
wsl -d anytux-arch bash linux/video/attack.sh    # tries to break the decoder
.\bin\launcher-test.ps1
.\bin\upgrade-test.ps1                          # a newer Anytux, from a made-up server
.\bin\rename-test.ps1 -Old winarny.exe         # from a Winarny, such as 0.1.5, to this
.\bin\install-test.ps1                           # Start menu and uninstalling, with a made-up user
wsl -d anytux-arch bash bin/clips.sh             # the clips for the next tests, once
.\bin\browser-test.ps1 'support,v1080' -Seconds 36
```

The first two need the `vgem` module, which starting the desktop loads.

Streaming in Firefox, in pieces as YouTube does, with five jumps and five changes
between 4K, 1080p and 720p. The second line plays 4K for four minutes instead:

```powershell
.\bin\browser-test.ps1 mse -Seconds 82
.\bin\browser-test.ps1 mse -Seconds 262 -Env 'MSE_STEPS=0 MSE_SECONDS=240'
```

Under `decoders`, `IsHardwareAccelerated=true` means the GPU. YouTube itself
(part `youtube`) stops sending video to an automated browser after about a
minute, or after a jump, so longer tests there have to be done by hand.

## License

MIT, see [LICENSE](LICENSE). `anytux.exe` also contains libraries of others, all
under licenses that allow passing it on together with their notices. Those are in
[THIRD-PARTY.txt](THIRD-PARTY.txt) and in the program itself, so `anytux.exe`
can be shared as a single file. `check.sh` collects them anew, and stops if a
library has a license that nobody has looked at yet.

The wallpaper, `linux/wallpaper.jpg`, is Anytux's own, drawn by `linux/wallpaper.rs`.

The definitions in `crates/sys` are made from headers of
others, whose notices are in [crates/sys/NOTICES.txt](crates/sys/NOTICES.txt).

<div align="center">

<img src="assets/icons/scalable/apps/io.github.nebugodanesser.StatusBar.svg" width="112" alt="StatusBar icon">

# StatusBar

**CPU, memory and disk usage, always in sight in the Linux tray.**

StatusBar puts three compact gauge icons in the system tray: CPU load, memory
use and root disk fullness. Each gauge fills up, changes colour from green to
red as the load grows, and carries a percentage label. Click an icon for live
readings, the other local disks and Quit. No windows, no settings, and it starts
automatically with the package install and after every login.

[![Rust](https://img.shields.io/badge/Rust-1.85%2B-b7410e?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Linux](https://img.shields.io/badge/Linux-tray-2b2b2b?logo=linux&logoColor=white)](#requirements)
[![StatusNotifierItem](https://img.shields.io/badge/StatusNotifierItem-D--Bus-4a86cf)](#how-it-works)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

</div>

<p align="center">
  <img src="screenshots/tray.png" width="720" alt="StatusBar CPU, memory and disk gauges with percentage labels in the GNOME top bar">
</p>
<p align="center"><sub>Live tray on Ubuntu 22.04 with GNOME 42 — CPU, memory and disk gauges.</sub></p>

<p align="center">
  <img src="screenshots/menu.png" width="268" alt="StatusBar menu with live CPU, memory and root disk readings and Quit">
</p>
<p align="center"><sub>The menu opened from any gauge.</sub></p>

## Features

- **Three gauges at a glance** — CPU load, memory use and root disk fullness as
  compact icons with a fill level and a percentage label next to each icon.
- **Colour that warns early** — green below 70 %, amber from 70 %, red from 90 %.
- **Live menu** — click any gauge for CPU, memory and disk readings, a submenu
  of every other mounted local disk, and Quit.
- **Every local disk** — `/` is always in the tray; other mounted local
  partitions are listed in the menu with their percentage and used/total size.
- **Automatic startup** — the package starts StatusBar immediately after
  installation or upgrade when an active graphical session is available, and an
  XDG autostart entry starts it on every later login.
- **Single background instance** — launching it again does nothing; stop it
  from the menu or with `statusbar --quit`.
- **Six languages** — English, Russian, Simplified Chinese, Spanish, French and
  German, with English as the fallback.
- **No windows, no settings** — tray only, no configuration file, no history,
  no network access and no telemetry.
- **Small and native** — one pure-Rust binary using StatusNotifierItem over
  D-Bus; no GTK, Qt or web runtime.

## Requirements

StatusBar is supported on Debian 12, Debian 13, Ubuntu 22.04, Ubuntu 24.04,
Ubuntu 26.04, and Fedora 45.

### Runtime

| Dependency | Why it is needed |
| --- | --- |
| **A StatusNotifierItem host** | KDE Plasma, Xfce, Cinnamon and MATE show the icons natively. GNOME needs the AppIndicator extension described below. |
| **gnome-shell-extension-appindicator** (GNOME only) | GNOME Shell does not display StatusNotifierItem icons without it. The distribution packages recommend this extension, so `apt` and `dnf` install it by default. |

No other runtime dependencies are needed.

### Build

- Rust **1.85** or newer (the project uses the 2024 edition)
- Cargo
- A C linker such as `gcc` (`build-essential` on Debian/Ubuntu)

On Debian and Ubuntu:

```bash
sudo apt update
sudo apt install -y build-essential
# Install Rust 1.85+ with rustup if the distribution's rustc is older.
```

On Fedora:

```bash
sudo dnf install gcc
# Install Rust 1.85+ with rustup if the distribution's rustc is older.
```

## Build and run

```bash
git clone git@github.com:Nebugodanesser/StatusBar.git
cd StatusBar
cargo build --release
./target/release/statusbar
```

Or use the Makefile:

```bash
make          # release build
make run      # build and launch
make test     # run unit tests
```

Stop the running instance with `./target/release/statusbar --quit` or with
**Quit** in the tray menu.

## Install

```bash
make
sudo make install
```

This installs:

- `statusbar` into `/usr/local/bin`
- the session launcher into `/usr/local/lib/statusbar/start-session`
- the desktop entry into `/usr/local/share/applications`
- the autostart entry into `/etc/xdg/autostart`
- AppStream metadata into `/usr/local/share/metainfo`
- the scalable app icon into `/usr/local/share/icons/hicolor/scalable/apps`
- the bundled translations into `/usr/local/share/statusbar/locales`

Use `PREFIX=/usr` to install into `/usr`, or `DESTDIR=...` for staging:

```bash
sudo make install PREFIX=/usr
make install DESTDIR="$PWD/pkgroot" PREFIX=/usr
```

After `make install`, run `statusbar` (or launch **StatusBar** from the app grid)
to start it now. From the next login the entry in `/etc/xdg/autostart` starts it
automatically. The `.deb` and `.rpm` packages also run `start-session` from
their post-install script, so installing or upgrading the package starts
StatusBar in the active graphical session right away; on a headless or remote
install it simply waits for the next graphical login.

Uninstall with:

```bash
statusbar --quit
sudo make uninstall
```

## Usage

The tray shows three gauges, ordered CPU, memory and disk:

| Gauge | Measures | Colour thresholds |
| --- | --- | --- |
| **CPU chip** | Average load of all logical CPU cores over the last second | Green < 70 %, amber 70–89 %, red ≥ 90 % |
| **Memory module** | Used RAM as a share of total RAM | Green < 70 %, amber 70–89 %, red ≥ 90 % |
| **Disk platter** | Fullness of the root filesystem `/` | Green < 70 %, amber 70–89 %, red ≥ 90 % |

Each gauge has a percentage label next to it when the host supports
`XAyatanaLabel` (GNOME's AppIndicator extension does). On hosts that do not
show the label, the same percentage is always available in the tooltip, the
accessible description and the menu.

Click any gauge to open its menu:

- **CPU** — current load
- **Memory** — percentage and used/total size
- **Disk /** — percentage and used/total size
- **Other disks** — a submenu with every other mounted local disk, its mount
  point, percentage and used/total size
- **Quit** — stop StatusBar until the next login

All readings refresh once per second.

### Command line

| Command | Action |
| --- | --- |
| `statusbar` | Start the tray monitor (or do nothing if it is already running) |
| `statusbar --quit` | Ask the running instance to quit |
| `statusbar --version` | Print the version |
| `statusbar --help` | Print the help text in the system language |

### Other local disks

Other disks come from `/proc/self/mountinfo`. A mount is listed when its source
is a device under `/dev/` and it is not:

- the root filesystem `/` (already in the tray),
- a loop device or a Snap mount (`/dev/loop*`, `/snap/*`),
- an EFI system partition (`/boot/efi`, `/efi`),
- a virtual or network filesystem such as tmpfs, overlay, squashfs, iso9660,
  NFS, CIFS or 9p.

This keeps the submenu to real local data partitions, including removable
drives mounted under `/run/media` or `/media`. Mount points are shown exactly
as on disk, with spaces and non-ASCII characters decoded.

## GNOME

GNOME Shell needs the AppIndicator extension to show StatusBar. Ubuntu usually
ships and enables it already; on Debian and Fedora, and on Ubuntu if the
extension is missing, install and enable it first.

On Ubuntu 22.04–26.04:

```bash
sudo apt install gnome-shell-extension-appindicator
gnome-extensions enable ubuntu-appindicators@ubuntu.com
```

On Debian 12/13:

```bash
sudo apt install gnome-shell-extension-appindicator
gnome-extensions enable appindicatorsupport@rgcjonas.gmail.com
```

On Fedora 45:

```bash
sudo dnf install gnome-shell-extension-appindicator
gnome-extensions enable appindicatorsupport@rgcjonas.gmail.com
```

If the icons do not appear after enabling the extension, log out and back in.
To check which UUID your system uses, run:

```bash
gnome-extensions list | grep -i appindicator
```

KDE Plasma, Xfce, Cinnamon, MATE and other StatusNotifierItem hosts need no
extension.

## Language and translations

StatusBar follows the desktop session language and supports:

| Language | Code |
| --- | --- |
| English | `en` |
| Russian | `ru` |
| Simplified Chinese | `zh_CN` |
| Spanish | `es` |
| French | `fr` |
| German | `de` |

The language is chosen at startup from `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and
`LANG`. English is used when none of them matches a supported language.
Menus, tooltips, accessible descriptions and command-line messages are all
translated.

The bundled strings live in `locales/en.toml`, `locales/ru.toml`,
`locales/zh_CN.toml`, `locales/es.toml`, `locales/fr.toml` and
`locales/de.toml`, and are embedded in the binary. At runtime StatusBar also
looks for overrides in:

```
/usr/share/statusbar/locales/<lang>.toml
/usr/local/share/statusbar/locales/<lang>.toml
$XDG_CONFIG_HOME/statusbar/locales/<lang>.toml
~/.config/statusbar/locales/<lang>.toml
```

Later files win, so a file in `~/.config/statusbar/locales` is the place to fix
a string or add a local variation without rebuilding. Missing keys fall back to
the bundled translation for the selected language, and then to English. The
test suite checks that all six bundled files contain the same keys.

## How it works

- **CPU** — reads the aggregate `cpu` line of `/proc/stat`. The counters are
  summed as user, nice, system, idle, iowait, irq, softirq and steal; guest
  time is already included in user/nice by the kernel and is not added again.
  Load is `round(busy_delta / total_delta * 100)` over each one-second sample,
  where idle is `idle + iowait`. The initial value before the first second is
  the average since boot. One hundred percent means all logical cores are busy.
- **Memory** — reads `/proc/meminfo` and computes
  `MemTotal - MemAvailable` as used. If `MemAvailable` is unavailable, it falls
  back to `MemFree + Buffers + Cached + SReclaimable - Shmem`.
- **Disk** — calls `statvfs("/")` for the tray gauge. The percentage is
  `used / (used + available)`, matching `df`'s Use% column so reserved root
  blocks do not stop a filesystem from reaching 100 %. The menu also shows
  used and total capacity.
- **Tray** — three StatusNotifierItem objects (`statusbar-cpu`,
  `statusbar-memory`, `statusbar-disk`) are published over D-Bus with
  `ksni`. Gauges are vector drawings rendered by `tiny-skia` at 16, 22, 24, 32,
  48 and 64 pixels and sent as ARGB32 pixmaps. The percentage label uses
  `XAyatanaLabel` with the guide `100%`; the menu opens on activate. Items are
  registered one at a time in reverse panel order because GNOME Shell inserts
  each new AppIndicator at the same index; if the StatusNotifierWatcher
  restarts, the items are recreated sequentially so CPU, memory and disk stay
  left-to-right in order across reboots and extension reloads.
- **Single instance** — a per-user `flock` lock in `$XDG_RUNTIME_DIR` (or a
  private directory in `/tmp` when it is unset) guards the tray. A small Unix
  socket in the same directory lets `statusbar --quit` ask the running instance
  to shut down cleanly. The socket is removed on exit and the lock is released
  for the next start.
- **Startup** — `/etc/xdg/autostart/io.github.nebugodanesser.StatusBar-autostart.desktop`
  starts `statusbar` with a short delay after login. The `.deb` `postinst` and
  `.rpm` `%post` scripts call `/usr/lib/statusbar/start-session`, which finds an
  active local Wayland or X11 session with `loginctl` and starts `statusbar` as
  that user through a transient `systemd --user` service. A session is required
  for the launch; exports and headless installs exit quietly, and a running
  instance is left alone. There is no system-wide daemon and no service running
  outside the user session.

StatusBar does not write any settings or history. Custom translation files are
the only optional files it reads from the user's configuration directory.

## Packaging

A Debian package can be built with [`cargo-deb`](https://github.com/kornelski/cargo-deb):

```bash
cargo install cargo-deb
make deb
```

The `.deb` is written to `target/debian/statusbar_1.0.2-1_amd64.deb`. It
installs the binary, session launcher, desktop entry, autostart entry, AppStream
metadata, icon and translations, recommends `gnome-shell-extension-appindicator`
and ships a `postinst` script that starts StatusBar in the active graphical
session:

```bash
sudo apt install ./statusbar_1.0.2-1_amd64.deb
```

An RPM package can be built with
[`cargo-generate-rpm`](https://github.com/cat-in-136/cargo-generate-rpm):

```bash
cargo install cargo-generate-rpm
make rpm
```

The `.rpm` is written to
`target/generate-rpm/statusbar-1.0.2-1.fc45.x86_64.rpm`, with the same files,
the AppIndicator extension as a weak dependency and a `%post` scriptlet that
starts StatusBar in the active graphical session:

```bash
sudo dnf install ./statusbar-1.0.2-1.fc45.x86_64.rpm
```

The Debian and RPM metadata live in `[package.metadata.deb]` and
`[package.metadata.generate-rpm]` in `Cargo.toml`. Release artifacts are
attached to [GitHub releases](https://github.com/Nebugodanesser/StatusBar/releases)
when a release is published.

If you installed with `--no-install-recommends` (apt) or disabled weak
dependencies (dnf), install `gnome-shell-extension-appindicator` manually on
GNOME as described above.

## Publishing

The AppStream metadata and clone URL point at
<https://github.com/Nebugodanesser/StatusBar>. The application ID is
`io.github.nebugodanesser.StatusBar`; if you fork the project, update it
consistently in the source, desktop and autostart files, metainfo, icon path,
Makefile, README and package metadata.

Before publishing a release, run:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
desktop-file-validate data/io.github.nebugodanesser.StatusBar.desktop
desktop-file-validate data/io.github.nebugodanesser.StatusBar-autostart.desktop
appstreamcli validate data/io.github.nebugodanesser.StatusBar.metainfo.xml
```

## Contributing

Issues and pull requests are welcome. Before sending a change:

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Please keep the interface minimal, test in a real tray session, and keep all six
translation files in sync. The Rust unit tests cover CPU deltas and guest
fields, memory calculation and fallback, mountinfo escaping and disk filtering,
`statvfs` reading, gauge rendering and thresholds, menu and tooltip
translations, language detection, single-instance locking and the control
socket.

## License

StatusBar is released under the [MIT License](LICENSE).

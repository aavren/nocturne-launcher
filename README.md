# Nocturne app launcher

A dark, fast GTK3 application launcher written in Rust. Works with any
window manager (instantWM, i3, sway, Hyprland, Openbox, bspwm, etc.).

## Features

- Fuzzy/subsequence search over your applications
- System `.desktop` files plus **Flatpak** apps (`/var/lib/flatpak/app`,
  `~/.local/share/flatpak/app`)
- Usage-based frecency ranking (Ctrl+R to refresh)
- 8 themes (Ctrl+T to cycle)
- Terminal app badging, descriptions, and keywords
- Config stored at `~/.config/nocturne/launcher.json`

## Installation

### Install script (any distro)

```bash
git clone https://github.com/aavren/nocturne-launcher.git
cd nocturne-launcher
chmod +x install.sh
./install.sh
```

The script detects your distribution and installs the build dependencies
(rust/cargo, GTK3 development files, pkg-config) automatically:

| Distro | Package manager command |
|--------|-------------------------|
| Arch | `pacman -S cargo gtk3 pkgconf flatpak` |
| Debian / Ubuntu | `apt-get install cargo libgtk-3-dev pkg-config flatpak` |
| Fedora | `dnf install cargo gtk3-devel pkgconf-pkg-config flatpak` |
| Alpine | `apk add cargo gtk+3.0-dev pkgconf flatpak` |
| Gentoo | `emerge dev-lang/rust x11-libs/gtk+ dev-util/pkgconfig app-flatpak/flatpak` |

Options:
- `./install.sh --prefix /usr/local/bin` — install to a custom directory
- `./install.sh --no-deps` — skip system dependency installation
- `./install.sh -n` — dry run (preview only)

Requires `cargo`, `rustc`, `pkg-config`, and GTK3 development files.

### Manual

```bash
cargo build --release
install -m 755 target/release/nocturne-launcher ~/.local/bin/nocturne-launcher
```

## Usage

Launch:

```bash
nocturne-launcher
```

Bind your window manager's launcher key to `nocturne-launcher`. Examples:

- **instantWM**: add to your config keys
- **i3 / Sway**: `bindsym $mod+Space exec nocturne-launcher`
- **Hyprland**: `bind = $mod, SPACE, exec, nocturne-launcher`
- **Openbox**: `<keybind key="W-space"><action name="Execute"><command>nocturne-launcher</command></action></keybind>`

Keyboard shortcuts while the launcher is open:

| Key | Action |
|-----|--------|
| Type | Search applications |
| ↑/↓ | Navigate results |
| Enter | Open selected app |
| Ctrl+T | Cycle theme |
| Ctrl+R | Refresh application list |
| Esc | Close |

## Configuration

`~/.config/nocturne/launcher.json`:

```json
{
  "icon_theme": "Adwaita",
  "max_results": 30,
  "show_descriptions": true,
  "terminal": "kitty",
  "theme": "matte"
}
```

Flatpak apps are tagged with a "Flatpak" badge and launch through their
installed `.desktop` entry (`flatpak run ...`).

## License

MIT

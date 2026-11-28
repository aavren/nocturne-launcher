use gtk::glib::{self, ControlFlow};
use gtk::prelude::*;
use gtk::{
    gdk, gio, pango, ApplicationWindow, Button, CssProvider, Entry, Label, ListBox, ListBoxRow,
    MenuButton, Orientation, Overlay, PolicyType, ScrolledWindow, SelectionMode,
    STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy)]
struct Theme {
    id: &'static str,
    title: &'static str,
    bg: (u8, u8, u8),
    surface: (u8, u8, u8),
    text: (u8, u8, u8),
    muted: (u8, u8, u8),
}

const THEMES: &[Theme] = &[
    Theme {
        id: "matte",
        title: "Matte",
        bg: (10, 10, 11),
        surface: (19, 19, 21),
        text: (230, 230, 227),
        muted: (138, 138, 135),
    },
    Theme {
        id: "catppuccin",
        title: "Catppuccin",
        bg: (17, 17, 27),
        surface: (30, 30, 46),
        text: (205, 214, 244),
        muted: (166, 173, 200),
    },
    Theme {
        id: "tokyo",
        title: "Tokyo Night",
        bg: (22, 22, 30),
        surface: (31, 35, 53),
        text: (192, 202, 245),
        muted: (154, 165, 206),
    },
    Theme {
        id: "nord",
        title: "Nord",
        bg: (43, 48, 59),
        surface: (53, 59, 71),
        text: (230, 234, 240),
        muted: (200, 207, 216),
    },
    Theme {
        id: "gruvbox",
        title: "Gruvbox",
        bg: (29, 32, 33),
        surface: (40, 40, 40),
        text: (235, 219, 178),
        muted: (168, 153, 132),
    },
    Theme {
        id: "everforest",
        title: "Everforest",
        bg: (29, 34, 38),
        surface: (39, 46, 51),
        text: (211, 198, 170),
        muted: (133, 146, 137),
    },
    Theme {
        id: "rosepine",
        title: "Rosé Pine",
        bg: (25, 23, 36),
        surface: (31, 29, 46),
        text: (224, 222, 244),
        muted: (156, 207, 216),
    },
];

fn find_theme(id: &str) -> &'static Theme {
    THEMES
        .iter()
        .find(|theme| theme.id == id)
        .unwrap_or(&THEMES[0])
}

fn theme_css(theme: &Theme) -> String {
    let swatches = THEMES
        .iter()
        .map(|item| {
            format!(
                "#theme-swatch-{} {{ background-color: rgb({}, {}, {}); border: 1px solid rgba({}, {}, {}, 0.5); }}",
                item.id, item.bg.0, item.bg.1, item.bg.2, item.muted.0, item.muted.1, item.muted.2,
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        r#"
#launcher {{
    background-color: rgba({br}, {bg}, {bb}, 0.985);
    border: 1px solid rgba({mr}, {mg}, {mb}, 0.16);
    border-radius: 12px;
}}
#search {{
    background-color: transparent;
    color: rgb({tr}, {tg}, {tb});
    border: none;
    border-radius: 0;
    padding: 0;
    font-family: Inter;
    font-size: 16px;
    outline: none;
    box-shadow: none;
}}
#search:focus {{
    background-color: transparent;
    border: none;
    outline: none;
    box-shadow: none;
}}
#search-placeholder {{
    color: rgba({mr}, {mg}, {mb}, 0.72);
    font-family: Inter;
    font-size: 16px;
}}
#icon-button, #theme-button {{
    min-width: 30px;
    min-height: 30px;
    background-color: transparent;
    border: none;
    border-radius: 7px;
    color: rgba({mr}, {mg}, {mb}, 0.85);
    padding: 0 6px;
}}
#theme-button {{
    padding: 0 8px;
    font-family: Inter;
    font-size: 11px;
}}
#icon-button:hover, #theme-button:hover {{
    background-color: rgba({tr}, {tg}, {tb}, 0.07);
    color: rgb({tr}, {tg}, {tb});
}}
#icon-button:focus, #theme-button:focus, .theme-row:focus {{
    outline: none;
    box-shadow: none;
}}
#header-divider {{
    background-color: rgba({mr}, {mg}, {mb}, 0.12);
    min-height: 1px;
}}
scrolledwindow,
viewport,
list,
row,
#app-scroll,
#app-list,
.app-row,
.app-row box {{
    background-color: transparent;
    border: none;
}}
#app-scroll {{
    margin: 4px 0 0 0;
}}
.section-row {{
    background-color: transparent;
    border: none;
    padding: 14px 24px 6px 24px;
}}
.section-label {{
    color: rgba({mr}, {mg}, {mb}, 0.72);
    font-family: Inter;
    font-size: 11px;
    font-weight: 600;
}}
.app-row {{
    border-radius: 8px;
    padding: 8px 12px;
    margin: 1px 12px;
    border: none;
}}
.app-row:hover {{
    background-color: rgba({tr}, {tg}, {tb}, 0.035);
}}
.app-row.selected {{
    background-color: rgba({tr}, {tg}, {tb}, 0.075);
}}
.app-name {{
    color: rgb({tr}, {tg}, {tb});
    font-family: Inter;
    font-size: 14px;
    font-weight: 500;
}}
.app-comment {{
    color: rgba({mr}, {mg}, {mb}, 0.72);
    font-family: Inter;
    font-size: 12px;
}}
.app-kind {{
    color: rgba({mr}, {mg}, {mb}, 0.62);
    font-family: Inter;
    font-size: 11px;
}}
#empty-state {{
    color: rgba({mr}, {mg}, {mb}, 0.8);
    font-family: Inter;
    font-size: 12px;
}}
#footer {{
    background-color: rgba({sr}, {sg}, {sb}, 0.3);
    border-top: 1px solid rgba({mr}, {mg}, {mb}, 0.12);
    padding: 0 24px;
}}
#footer-time {{
    color: rgba({mr}, {mg}, {mb}, 0.8);
    font-family: Inter;
    font-size: 11px;
}}
#footer-hint {{
    color: rgba({mr}, {mg}, {mb}, 0.65);
    font-family: Inter;
    font-size: 10px;
}}
#theme-menu {{
    background-color: rgba({sr}, {sg}, {sb}, 0.99);
    border: 1px solid rgba({mr}, {mg}, {mb}, 0.2);
    border-radius: 12px;
}}
#theme-menu-inner {{
    padding: 10px;
}}
.theme-eyebrow {{
    color: rgba({mr}, {mg}, {mb}, 0.75);
    font-family: Inter;
    font-size: 10px;
    font-weight: 700;
}}
.theme-row {{
    background-color: transparent;
    border: none;
    border-radius: 8px;
    padding: 8px 10px;
    color: rgb({tr}, {tg}, {tb});
}}
.theme-row:hover {{
    background-color: rgba({tr}, {tg}, {tb}, 0.05);
}}
.theme-row.active {{
    background-color: rgba({tr}, {tg}, {tb}, 0.09);
}}
.theme-swatch {{
    min-width: 14px;
    min-height: 14px;
    border-radius: 4px;
}}
.theme-name {{
    color: rgb({tr}, {tg}, {tb});
    font-family: Inter;
    font-size: 12px;
}}
.theme-check {{
    color: rgb({tr}, {tg}, {tb});
    font-size: 12px;
    min-width: 12px;
}}
.theme-hint {{
    color: rgba({mr}, {mg}, {mb}, 0.6);
    font-family: Inter;
    font-size: 10px;
}}
scrollbar slider {{
    background-color: rgba({mr}, {mg}, {mb}, 0.22);
    border-radius: 4px;
    min-width: 4px;
}}
{swatches}
"#,
        br = theme.bg.0,
        bg = theme.bg.1,
        bb = theme.bg.2,
        sr = theme.surface.0,
        sg = theme.surface.1,
        sb = theme.surface.2,
        tr = theme.text.0,
        tg = theme.text.1,
        tb = theme.text.2,
        mr = theme.muted.0,
        mg = theme.muted.1,
        mb = theme.muted.2,
        swatches = swatches,
    )
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
struct Config {
    icon_theme: String,
    max_results: usize,
    show_descriptions: bool,
    terminal: String,
    theme: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            icon_theme: "Adwaita".into(),
            max_results: 30,
            show_descriptions: true,
            terminal: "kitty".into(),
            theme: "matte".into(),
        }
    }
}

impl Config {
    fn load() -> Self {
        let path = config_home().join("launcher.json");
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => {
                let config = Self::default();
                config.save();
                config
            }
        }
    }

    fn save(&self) {
        let path = config_home().join("launcher.json");
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}

#[derive(Clone)]
struct AppEntry {
    name: String,
    comment: String,
    command: String,
    icon: String,
    path: String,
    desktop_id: String,
    keywords: String,
    terminal: bool,
    kind: String,
}

struct Launcher {
    config: Config,
    apps: Vec<AppEntry>,
    filtered: Vec<(AppEntry, Vec<usize>)>,
    selected: usize,
    usage: HashMap<String, u32>,
    window: ApplicationWindow,
    list: ListBox,
    scroll: ScrolledWindow,
    debounce: u64,
    query: String,
    provider: CssProvider,
    theme_rows: Vec<(Button, Label)>,
    theme_button: MenuButton,
    app_rows: Vec<ListBoxRow>,
}

fn home() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn current_time() -> String {
    glib::DateTime::now_local()
        .ok()
        .and_then(|time| time.format("%H:%M").ok())
        .map(|text| text.to_string())
        .unwrap_or_default()
}

fn config_home() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(|dir| PathBuf::from(dir).join("nocturne"))
        .unwrap_or_else(|| home().join(".config").join("nocturne"))
}

fn desktop_dirs() -> Vec<PathBuf> {
    vec![
        home().join(".local/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
    ]
}

fn flatpak_roots() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/var/lib/flatpak/app"),
        home().join(".local/share/flatpak/app"),
    ]
}

fn flatpak_desktop_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for root in flatpak_roots() {
        let Ok(app_dirs) = fs::read_dir(&root) else {
            continue;
        };
        for app_dir in app_dirs.filter_map(|entry| entry.ok()) {
            let app_dir = app_dir.path();
            if !app_dir.is_dir() {
                continue;
            }
            let Some(app_id) = app_dir.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if app_id.is_empty() {
                continue;
            }
            let Ok(arch_dirs) = fs::read_dir(&app_dir) else {
                continue;
            };
            for arch_dir in arch_dirs.filter_map(|entry| entry.ok()) {
                let arch_dir = arch_dir.path();
                if !arch_dir.is_dir() {
                    continue;
                }
                let Ok(branch_dirs) = fs::read_dir(&arch_dir) else {
                    continue;
                };
                for branch_dir in branch_dirs.filter_map(|entry| entry.ok()) {
                    let branch_dir = branch_dir.path();
                    if !branch_dir.is_dir() {
                        continue;
                    }
                    let desktop = branch_dir
                        .join("active/export/share/applications")
                        .join(format!("{app_id}.desktop"));
                    if desktop.is_file() {
                        paths.push(desktop);
                    }
                }
            }
        }
    }
    paths
}

fn load_flatpak_apps() -> Vec<AppEntry> {
    let mut apps = Vec::new();
    for path in flatpak_desktop_paths() {
        let Some(values) = parse_desktop(&path) else {
            continue;
        };
        if values.get("Type").map(String::as_str) != Some("Application") {
            continue;
        }
        if is_true(values.get("NoDisplay")) || is_true(values.get("Hidden")) {
            continue;
        }
        let command = values.get("Exec").cloned().unwrap_or_default();
        if command.trim().is_empty() {
            continue;
        }
        let name = localized(&values, "Name");
        if name.is_empty() {
            continue;
        }
        let comment = {
            let value = localized(&values, "Comment");
            if value.is_empty() {
                localized(&values, "GenericName")
            } else {
                value
            }
        };
        apps.push(AppEntry {
            name,
            comment,
            command,
            icon: values.get("Icon").cloned().unwrap_or_default(),
            path: path.to_string_lossy().to_string(),
            desktop_id: path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default(),
            keywords: format!(
                "{} {}",
                values.get("Keywords").cloned().unwrap_or_default(),
                values.get("Categories").cloned().unwrap_or_default()
            )
            .replace(';', " "),
            terminal: is_true(values.get("Terminal")),
            kind: "Flatpak".into(),
        });
    }
    apps
}

fn is_true(value: Option<&String>) -> bool {
    value
        .map(|text| text.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn which(command: &str) -> Option<PathBuf> {
    let direct = Path::new(command);
    if command.contains('/') {
        return direct.is_file().then(|| direct.to_path_buf());
    }
    let paths = env::var_os("PATH")?;
    for directory in env::split_paths(&paths) {
        let candidate = directory.join(command);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn parse_desktop(path: &Path) -> Option<HashMap<String, String>> {
    let content = fs::read_to_string(path).ok()?;
    let mut section = String::new();
    let mut values = HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line.to_string();
            continue;
        }
        if section != "[Desktop Entry]" {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            values
                .entry(key.trim().to_string())
                .or_insert_with(|| value.trim().to_string());
        }
    }
    Some(values)
}

fn localized(values: &HashMap<String, String>, key: &str) -> String {
    let mut locales = Vec::new();
    if let Ok(lang) = env::var("LANG") {
        if let Some(locale) = lang.split('.').next() {
            locales.push(locale.to_string());
        }
    }
    locales.push("en_US".into());
    locales.push("en".into());
    for locale in locales {
        if let Some(value) = values.get(&format!("{}[{}]", key, locale)) {
            if !value.is_empty() {
                return value.clone();
            }
        }
    }
    values.get(key).cloned().unwrap_or_default()
}

fn load_apps() -> Vec<AppEntry> {
    let mut apps = Vec::new();
    let mut seen = HashSet::new();
    for directory in desktop_dirs() {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("desktop"))
            .collect();
        paths.sort();
        for path in paths {
            let Some(values) = parse_desktop(&path) else {
                continue;
            };
            if values.get("Type").map(String::as_str) != Some("Application") {
                continue;
            }
            if is_true(values.get("NoDisplay")) || is_true(values.get("Hidden")) {
                continue;
            }
            let command = values.get("Exec").cloned().unwrap_or_default();
            if command.trim().is_empty() {
                continue;
            }
            if let Some(try_exec) = values.get("TryExec") {
                if !try_exec.is_empty()
                    && which(try_exec).is_none()
                    && !Path::new(try_exec).exists()
                {
                    continue;
                }
            }
            let name = localized(&values, "Name");
            if name.is_empty() {
                continue;
            }
            let comment = {
                let value = localized(&values, "Comment");
                if value.is_empty() {
                    localized(&values, "GenericName")
                } else {
                    value
                }
            };
            let identity = (name.to_lowercase(), command.clone());
            if !seen.insert(identity) {
                continue;
            }
            apps.push(AppEntry {
                name,
                comment,
                command,
                icon: values.get("Icon").cloned().unwrap_or_default(),
                path: path.to_string_lossy().to_string(),
                desktop_id: path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default(),
                keywords: format!(
                    "{} {}",
                    values.get("Keywords").cloned().unwrap_or_default(),
                    values.get("Categories").cloned().unwrap_or_default()
                )
                .replace(';', " "),
                terminal: is_true(values.get("Terminal")),
                kind: String::new(),
            });
        }
    }
    for app in load_flatpak_apps() {
        let identity = (app.name.to_lowercase(), app.command.clone());
        if seen.insert(identity) {
            apps.push(app);
        }
    }
    apps
}

fn load_usage() -> HashMap<String, u32> {
    let path = config_home().join("launcher-usage.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_usage(usage: &HashMap<String, u32>) {
    let path = config_home().join("launcher-usage.json");
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(usage) {
        let _ = fs::write(path, json);
    }
}

fn subsequence(needle: &str, haystack: &str) -> Option<(i32, Vec<usize>)> {
    let needle: Vec<char> = needle.chars().collect();
    let haystack: Vec<char> = haystack.chars().collect();
    if needle.is_empty() {
        return Some((0, Vec::new()));
    }
    let mut position = 0;
    let mut score = 0;
    let mut indices = Vec::new();
    for character in needle {
        let offset = haystack[position..]
            .iter()
            .position(|item| *item == character)?;
        let found = position + offset;
        score += 10 - (found - position).min(6) as i32;
        indices.push(found);
        position = found + 1;
    }
    Some((score, indices))
}

fn score_entry(
    query: &str,
    app: &AppEntry,
    usage: &HashMap<String, u32>,
) -> Option<(i32, Vec<usize>)> {
    let boost = usage.get(&app.desktop_id).copied().unwrap_or(0).min(20) as i32 * 2;
    if query.is_empty() {
        return Some((1 + boost, Vec::new()));
    }
    let name = app.name.to_lowercase();
    let text = format!(
        "{} {} {}",
        name,
        app.comment.to_lowercase(),
        app.keywords.to_lowercase()
    );
    if name.starts_with(query) {
        let indices = (0..query.chars().count()).collect();
        return Some((200 + boost, indices));
    }
    if let Some((score, indices)) = subsequence(query, &name) {
        return Some((150 + score + boost, indices));
    }
    if text.contains(query) {
        return Some((120 + boost, Vec::new()));
    }
    if let Some((score, _)) = subsequence(query, &text) {
        return Some((50 + score + boost, Vec::new()));
    }
    None
}

fn escape_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn name_markup(name: &str, indices: &[usize]) -> String {
    let marked: HashSet<usize> = indices.iter().copied().collect();
    let mut output = String::new();
    for (index, character) in name.chars().enumerate() {
        let escaped = escape_markup(&character.to_string());
        if marked.contains(&index) {
            output.push_str("<b>");
            output.push_str(&escaped);
            output.push_str("</b>");
        } else {
            output.push_str(&escaped);
        }
    }
    output
}

fn fit_icon(pixbuf: gtk::gdk_pixbuf::Pixbuf, size: i32) -> gtk::gdk_pixbuf::Pixbuf {
    let width = pixbuf.width();
    let height = pixbuf.height();
    if width <= 0 || height <= 0 {
        return pixbuf;
    }
    let scale = (size as f64 / width as f64).min(size as f64 / height as f64);
    let scaled_width = ((width as f64 * scale).round() as i32).max(1);
    let scaled_height = ((height as f64 * scale).round() as i32).max(1);
    let Some(scaled) = pixbuf.scale_simple(
        scaled_width,
        scaled_height,
        gtk::gdk_pixbuf::InterpType::Bilinear,
    ) else {
        return pixbuf;
    };
    let Some(canvas) =
        gtk::gdk_pixbuf::Pixbuf::new(gtk::gdk_pixbuf::Colorspace::Rgb, true, 8, size, size)
    else {
        return scaled;
    };
    canvas.fill(0);
    scaled.copy_area(
        0,
        0,
        scaled_width,
        scaled_height,
        &canvas,
        (size - scaled_width) / 2,
        (size - scaled_height) / 2,
    );
    canvas
}

fn load_icon(theme: &gtk::IconTheme, name: &str) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let size = 28;
    let candidates = [
        name.to_string(),
        format!("/usr/share/pixmaps/{}.png", name),
        format!("/usr/share/pixmaps/{}", name),
    ];
    for candidate in candidates {
        if candidate.is_empty() {
            continue;
        }
        if candidate.starts_with('/') {
            if let Ok(pixbuf) =
                gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&candidate, size, size, true)
            {
                return Some(fit_icon(pixbuf, size));
            }
        } else if let Ok(Some(pixbuf)) =
            theme.load_icon(&candidate, size, gtk::IconLookupFlags::empty())
        {
            return Some(fit_icon(pixbuf, size));
        }
    }
    theme
        .load_icon(
            "application-x-executable",
            size,
            gtk::IconLookupFlags::empty(),
        )
        .ok()
        .flatten()
        .map(|pixbuf| fit_icon(pixbuf, size))
}

fn split_command(command: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for character in command.chars() {
        if escaped {
            current.push(character);
            escaped = false;
            continue;
        }
        match character {
            '\\' => escaped = true,
            '\'' | '"' if quote.is_none() => quote = Some(character),
            '\'' | '"' if quote == Some(character) => quote = None,
            ' ' | '\t' if quote.is_none() => {
                if !current.is_empty() {
                    result.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(character),
        }
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

fn update_selection(state: &Rc<RefCell<Launcher>>) {
    let launcher = state.borrow();
    for (index, row) in launcher.app_rows.iter().enumerate() {
        if index == launcher.selected {
            row.style_context().add_class("selected");
        } else {
            row.style_context().remove_class("selected");
        }
    }
    if let Some(row) = launcher.app_rows.get(launcher.selected) {
        let allocation = row.allocation();
        let adjustment = launcher.scroll.vadjustment();
        let top = allocation.y() as f64;
        let bottom = top + allocation.height() as f64;
        if top < adjustment.value() {
            adjustment.set_value(top);
        } else if bottom > adjustment.value() + adjustment.page_size() {
            adjustment.set_value(bottom - adjustment.page_size());
        }
    }
}

fn select_index(state: &Rc<RefCell<Launcher>>, index: usize) {
    {
        let mut launcher = state.borrow_mut();
        if index >= launcher.filtered.len() {
            return;
        }
        launcher.selected = index;
    }
    update_selection(state);
}

fn move_selection(state: &Rc<RefCell<Launcher>>, delta: isize) {
    let length = state.borrow().filtered.len();
    if length == 0 {
        return;
    }
    let current = state.borrow().selected as isize;
    let next = (current + delta).rem_euclid(length as isize) as usize;
    select_index(state, next);
}

fn launch_selected(state: &Rc<RefCell<Launcher>>) {
    let entry = {
        let launcher = state.borrow();
        match launcher.filtered.get(launcher.selected) {
            Some((entry, _)) => entry.clone(),
            None => return,
        }
    };
    {
        let mut launcher = state.borrow_mut();
        *launcher.usage.entry(entry.desktop_id.clone()).or_insert(0) += 1;
        save_usage(&launcher.usage);
    }
    let mut launched = false;
    if let Some(info) = gio::DesktopAppInfo::from_filename(&entry.path) {
        if info
            .launch(&[] as &[gio::File], None::<&gio::AppLaunchContext>)
            .is_ok()
        {
            launched = true;
        }
    }
    if !launched {
        let terminal = state.borrow().config.terminal.clone();
        let mut parts: Vec<String> = split_command(&entry.command)
            .into_iter()
            .filter(|part| !part.starts_with('%'))
            .collect();
        if entry.terminal && !parts.is_empty() {
            let mut wrapped = vec![terminal.clone()];
            if !terminal.contains("kitty") {
                wrapped.push("-e".into());
            }
            wrapped.extend(parts);
            parts = wrapped;
        }
        if let Some(program) = parts.first().cloned() {
            let _ = Command::new(program).args(&parts[1..]).spawn();
        }
    }
    state.borrow().window.close();
}

fn apply_theme(state: &Rc<RefCell<Launcher>>, id: &str) {
    let theme = find_theme(id);
    {
        let mut launcher = state.borrow_mut();
        launcher.config.theme = theme.id.to_string();
        launcher.config.save();
        launcher
            .provider
            .load_from_data(theme_css(theme).as_bytes())
            .expect("valid launcher css");
    }
    sync_theme_rows(state, theme.id);
}

fn sync_theme_rows(state: &Rc<RefCell<Launcher>>, id: &str) {
    let launcher = state.borrow();
    for (row, mark) in &launcher.theme_rows {
        if row.widget_name().as_str() == id {
            row.style_context().add_class("active");
            mark.set_label("✓");
        } else {
            row.style_context().remove_class("active");
            mark.set_label("");
        }
    }
    launcher.theme_button.set_label(find_theme(id).title);
}

fn cycle_theme(state: &Rc<RefCell<Launcher>>) {
    let current = state.borrow().config.theme.clone();
    let index = THEMES
        .iter()
        .position(|theme| theme.id == current)
        .unwrap_or(0);
    let next = THEMES[(index + 1) % THEMES.len()].id;
    apply_theme(state, next);
}

fn refresh_apps(state: &Rc<RefCell<Launcher>>) {
    let query = state.borrow().query.clone();
    let apps = load_apps();
    let usage = load_usage();
    {
        let mut launcher = state.borrow_mut();
        launcher.apps = apps;
        launcher.usage = usage;
    }
    render(state, &query);
}

fn close_on_escape(state: &Rc<RefCell<Launcher>>, event: &gdk::EventKey) -> glib::Propagation {
    if event.keyval() == gdk::keys::constants::Escape {
        state.borrow().window.close();
        glib::Propagation::Stop
    } else {
        glib::Propagation::Proceed
    }
}

fn attach_escape_controller<W: IsA<gtk::Widget>>(widget: &W, state: &Rc<RefCell<Launcher>>) {
    let controller = gtk::EventControllerKey::new(widget);
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let state = state.clone();
    controller.connect_key_pressed(move |_, keyval, _, _| {
        if keyval == *gdk::keys::constants::Escape {
            state.borrow().window.close();
            true
        } else {
            false
        }
    });
}

fn build_theme_picker(state: &Rc<RefCell<Launcher>>, button: &MenuButton, search: &Entry) {
    let popover = gtk::Popover::new(Some(button));
    popover.set_widget_name("theme-menu");
    popover.set_modal(false);
    attach_escape_controller(button, state);
    attach_escape_controller(&popover, state);
    let escape_state = state.clone();
    popover.connect_key_press_event(move |_, event| close_on_escape(&escape_state, event));
    let focus_search = search.clone();
    popover.connect_closed(move |_| focus_search.grab_focus());
    let menu = gtk::Box::new(Orientation::Vertical, 4);
    menu.set_widget_name("theme-menu-inner");
    attach_escape_controller(&menu, state);
    let menu_escape_state = state.clone();
    menu.connect_key_press_event(move |_, event| close_on_escape(&menu_escape_state, event));
    let eyebrow = Label::new(Some("APPEARANCE"));
    eyebrow.set_xalign(0.0);
    eyebrow.style_context().add_class("theme-eyebrow");
    menu.pack_start(&eyebrow, false, false, 0);
    for theme in THEMES {
        let row = Button::new();
        row.set_widget_name(theme.id);
        row.style_context().add_class("theme-row");
        attach_escape_controller(&row, state);
        let inner = gtk::Box::new(Orientation::Horizontal, 10);
        let swatch = Label::new(None);
        swatch.set_widget_name(&format!("theme-swatch-{}", theme.id));
        swatch.style_context().add_class("theme-swatch");
        swatch.set_size_request(14, 14);
        let name = Label::new(Some(theme.title));
        name.set_xalign(0.0);
        name.set_hexpand(true);
        name.style_context().add_class("theme-name");
        let mark = Label::new(Some(""));
        mark.style_context().add_class("theme-check");
        inner.pack_start(&swatch, false, false, 0);
        inner.pack_start(&name, true, true, 0);
        inner.pack_start(&mark, false, false, 0);
        row.add(&inner);
        let row_escape_state = state.clone();
        row.connect_key_press_event(move |_, event| close_on_escape(&row_escape_state, event));
        let row_state = state.clone();
        let row_popover = popover.clone();
        let theme_id = theme.id;
        row.connect_clicked(move |_| {
            apply_theme(&row_state, theme_id);
            row_popover.popdown();
        });
        menu.pack_start(&row, false, false, 0);
        state.borrow_mut().theme_rows.push((row, mark.clone()));
    }
    let hint = Label::new(Some("Ctrl+T cycle  ·  Ctrl+R refresh"));
    hint.set_xalign(0.0);
    hint.style_context().add_class("theme-hint");
    menu.pack_start(&hint, false, false, 0);
    menu.set_can_focus(true);
    menu.show_all();
    popover.add(&menu);
    popover.set_can_focus(true);
    let focus_menu = menu.clone();
    popover.connect_show(move |_| {
        let menu = focus_menu.clone();
        glib::idle_add_local_once(move || {
            menu.grab_focus();
        });
    });
    button.set_popover(Some(&popover));
    let current = state.borrow().config.theme.clone();
    sync_theme_rows(state, &current);
}

#[allow(non_upper_case_globals)]
fn on_key(state: &Rc<RefCell<Launcher>>, event: &gdk::EventKey) -> glib::Propagation {
    use gdk::keys::constants::{r, t, Down, End, Escape, Home, KP_Enter, Return, Up};
    if event.state().contains(gdk::ModifierType::CONTROL_MASK) {
        match event.keyval() {
            r => {
                refresh_apps(state);
                return glib::Propagation::Stop;
            }
            t => {
                cycle_theme(state);
                return glib::Propagation::Stop;
            }
            _ => {}
        }
    }
    match event.keyval() {
        Up => {
            move_selection(state, -1);
            glib::Propagation::Stop
        }
        Down => {
            move_selection(state, 1);
            glib::Propagation::Stop
        }
        Home => {
            select_index(state, 0);
            glib::Propagation::Stop
        }
        End => {
            let last = state.borrow().filtered.len().saturating_sub(1);
            select_index(state, last);
            glib::Propagation::Stop
        }
        Return | KP_Enter => {
            launch_selected(state);
            glib::Propagation::Stop
        }
        Escape => {
            state.borrow().window.close();
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    }
}

fn section_row(title: &str) -> ListBoxRow {
    let row = ListBoxRow::new();
    row.style_context().add_class("section-row");
    let label = Label::new(Some(title));
    label.set_xalign(0.0);
    label.style_context().add_class("section-label");
    row.add(&label);
    row
}

fn render(state: &Rc<RefCell<Launcher>>, query: &str) {
    let mut launcher = state.borrow_mut();
    let needle = query
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let mut ranked: Vec<(i32, AppEntry, Vec<usize>)> = Vec::new();
    for app in &launcher.apps {
        if let Some((score, indices)) = score_entry(&needle, app, &launcher.usage) {
            ranked.push((score, app.clone(), indices));
        }
    }
    ranked.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| left.1.name.to_lowercase().cmp(&right.1.name.to_lowercase()))
    });
    ranked.truncate(launcher.config.max_results);
    launcher.filtered = ranked
        .iter()
        .map(|(score, app, indices)| {
            (
                app.clone(),
                if *score > 0 {
                    indices.clone()
                } else {
                    Vec::new()
                },
            )
        })
        .collect();
    launcher.selected = 0;
    launcher.app_rows.clear();
    for child in launcher.list.children() {
        launcher.list.remove(&child);
    }
    if launcher.filtered.is_empty() {
        let row = ListBoxRow::new();
        row.style_context().add_class("app-row");
        let label = Label::new(Some("No matching applications"));
        label.set_widget_name("empty-state");
        label.set_margin_top(18);
        label.set_margin_bottom(18);
        row.add(&label);
        launcher.list.add(&row);
    } else {
        let theme = gtk::IconTheme::default().expect("default icon theme");
        let mut app_rows = Vec::new();
        let total = launcher.filtered.len();
        let favorite_count = 1.min(total);
        if favorite_count > 0 {
            launcher.list.add(&section_row("Favorites"));
        }
        for (index, (app, indices)) in launcher.filtered.iter().enumerate() {
            if index == favorite_count && favorite_count < total {
                launcher.list.add(&section_row("Suggestions"));
            }
            let row = ListBoxRow::new();
            row.style_context().add_class("app-row");
            let container = gtk::Box::new(Orientation::Horizontal, 12);
            let image = gtk::Image::from_pixbuf(load_icon(&theme, &app.icon).as_ref());
            image.set_size_request(28, 28);
            image.set_valign(gtk::Align::Center);
            container.pack_start(&image, false, false, 0);
            let labels = gtk::Box::new(Orientation::Horizontal, 8);
            labels.set_hexpand(true);
            labels.set_valign(gtk::Align::Center);
            let name = Label::new(None);
            name.set_widget_name("app-name");
            name.set_markup(&name_markup(&app.name, indices));
            name.set_xalign(0.0);
            name.set_valign(gtk::Align::Center);
            name.set_ellipsize(pango::EllipsizeMode::End);
            labels.pack_start(&name, false, false, 0);
            if launcher.config.show_descriptions && !app.comment.is_empty() {
                let comment = Label::new(Some(&app.comment));
                comment.set_widget_name("app-comment");
                comment.set_xalign(0.0);
                comment.set_valign(gtk::Align::Center);
                comment.set_hexpand(true);
                comment.set_ellipsize(pango::EllipsizeMode::End);
                labels.pack_start(&comment, true, true, 0);
            }
            container.pack_start(&labels, true, true, 0);
            if !app.kind.is_empty() {
                let kind = Label::new(Some(&app.kind));
                kind.set_widget_name("app-kind");
                kind.set_xalign(1.0);
                kind.set_valign(gtk::Align::Center);
                container.pack_start(&kind, false, false, 0);
            } else if app.terminal {
                let kind = Label::new(Some("Terminal"));
                kind.set_widget_name("app-kind");
                kind.set_xalign(1.0);
                kind.set_valign(gtk::Align::Center);
                container.pack_start(&kind, false, false, 0);
            }
            row.add(&container);
            app_rows.push(row.clone());
            let click_state = state.clone();
            row.connect_button_press_event(move |_, event| {
                if event.button() == 1 {
                    select_index(&click_state, index);
                    launch_selected(&click_state);
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            launcher.list.add(&row);
        }
        launcher.app_rows = app_rows;
    }
    launcher.list.show_all();
    drop(launcher);
    update_selection(state);
}

fn build_ui(app: &gtk::Application) {
    let config = Config::load();
    let theme = find_theme(&config.theme);
    let provider = CssProvider::new();
    provider
        .load_from_data(theme_css(theme).as_bytes())
        .expect("valid launcher css");
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(true);
        settings.set_gtk_icon_theme_name(Some(&config.icon_theme));
    }
    let usage = load_usage();
    let apps = load_apps();

    let window = ApplicationWindow::new(app);
    window.set_title("nocturne launcher");
    window.set_widget_name("launcher");
    window.set_decorated(false);
    window.set_default_size(720, 500);
    window.set_position(gtk::WindowPosition::Center);
    window.set_keep_above(true);
    window.set_skip_taskbar_hint(true);
    window.set_skip_pager_hint(true);
    window.set_type_hint(gdk::WindowTypeHint::Dialog);
    window.set_opacity(0.0);

    let close_action = gio::SimpleAction::new("close", None);
    let close_window = window.clone();
    close_action.connect_activate(move |_, _| close_window.close());
    window.add_action(&close_action);
    app.set_accels_for_action("win.close", &["Escape"]);

    let header = gtk::Box::new(Orientation::Horizontal, 0);
    header.set_size_request(-1, 68);
    header.set_margin_start(24);
    header.set_margin_end(24);
    let search = Entry::new();
    search.set_widget_name("search");
    search.set_hexpand(true);
    search.set_valign(gtk::Align::Center);
    let placeholder = Label::new(Some("Search for anything..."));
    placeholder.set_widget_name("search-placeholder");
    placeholder.set_xalign(0.0);
    placeholder.set_valign(gtk::Align::Center);
    let search_overlay = Overlay::new();
    search_overlay.set_hexpand(true);
    search_overlay.add(&search);
    search_overlay.add_overlay(&placeholder);
    search_overlay.set_overlay_pass_through(&placeholder, true);
    header.pack_start(&search_overlay, true, true, 0);
    let placeholder_state = placeholder.clone();
    search.connect_changed(move |entry| {
        placeholder_state.set_visible(entry.text().is_empty());
    });

    let list = ListBox::new();
    list.set_widget_name("app-list");
    list.set_selection_mode(SelectionMode::None);
    let scroll = ScrolledWindow::builder().build();
    scroll.set_widget_name("app-scroll");
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.add(&list);

    let footer = gtk::Box::new(Orientation::Horizontal, 10);
    footer.set_widget_name("footer");
    footer.set_size_request(-1, 44);
    let footer_time = Label::new(Some(&current_time()));
    footer_time.set_widget_name("footer-time");
    footer_time.set_xalign(0.0);
    footer_time.set_hexpand(true);
    footer_time.set_valign(gtk::Align::Center);
    footer.pack_start(&footer_time, true, true, 0);

    let refresh_button =
        Button::from_icon_name(Some("view-refresh-symbolic"), gtk::IconSize::Button);
    refresh_button.set_widget_name("icon-button");
    refresh_button.set_valign(gtk::Align::Center);
    refresh_button.set_tooltip_text(Some("Refresh applications (Ctrl+R)"));
    footer.pack_start(&refresh_button, false, false, 0);

    let theme_button = MenuButton::new();
    theme_button.set_widget_name("theme-button");
    theme_button.set_valign(gtk::Align::Center);
    theme_button.set_label(find_theme(&config.theme).title);
    theme_button.set_tooltip_text(Some("Theme (Ctrl+T)"));
    footer.pack_start(&theme_button, false, false, 0);

    let hint = Label::new(Some("Enter Open   Esc Close"));
    hint.set_widget_name("footer-hint");
    hint.set_valign(gtk::Align::Center);
    footer.pack_start(&hint, false, false, 0);

    let divider = gtk::Separator::new(Orientation::Horizontal);
    divider.set_widget_name("header-divider");
    let layout = gtk::Box::new(Orientation::Vertical, 0);
    layout.pack_start(&header, false, false, 0);
    layout.pack_start(&divider, false, false, 0);
    layout.pack_start(&scroll, true, true, 0);
    layout.pack_start(&footer, false, false, 0);
    window.add(&layout);

    let state = Rc::new(RefCell::new(Launcher {
        config,
        apps,
        filtered: Vec::new(),
        selected: 0,
        usage,
        window: window.clone(),
        list: list.clone(),
        scroll: scroll.clone(),
        debounce: 0,
        query: String::new(),
        provider,
        theme_rows: Vec::new(),
        theme_button: theme_button.clone(),
        app_rows: Vec::new(),
    }));

    let search_state = state.clone();
    search.connect_changed(move |entry| {
        let query = entry.text().to_string();
        let generation = {
            let mut launcher = search_state.borrow_mut();
            launcher.query = query.clone();
            launcher.debounce += 1;
            launcher.debounce
        };
        let timeout_state = search_state.clone();
        glib::timeout_add_local(Duration::from_millis(45), move || {
            if timeout_state.borrow().debounce == generation {
                render(&timeout_state, &query);
            }
            ControlFlow::Break
        });
    });

    let key_state = state.clone();
    window.connect_key_press_event(move |_, event| on_key(&key_state, event));
    let key_state = state.clone();
    search.connect_key_press_event(move |_, event| on_key(&key_state, event));
    let refresh_state = state.clone();
    refresh_button.connect_clicked(move |_| refresh_apps(&refresh_state));
    let theme_escape_state = state.clone();
    theme_button
        .connect_key_press_event(move |_, event| close_on_escape(&theme_escape_state, event));
    build_theme_picker(&state, &theme_button, &search);

    render(&state, "");
    window.show_all();
    search.grab_focus();

    let clock = footer_time.clone();
    glib::timeout_add_seconds_local(30, move || {
        clock.set_text(&current_time());
        ControlFlow::Continue
    });

    let fade_state = state.clone();
    glib::timeout_add_local(Duration::from_millis(16), move || {
        let launcher = fade_state.borrow();
        let opacity = (launcher.window.opacity() + 0.14).min(1.0);
        launcher.window.set_opacity(opacity);
        if opacity >= 1.0 {
            ControlFlow::Break
        } else {
            ControlFlow::Continue
        }
    });
}

fn main() {
    let app = gtk::Application::builder()
        .application_id("io.instantos.nocturne.launcher")
        .build();
    app.connect_activate(build_ui);
    app.run();
}

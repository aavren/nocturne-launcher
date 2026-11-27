use gtk::glib::{self, ControlFlow, SourceId};
use gtk::prelude::*;
use gtk::{gdk, gio, pango, ApplicationWindow, CssProvider, Entry, Label, ListBox, ListBoxRow};
use gtk::{
    Orientation, PolicyType, ScrolledWindow, SelectionMode, STYLE_PROVIDER_PRIORITY_APPLICATION,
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

const CSS: &str = r#"
#launcher {
    background-color: rgba(28, 32, 40, 0.97);
    border: 1px solid rgba(77, 86, 101, 0.95);
    border-radius: 18px;
    box-shadow: 0 20px 70px rgba(0, 0, 0, 0.55);
}
#search {
    background-color: rgba(53, 59, 71, 0.88);
    color: #E6EAF0;
    border: 1px solid rgba(77, 86, 101, 0.95);
    border-radius: 12px;
    padding: 11px 14px;
    font-family: Inter;
    font-size: 16px;
}
#search:focus { border-color: #9BB4C7; }
#count, #hint {
    color: rgba(200, 207, 216, 0.62);
    font-family: Inter;
    font-size: 11px;
}
#app-scroll { background-color: transparent; border: none; }
.app-row {
    background-color: transparent;
    border-radius: 12px;
    padding: 8px 10px;
    margin: 2px 4px;
    transition: background-color 120ms ease;
}
.app-row.selected { background-color: rgba(65, 73, 87, 0.96); }
.app-name {
    color: #E6EAF0;
    font-family: Inter;
    font-size: 14px;
    font-weight: 600;
}
.app-comment {
    color: rgba(200, 207, 216, 0.68);
    font-family: Inter;
    font-size: 11px;
}
#keycap {
    color: #9BB4C7;
    font-family: Inter;
    font-size: 11px;
    font-weight: bold;
}
"#;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
struct Config {
    icon_theme: String,
    max_results: usize,
    show_descriptions: bool,
    terminal: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            icon_theme: "Adwaita".into(),
            max_results: 40,
            show_descriptions: true,
            terminal: "kitty".into(),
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
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if let Ok(json) = serde_json::to_string_pretty(&config) {
                    let _ = fs::write(path, json);
                }
                config
            }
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
    count: Label,
    debounce: Option<SourceId>,
}

fn home() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn config_home() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
}

fn desktop_dirs() -> Vec<PathBuf> {
    vec![
        home().join(".local/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
    ]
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
            });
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

fn load_icon(theme: &gtk::IconTheme, name: &str) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let size = 40;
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
                return Some(pixbuf);
            }
        } else if let Ok(Some(pixbuf)) =
            theme.load_icon(&candidate, size, gtk::IconLookupFlags::empty())
        {
            return Some(pixbuf);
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
    let rows = launcher.list.children();
    for (index, row) in rows.iter().enumerate() {
        if index == launcher.selected {
            row.style_context().add_class("selected");
        } else {
            row.style_context().remove_class("selected");
        }
    }
    if let Some(row) = rows.get(launcher.selected) {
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

#[allow(non_upper_case_globals)]
fn on_key(state: &Rc<RefCell<Launcher>>, event: &gdk::EventKey) -> glib::Propagation {
    use gdk::keys::constants::{Down, End, Escape, Home, KP_Enter, Return, Up};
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
    for child in launcher.list.children() {
        launcher.list.remove(&child);
    }
    if launcher.filtered.is_empty() {
        let row = ListBoxRow::new();
        row.style_context().add_class("app-row");
        let label = Label::new(Some("No matching applications"));
        label.style_context().add_class("app-comment");
        label.set_margin_top(18);
        label.set_margin_bottom(18);
        row.add(&label);
        launcher.list.add(&row);
    }
    let theme = gtk::IconTheme::default().expect("default icon theme");
    for (index, (app, indices)) in launcher.filtered.iter().enumerate() {
        let row = ListBoxRow::new();
        row.style_context().add_class("app-row");
        let container = gtk::Box::new(Orientation::Horizontal, 12);
        container.set_margin_top(5);
        container.set_margin_bottom(5);
        let image = gtk::Image::from_pixbuf(load_icon(&theme, &app.icon).as_ref());
        image.set_size_request(40, 40);
        let labels = gtk::Box::new(Orientation::Vertical, 2);
        let name = Label::new(None);
        name.set_widget_name("app-name");
        name.set_markup(&name_markup(&app.name, indices));
        name.set_xalign(0.0);
        name.set_ellipsize(pango::EllipsizeMode::End);
        labels.pack_start(&name, false, false, 0);
        if launcher.config.show_descriptions && !app.comment.is_empty() {
            let comment = Label::new(Some(&app.comment));
            comment.set_widget_name("app-comment");
            comment.set_xalign(0.0);
            comment.set_ellipsize(pango::EllipsizeMode::End);
            labels.pack_start(&comment, false, false, 0);
        }
        container.pack_start(&image, false, false, 0);
        container.pack_start(&labels, true, true, 0);
        row.add(&container);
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
    launcher.list.show_all();
    launcher
        .count
        .set_label(&format!("{} apps", launcher.filtered.len()));
    drop(launcher);
    update_selection(state);
}

fn hint(key: &str, label: &str) -> gtk::Box {
    let box_widget = gtk::Box::new(Orientation::Horizontal, 6);
    let key_label = Label::new(Some(key));
    key_label.set_widget_name("keycap");
    let text_label = Label::new(Some(label));
    text_label.set_widget_name("hint");
    box_widget.pack_start(&key_label, false, false, 0);
    box_widget.pack_start(&text_label, false, false, 0);
    box_widget
}

fn build_ui(app: &gtk::Application) {
    let provider = CssProvider::new();
    provider
        .load_from_data(CSS.as_bytes())
        .expect("valid launcher css");
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let config = Config::load();
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_icon_theme_name(Some(&config.icon_theme));
    }
    let usage = load_usage();
    let apps = load_apps();

    let window = ApplicationWindow::new(app);
    window.set_title("nocturne launcher");
    window.set_widget_name("launcher");
    window.set_decorated(false);
    window.set_default_size(760, 560);
    window.set_position(gtk::WindowPosition::Center);
    window.set_keep_above(true);
    window.set_skip_taskbar_hint(true);
    window.set_skip_pager_hint(true);
    window.set_type_hint(gdk::WindowTypeHint::Dialog);

    let header = gtk::Box::new(Orientation::Horizontal, 14);
    header.set_margin_top(18);
    header.set_margin_start(18);
    header.set_margin_end(18);
    header.set_margin_bottom(14);
    let search = Entry::new();
    search.set_widget_name("search");
    search.set_hexpand(true);
    search.set_placeholder_text(Some("Search applications"));
    search.set_icon_from_icon_name(
        gtk::EntryIconPosition::Primary,
        Some("system-search-symbolic"),
    );
    let count = Label::new(None);
    count.set_widget_name("count");
    count.set_valign(gtk::Align::Center);
    header.pack_start(&search, true, true, 0);
    header.pack_end(&count, false, false, 0);

    let list = ListBox::new();
    list.set_widget_name("app-list");
    list.set_selection_mode(SelectionMode::None);
    let scroll = ScrolledWindow::builder().build();
    scroll.set_widget_name("app-scroll");
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.add(&list);

    let footer = gtk::Box::new(Orientation::Horizontal, 18);
    footer.set_margin_top(12);
    footer.set_margin_bottom(14);
    footer.set_margin_start(22);
    footer.pack_start(&hint("↑ ↓", "navigate"), false, false, 0);
    footer.pack_start(&hint("↵", "launch"), false, false, 0);
    footer.pack_start(&hint("esc", "close"), false, false, 0);

    let layout = gtk::Box::new(Orientation::Vertical, 0);
    layout.pack_start(&header, false, false, 0);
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
        count,
        debounce: None,
    }));

    let search_state = state.clone();
    search.connect_changed(move |entry| {
        let query = entry.text().to_string();
        if let Some(source) = search_state.borrow_mut().debounce.take() {
            source.remove();
        }
        let render_state = search_state.clone();
        let source = glib::timeout_add_local(Duration::from_millis(45), move || {
            render(&render_state, &query);
            ControlFlow::Break
        });
        search_state.borrow_mut().debounce = Some(source);
    });

    let key_state = state.clone();
    window.connect_key_press_event(move |_, event| on_key(&key_state, event));
    let key_state = state.clone();
    search.connect_key_press_event(move |_, event| on_key(&key_state, event));

    render(&state, "");
    window.show_all();
    search.grab_focus();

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

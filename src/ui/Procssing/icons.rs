use crate::monitor::ProcessRow;
use eframe::egui;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[derive(Clone)]
struct DesktopIcon {
    display_name: String,
    executable_names: Vec<String>,
    startup_wm_class: Option<String>,
    icon_name: Option<String>,
}

fn desktop_icons() -> &'static Vec<DesktopIcon> {
    static DESKTOP_ICONS: OnceLock<Vec<DesktopIcon>> = OnceLock::new();
    DESKTOP_ICONS.get_or_init(|| {
        let mut icons = Vec::new();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let mut application_dirs = vec![
            home.as_ref()
                .map(|path| path.join(".local/share/applications"))
                .unwrap_or_default(),
            home.as_ref()
                .map(|path| path.join(".local/share/flatpak/exports/share/applications"))
                .unwrap_or_default(),
            PathBuf::from("/var/lib/flatpak/exports/share/applications"),
            PathBuf::from("/var/lib/snapd/desktop/applications"),
            PathBuf::from("/usr/local/share/applications"),
            PathBuf::from("/usr/share/applications"),
        ];
        application_dirs.dedup();
        for applications_dir in application_dirs {
            let Ok(entries) = fs::read_dir(applications_dir) else {
                continue;
            };
            let mut paths = entries
                .flatten()
                .map(|entry| entry.path())
                .collect::<Vec<_>>();
            paths.sort();
            for path in paths {
                if path.extension().and_then(|value| value.to_str()) != Some("desktop") {
                    continue;
                }
                let Ok(contents) = fs::read_to_string(path) else {
                    continue;
                };
                if let Some(icon) = parse_desktop_entry(&contents) {
                    icons.push(icon);
                }
            }
        }
        icons
    })
}

fn parse_desktop_entry(contents: &str) -> Option<DesktopIcon> {
    let mut display_name = None;
    let mut icon_name = None;
    let mut startup_wm_class = None;
    let mut executable_names = Vec::new();
    for line in contents.lines() {
        if let Some(value) = line.strip_prefix("Name=") {
            if !value.trim().is_empty() {
                display_name = Some(value.trim().to_owned());
            }
        } else if let Some(value) = line.strip_prefix("Icon=") {
            if !value.trim().is_empty() {
                icon_name = Some(value.trim().to_owned());
            }
        } else if let Some(value) = line.strip_prefix("StartupWMClass=") {
            if !value.trim().is_empty() {
                startup_wm_class = Some(value.trim().to_lowercase());
            }
        } else if let Some(value) = line.strip_prefix("Exec=") {
            executable_names.extend(desktop_exec_candidates(value));
        } else if let Some(value) = line.strip_prefix("TryExec=") {
            executable_names.extend(desktop_exec_candidates(value));
        }
    }

    Some(DesktopIcon {
        display_name: display_name?,
        executable_names: if executable_names.is_empty() && startup_wm_class.is_none() {
            return None;
        } else {
            executable_names.sort();
            executable_names.dedup();
            executable_names
        },
        startup_wm_class,
        icon_name,
    })
}

fn desktop_exec_candidates(exec: &str) -> Vec<String> {
    let tokens = tokenize_desktop_exec(exec);
    if tokens.is_empty() {
        return Vec::new();
    }

    let first = tokens[0].rsplit('/').next().unwrap_or(&tokens[0]);
    let mut candidates = Vec::new();
    if first == "env" {
        if let Some(command) = tokens.iter().skip(1).find(|token| {
            !token.starts_with('-') && !token.contains('=') && !token.starts_with('%')
        }) {
            add_executable_candidate(&mut candidates, command);
        }
    } else if first == "flatpak" {
        for token in &tokens {
            if let Some(command) = token.strip_prefix("--command=") {
                add_executable_candidate(&mut candidates, command);
            }
        }
        if let Some(app_id) = tokens
            .iter()
            .skip(2)
            .find(|token| !token.starts_with('-') && !token.starts_with('%') && token.contains('.'))
        {
            add_executable_candidate(&mut candidates, app_id);
        }
    } else if first == "snap" {
        if let Some(app_name) = tokens
            .iter()
            .skip(1)
            .find(|token| token.as_str() != "run" && !token.starts_with('-'))
        {
            add_executable_candidate(&mut candidates, app_name);
        }
    } else if first == "gtk-launch" {
        if let Some(app_name) = tokens.get(1) {
            add_executable_candidate(&mut candidates, app_name);
        }
    } else {
        add_executable_candidate(&mut candidates, &tokens[0]);
    }
    candidates
}

fn tokenize_desktop_exec(exec: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut token = String::new();
    let mut quoted = false;
    let mut escaped = false;

    for character in exec.chars() {
        if escaped {
            token.push(character);
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == '"' {
            quoted = !quoted;
        } else if character.is_whitespace() && !quoted {
            if !token.is_empty() {
                tokens.push(std::mem::take(&mut token));
            }
        } else {
            token.push(character);
        }
    }
    if escaped {
        token.push('\\');
    }
    if !token.is_empty() {
        tokens.push(token);
    }
    tokens
}

fn add_executable_candidate(candidates: &mut Vec<String>, value: &str) {
    let value = value.rsplit('/').next().unwrap_or(value);
    if !value.is_empty() && !value.starts_with('%') {
        candidates.push(value.to_lowercase());
    }
}

pub(super) fn process_icon(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    process: &ProcessRow,
    icon_paths: &mut std::collections::HashMap<(u32, u64), Option<PathBuf>>,
    icon_textures: &mut std::collections::HashMap<(u32, u64), Option<egui::TextureHandle>>,
    icon_size: f32,
) {
    let key = (process.pid, process.started_at);
    let texture = if let Some(texture) = icon_textures.get(&key) {
        texture.clone()
    } else {
        let path = icon_paths
            .entry(key)
            .or_insert_with(|| resolve_process_icon_path(&process.name, &process.executable))
            .clone();
        let texture = path
            .as_deref()
            .and_then(|path| load_process_icon(ctx, key, path));
        icon_textures.insert(key, texture.clone());
        texture
    };

    let (rect, _) = ui.allocate_exact_size(egui::vec2(icon_size, icon_size), egui::Sense::hover());
    if let Some(texture) = texture {
        ui.painter().image(
            texture.id(),
            rect.shrink((icon_size * 0.1).max(3.0)),
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    } else {
        let initial = process
            .name
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        ui.painter().rect_filled(
            rect.shrink(4.0),
            egui::Rounding::same(7.0),
            egui::Color32::from_rgb(38, 53, 72),
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            initial,
            egui::FontId::proportional(icon_size * 0.4),
            egui::Color32::from_rgb(172, 205, 236),
        );
    }
}

fn load_process_icon(
    ctx: &egui::Context,
    key: (u32, u64),
    path: &Path,
) -> Option<egui::TextureHandle> {
    let image = match path.extension().and_then(|value| value.to_str()) {
        Some("png" | "PNG" | "ico" | "ICO") => {
            let bytes = fs::read(path).ok()?;
            let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw())
        }
        Some("svg" | "SVG") => load_svg_icon(path)?,
        _ => return None,
    };
    Some(ctx.load_texture(
        format!("process-icon-{}-{}", key.0, key.1),
        image,
        egui::TextureOptions::LINEAR,
    ))
}

fn load_svg_icon(path: &Path) -> Option<egui::ColorImage> {
    let bytes = fs::read(path).ok()?;
    rasterize_svg_icon(&bytes)
}

fn rasterize_svg_icon(bytes: &[u8]) -> Option<egui::ColorImage> {
    let tree = resvg::usvg::Tree::from_data(bytes, &resvg::usvg::Options::default()).ok()?;
    let size = tree.size();
    let width = size.width();
    let height = size.height();
    if width <= 0.0 || height <= 0.0 {
        return None;
    }

    let mut pixmap = resvg::tiny_skia::Pixmap::new(96, 96)?;
    let scale = (96.0 / width).min(96.0 / height);
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let size = [pixmap.width() as usize, pixmap.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        pixmap.data(),
    ))
}

fn resolve_process_icon_path(name: &str, executable: &str) -> Option<PathBuf> {
    let executable_name = Path::new(executable)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(name)
        .to_lowercase();
    let process_name = name.to_lowercase();

    let desktop_icon = desktop_icons()
        .iter()
        .find(|entry| {
            entry.executable_names.iter().any(|candidate| {
                process_icon_name_matches(candidate, &executable_name, &process_name)
            }) || entry.startup_wm_class.as_deref().is_some_and(|class| {
                process_icon_name_matches(class, &executable_name, &process_name)
            })
        })
        .and_then(|entry| entry.icon_name.clone());

    for candidate in [desktop_icon, Some(executable_name), Some(process_name)]
        .into_iter()
        .flatten()
    {
        if candidate.is_empty() {
            continue;
        }
        if candidate.starts_with('/') {
            let path = PathBuf::from(&candidate);
            if path.is_file() {
                return Some(path);
            }
        }
        if let Some(path) = find_theme_icon(&candidate) {
            return Some(path);
        }
    }
    None
}

fn find_theme_icon(icon_name: &str) -> Option<PathBuf> {
    let icon_path = Path::new(icon_name);
    if icon_path.is_absolute() && icon_path.is_file() {
        return Some(icon_path.to_path_buf());
    }
    if icon_path.extension().is_some() && icon_path.is_file() {
        return Some(icon_path.to_path_buf());
    }

    for root in ["/usr/share/pixmaps", "/usr/local/share/pixmaps"] {
        for extension in ["png", "ico", "svg"] {
            let path = Path::new(root).join(format!("{icon_name}.{extension}"));
            if path.is_file() {
                return Some(path);
            }
        }
    }

    for root in ["/usr/share/icons", "/usr/local/share/icons"] {
        let hicolor = Path::new(root).join("hicolor");
        let Ok(sizes) = fs::read_dir(&hicolor) else {
            continue;
        };
        let mut size_dirs = sizes
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect::<Vec<_>>();
        size_dirs.sort_by_key(|path| {
            path.file_name()
                .and_then(|value| value.to_str())
                .and_then(|value| value.split('x').next())
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0)
        });
        size_dirs.reverse();
        for size_dir in size_dirs {
            for app_dir in ["apps", "applications"] {
                for extension in ["png", "ico", "svg"] {
                    let path = size_dir
                        .join(app_dir)
                        .join(format!("{icon_name}.{extension}"));
                    if path.is_file() {
                        return Some(path);
                    }
                }
            }
        }
    }
    None
}

pub(super) fn application_display_name(process: &ProcessRow) -> Option<String> {
    matching_desktop_icon(process).map(|entry| entry.display_name.clone())
}

pub(super) fn is_main_application_process(process: &ProcessRow) -> bool {
    matching_desktop_icon(process).is_some() && !is_helper_process(&process.command)
}

fn is_helper_process(command: &str) -> bool {
    command.split_whitespace().any(|argument| {
        argument.starts_with("--type=")
            || argument.starts_with("--utility-sub-type=")
            || argument == "--crashpad-handler"
            || argument == "--extension-process"
            || argument == "--gpu-process"
    })
}

fn matching_desktop_icon(process: &ProcessRow) -> Option<&'static DesktopIcon> {
    desktop_icons()
        .iter()
        .find(|entry| desktop_entry_matches_process(entry, process))
}

fn desktop_entry_matches_process(entry: &DesktopIcon, process: &ProcessRow) -> bool {
    let process_name = process.name.to_lowercase();
    let executable_name = Path::new(&process.executable)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(&process_name)
        .to_lowercase();
    entry
        .executable_names
        .iter()
        .any(|candidate| candidate == &process_name || candidate == &executable_name)
        || entry
            .startup_wm_class
            .as_deref()
            .is_some_and(|class| class == process_name || class == executable_name)
}

fn process_icon_name_matches(candidate: &str, executable_name: &str, process_name: &str) -> bool {
    candidate == executable_name || candidate == process_name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_icon_matching_is_exact_to_avoid_attributing_helpers() {
        assert!(process_icon_name_matches("firefox", "firefox", "firefox"));
        assert!(process_icon_name_matches("code", "code", "code"));
        assert!(process_icon_name_matches("discord", "discord", "discord"));
        assert!(!process_icon_name_matches(
            "discord",
            "thunderbird",
            "discord:sh3"
        ));
    }

    #[test]
    fn desktop_entry_fixture_exposes_display_name_and_executable() {
        let entry = parse_desktop_entry(
            "[Desktop Entry]\nName=Text Editor\nExec=gnome-text-editor %U\nIcon=org.gnome.TextEditor\n",
        )
        .unwrap();
        assert_eq!(entry.display_name, "Text Editor");
        assert_eq!(entry.executable_names, ["gnome-text-editor"]);
        assert_eq!(entry.icon_name.as_deref(), Some("org.gnome.TextEditor"));
        let process = ProcessRow {
            pid: 3,
            name: "gnome-text-editor".to_owned(),
            cpu: 0.0,
            memory: 0,
            virtual_memory: 0,
            read_bytes_per_second: 0.0,
            written_bytes_per_second: 0.0,
            status: "Running".to_owned(),
            executable: "/usr/bin/gnome-text-editor".to_owned(),
            command: "gnome-text-editor".to_owned(),
            started_at: 1,
        };
        assert!(desktop_entry_matches_process(&entry, &process));

        let no_icon =
            parse_desktop_entry("[Desktop Entry]\nName=Sample App\nExec=sample-app\n").unwrap();
        assert_eq!(no_icon.display_name, "Sample App");
        assert_eq!(no_icon.icon_name, None);
    }

    #[test]
    fn desktop_entries_match_wrapped_commands_and_window_classes() {
        let env_entry = parse_desktop_entry(
            "[Desktop Entry]\nName=Text Editor\nExec=env GTK_USE_PORTAL=1 \"/opt/Text Editor/bin/editor\" %U\nIcon=text-editor\n",
        )
        .unwrap();
        assert_eq!(env_entry.executable_names, ["editor"]);
        assert!(desktop_entry_matches_process(
            &env_entry,
            &process_fixture("editor", "/opt/Text Editor/bin/editor")
        ));

        let flatpak_entry = parse_desktop_entry(
            "[Desktop Entry]\nName=Example App\nExec=flatpak run --command=example org.example.App\n",
        )
        .unwrap();
        assert_eq!(
            flatpak_entry.executable_names,
            ["example", "org.example.app"]
        );
        assert!(desktop_entry_matches_process(
            &flatpak_entry,
            &process_fixture("example", "/app/bin/example")
        ));

        let snap_entry =
            parse_desktop_entry("[Desktop Entry]\nName=Firefox\nExec=snap run firefox\n").unwrap();
        assert_eq!(snap_entry.executable_names, ["firefox"]);
        assert!(desktop_entry_matches_process(
            &snap_entry,
            &process_fixture("firefox", "/snap/firefox/current/usr/lib/firefox/firefox")
        ));

        let class_entry = parse_desktop_entry(
            "[Desktop Entry]\nName=Code Editor\nStartupWMClass=Code\nIcon=code\n",
        )
        .unwrap();
        assert_eq!(class_entry.startup_wm_class.as_deref(), Some("code"));
        assert!(class_entry.executable_names.is_empty());
        assert!(desktop_entry_matches_process(
            &class_entry,
            &process_fixture("Code", "/opt/code/code")
        ));
    }

    #[test]
    fn svg_application_icons_are_rasterized_for_the_ui() {
        let icon = rasterize_svg_icon(
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32" fill="#ff0000"/></svg>"##,
        )
        .unwrap();
        assert_eq!(icon.size, [96, 96]);
        assert!(icon.pixels.iter().any(|pixel| pixel.a() > 0));
    }

    fn process_fixture(name: &str, executable: &str) -> ProcessRow {
        ProcessRow {
            pid: 3,
            name: name.to_owned(),
            cpu: 0.0,
            memory: 0,
            virtual_memory: 0,
            read_bytes_per_second: 0.0,
            written_bytes_per_second: 0.0,
            status: "Running".to_owned(),
            executable: executable.to_owned(),
            command: executable.to_owned(),
            started_at: 1,
        }
    }

    #[test]
    fn helper_process_flags_exclude_child_workers_from_app_history() {
        assert!(is_helper_process(
            "/usr/lib/discord/Discord --type=renderer --lang=en"
        ));
        assert!(!is_helper_process("/usr/lib/discord/Discord --no-sandbox"));
    }
}

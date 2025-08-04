use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
    str::FromStr,
};

use freedesktop_file_parser::{ApplicationFields, DesktopFile, EntryType, IconString};
use walkdir::WalkDir;

use crate::window::wayland::wlr_foreign_toplevel::handle::ToplevelInfo;

#[derive(Clone, Debug)]
pub struct AppData {
    pub id: String,
    pub icon: Option<IconString>,
    pub name: String,
    pub app: ApplicationFields,
    pub desktop: DesktopFile,
    pub pinned: bool,
    pub last_focused: Option<usize>,
    pub windows: Vec<ToplevelInfo>,
}

impl PartialEq for AppData {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.windows == other.windows
            && self.name == other.name
            && self.pinned == other.pinned
            && self.last_focused == other.last_focused
    }
}

impl AppData {
    pub fn from_app_id(app_id: String) -> Option<Self> {
        let local_path = &format!(
            "{}/.local/share/applications",
            dirs::home_dir().unwrap().to_string_lossy().to_string()
        );
        let data_dirs = vec![Path::new("/usr/share/applications"), Path::new(local_path)];

        for dir in data_dirs {
            for file in WalkDir::new(dir) {
                let file = match file {
                    Ok(f) => f,
                    Err(_) => continue,
                };
                let filename = file.file_name().to_str().unwrap().to_string();
                if !filename.contains(".desktop") {
                    continue;
                }
                if filename.to_lowercase() == format!("{}.desktop", app_id.to_lowercase()) {
                    let contents = match fs::read_to_string(file.path()) {
                        Ok(s) => s,
                        Err(_) => continue,
                    };
                    let Ok(desktop) = freedesktop_file_parser::parse(&contents) else {
                        continue;
                    };

                    let EntryType::Application(app) = desktop.entry.entry_type.clone() else {
                        continue;
                    };
                    return Some(Self {
                        id: app_id.to_lowercase(),
                        icon: desktop.entry.icon.clone(),
                        name: desktop.entry.name.default.clone(),
                        app,
                        desktop: desktop.clone(),
                        pinned: false,
                        last_focused: None,
                        windows: vec![],
                    });
                }
            }
        }
        None
    }

    pub fn launch(&self) -> Result<(), Box<dyn Error>> {
        let exec = self.app.exec.clone();
        if let Some(exec) = exec {
            let exec = exec.clone().replace("%F", "").replace("%U", "");
            let exec_split: Vec<&str> = exec.trim().split(" ").collect();
            let program = exec_split.get(0);
            let args = exec_split.get(1..exec_split.len());
            if let Some(program) = program {
                _ = Command::new(program)
                    .current_dir(dirs::home_dir().unwrap())
                    .args(args.unwrap_or_default())
                    .spawn();
            }
        }
        Ok(())
    }
}

pub fn get_icon_path(icon: String) -> Option<PathBuf> {
    if icon.contains("/") {
        Some(PathBuf::from_str(&icon).unwrap())
    } else {
        get_icon_path_from_xdgicon(icon)
    }
}

static ICONS_SIZE: &[&str] = &["256x256", "128x128"];

static THEMES_LIST: &[&str] = &["breeze", "Adwaita", "Qogir"];

fn get_icon_path_from_xdgicon(icon: String) -> Option<PathBuf> {
    for themes in THEMES_LIST {
        let iconpath = xdg::BaseDirectories::with_prefix(format!("icons/{themes}/apps/48"));
        if let Some(iconpath) = iconpath.find_data_file(format!("{icon}.svg")) {
            return Some(iconpath);
        }
        let iconpath = xdg::BaseDirectories::with_prefix(format!("icons/{themes}/apps/64"));
        if let Some(iconpath) = iconpath.find_data_file(format!("{icon}.svg")) {
            return Some(iconpath);
        }
    }
    let scalable_icon_path = xdg::BaseDirectories::with_prefix("icons/hicolor/scalable/apps");
    if let Some(iconpath) = scalable_icon_path.find_data_file(format!("{icon}.svg")) {
        return Some(iconpath);
    }
    for prefix in ICONS_SIZE {
        let iconpath = xdg::BaseDirectories::with_prefix(format!("icons/hicolor/{prefix}/apps"));
        if let Some(iconpath) = iconpath.find_data_file(format!("{icon}.png")) {
            return Some(iconpath);
        }
    }
    let pixmappath = xdg::BaseDirectories::with_prefix("pixmaps");
    if let Some(iconpath) = pixmappath.find_data_file(format!("{icon}.svg")) {
        return Some(iconpath);
    }
    if let Some(iconpath) = pixmappath.find_data_file(format!("{icon}.png")) {
        return Some(iconpath);
    }
    None
}

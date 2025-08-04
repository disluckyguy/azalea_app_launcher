use std::{error::Error, fs, path::Path};

use serde::{Deserialize, Serialize};

use crate::app_data::AppData;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub pinned: Vec<String>,
}

impl Config {
    pub fn load() -> Result<Self, Box<dyn Error>> {
        let config_dir = dirs::home_dir()
            .ok_or("no home dir")?
            .join(Path::new(".config/azalea/configs"));
        let config_file = config_dir.join(Path::new("azalea-app-launcher.toml"));
        if Path::new(&config_dir).exists() {
            if config_file.exists() {
                let toml = fs::read_to_string(config_file)?;
                let config: Config = toml::from_str(&toml).unwrap_or(Config::default());
                return Ok(config);
            } else {
                fs::write(
                    config_file,
                    toml::to_string_pretty(&Config::default()).unwrap(),
                )?;
                return Ok(Config::default());
            }
        } else {
            fs::create_dir_all(&config_dir).expect("failed to create directory");
            fs::write(&config_file, toml::to_string_pretty(&Config::default())?)?;
            Ok(Config::default().clone())
        }
    }

    pub fn pinned_apps(&self) -> Vec<AppData> {
        self.pinned
            .iter()
            .filter_map(|id| AppData::from_app_id(id.clone()))
            .collect()
    }
}

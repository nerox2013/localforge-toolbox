use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

/// Configuration persistante de LocalForge Toolbox (`config.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub default_export_dir: PathBuf,
    pub language: String,
    pub notifications_enabled: bool,
    pub planner_buffer_percent: u8,
}

impl AppConfig {
    pub fn default_with_export_dir(export_dir: PathBuf) -> Self {
        Self {
            theme: ThemeMode::Dark,
            default_export_dir: export_dir,
            language: "fr".to_string(),
            notifications_enabled: true,
            planner_buffer_percent: 20,
        }
    }

    /// Charge `config.json`, ou crée la configuration par défaut si absente.
    pub fn load_or_default(config_path: &Path, default_export_dir: PathBuf) -> Result<Self> {
        if config_path.exists() {
            let content = fs::read_to_string(config_path)
                .with_context(|| format!("Lecture de la config impossible: {:?}", config_path))?;
            let cfg: AppConfig = serde_json::from_str(&content)
                .with_context(|| format!("JSON invalide dans {:?}", config_path))?;
            Ok(cfg)
        } else {
            let cfg = Self::default_with_export_dir(default_export_dir);
            cfg.save(config_path)?;
            Ok(cfg)
        }
    }

    pub fn save(&self, config_path: &Path) -> Result<()> {
        if let Some(parent) = config_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(config_path, json)
            .with_context(|| format!("Écriture de la config impossible: {:?}", config_path))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn config_roundtrip_persists_settings() {
        let dir = tempdir().expect("temp dir");
        let cfg_path = dir.path().join("config.json");
        let export_dir = dir.path().join("exports");

        let mut cfg = AppConfig::load_or_default(&cfg_path, export_dir.clone()).expect("load");
        assert_eq!(cfg.theme, ThemeMode::Dark);
        assert_eq!(cfg.language, "fr");
        assert!(cfg.notifications_enabled);

        cfg.theme = ThemeMode::Light;
        cfg.notifications_enabled = false;
        cfg.planner_buffer_percent = 25;
        cfg.save(&cfg_path).expect("save");

        let reloaded = AppConfig::load_or_default(&cfg_path, export_dir).expect("reload");
        assert_eq!(reloaded.theme, ThemeMode::Light);
        assert!(!reloaded.notifications_enabled);
        assert_eq!(reloaded.planner_buffer_percent, 25);
    }
}

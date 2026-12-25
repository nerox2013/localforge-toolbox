use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Mode d'exécution détecté au démarrage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppMode {
    /// Un fichier `portable.flag` ou `.portable` existe à côté de l'exécutable.
    Portable,
    /// Installation standard utilisant `%APPDATA%/LocalForge` (ou XDG data dir sous Linux).
    Installed,
}

impl AppMode {
    pub fn label_fr(&self) -> &'static str {
        match self {
            AppMode::Portable => "PORTABLE",
            AppMode::Installed => "INSTALLÉ",
        }
    }
}

/// Chemins résolus pour la base de données, la configuration, les exports et les logs.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub mode: AppMode,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub config_path: PathBuf,
    pub exports_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppPaths {
    /// Détecte automatiquement le mode Portable vs Installé depuis l'exécutable courant.
    pub fn detect() -> Result<Self> {
        let exe_path =
            std::env::current_exe().context("Impossible de déterminer le chemin de l'exécutable")?;
        let exe_dir = exe_path
            .parent()
            .context("Impossible de déterminer le dossier parent de l'exécutable")?;

        let installed_base = directories::BaseDirs::new()
            .map(|d| d.config_dir().join("LocalForge"))
            .unwrap_or_else(|| exe_dir.join("data"));

        Self::resolve_from_dirs(exe_dir, &installed_base)
    }

    /// Résout les chemins à partir d'un dossier d'exécutable et d'un dossier installé de repli.
    /// Méthode pure facilitant les tests unitaires sans toucher au système réel.
    pub fn resolve_from_dirs(exe_dir: &Path, installed_dir: &Path) -> Result<Self> {
        let is_portable =
            exe_dir.join("portable.flag").exists() || exe_dir.join(".portable").exists();

        let (mode, data_dir) = if is_portable {
            (AppMode::Portable, exe_dir.join("data"))
        } else {
            (AppMode::Installed, installed_dir.to_path_buf())
        };

        let exports_dir = data_dir.join("exports");
        let logs_dir = data_dir.join("logs");
        let db_path = data_dir.join("localforge.db");
        let config_path = data_dir.join("config.json");

        fs::create_dir_all(&data_dir)
            .with_context(|| format!("Création du dossier de données impossible: {:?}", data_dir))?;
        fs::create_dir_all(&exports_dir)
            .with_context(|| format!("Création du dossier exports impossible: {:?}", exports_dir))?;
        fs::create_dir_all(&logs_dir)
            .with_context(|| format!("Création du dossier logs impossible: {:?}", logs_dir))?;

        Ok(Self {
            mode,
            data_dir,
            db_path,
            config_path,
            exports_dir,
            logs_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn detects_portable_mode_with_portable_flag() {
        let exe_tmp = tempdir().expect("temp exe dir");
        let installed_tmp = tempdir().expect("temp installed dir");
        fs::write(exe_tmp.path().join("portable.flag"), b"").expect("write flag");

        let paths = AppPaths::resolve_from_dirs(exe_tmp.path(), installed_tmp.path())
            .expect("resolve paths");

        assert_eq!(paths.mode, AppMode::Portable);
        assert_eq!(paths.data_dir, exe_tmp.path().join("data"));
        assert_eq!(paths.db_path, exe_tmp.path().join("data").join("localforge.db"));
        assert!(paths.exports_dir.exists());
        assert!(paths.logs_dir.exists());
    }

    #[test]
    fn detects_portable_mode_with_dot_portable() {
        let exe_tmp = tempdir().expect("temp exe dir");
        let installed_tmp = tempdir().expect("temp installed dir");
        fs::write(exe_tmp.path().join(".portable"), b"").expect("write flag");

        let paths = AppPaths::resolve_from_dirs(exe_tmp.path(), installed_tmp.path())
            .expect("resolve paths");

        assert_eq!(paths.mode, AppMode::Portable);
        assert_eq!(paths.data_dir, exe_tmp.path().join("data"));
    }

    #[test]
    fn detects_installed_mode_without_flag() {
        let exe_tmp = tempdir().expect("temp exe dir");
        let installed_tmp = tempdir().expect("temp installed dir");

        let paths = AppPaths::resolve_from_dirs(exe_tmp.path(), installed_tmp.path())
            .expect("resolve paths");

        assert_eq!(paths.mode, AppMode::Installed);
        assert_eq!(paths.data_dir, installed_tmp.path());
        assert_eq!(paths.db_path, installed_tmp.path().join("localforge.db"));
    }
}

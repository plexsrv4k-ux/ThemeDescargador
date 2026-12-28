use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub clave_tmdb: String,
    pub segundos: u32,
    pub carpeta: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self { clave_tmdb: String::new(), segundos: 60, carpeta: None }
    }
}

fn ruta() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("ThemeDescargador").join("config.json"))
}

impl Config {
    pub fn cargar() -> Self {
        ruta()
            .and_then(|r| std::fs::read(r).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn guardar(&self) -> Result<(), String> {
        let r = ruta().ok_or("No se encontró la carpeta de configuración")?;
        std::fs::create_dir_all(r.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(r, serde_json::to_vec_pretty(self).unwrap()).map_err(|e| e.to_string())
    }
}

//! Lectura de carpetas: encuentra las series y extrae título, año e identificador.
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq)]
pub enum Id {
    Tmdb(String),
    Tvdb(String),
    Imdb(String),
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Id::Tmdb(n) => write!(f, "tmdb {n}"),
            Id::Tvdb(n) => write!(f, "tvdb {n}"),
            Id::Imdb(n) => write!(f, "imdb {n}"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Serie {
    pub ruta: PathBuf,
    pub carpeta: String,
    pub titulo: String,
    pub anio: Option<String>,
    pub id: Option<Id>,
    pub tiene_tema: bool,
}

static RE_ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[\{\[\(](?:(tmdb|tvdb)(?:id)?[-=](\d+)|imdb(?:id)?[-=](tt\d+))[\}\]\)]").unwrap()
});
static RE_ANIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(((?:19|20)\d{2})(?:-(?:\d{4})?)?\)").unwrap());
static RE_TEMPORADA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(season|temporada|specials|especiales|s)\s*\d*$").unwrap());

pub fn leer_nombre(nombre: &str) -> (String, Option<String>, Option<Id>) {
    let id = RE_ID.captures(nombre).map(|c| match (c.get(1), c.get(2), c.get(3)) {
        (Some(t), Some(n), _) if t.as_str().eq_ignore_ascii_case("tmdb") => Id::Tmdb(n.as_str().into()),
        (Some(_), Some(n), _) => Id::Tvdb(n.as_str().into()),
        (_, _, tt) => Id::Imdb(tt.map_or(String::new(), |m| m.as_str().to_lowercase())),
    });
    let anio = RE_ANIO.captures(nombre).map(|c| c[1].to_string());
    let fin = [RE_ANIO.find(nombre).map(|m| m.start()), RE_ID.find(nombre).map(|m| m.start()), nombre.find('[')]
        .into_iter()
        .flatten()
        .filter(|&i| i > 0)
        .min()
        .unwrap_or(nombre.len());
    (nombre[..fin].trim().to_string(), anio, id)
}

fn subcarpetas(ruta: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(ruta)?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .filter(|p| !nombre_de(p).starts_with(['.', '$']))
        .collect();
    v.sort();
    Ok(v)
}

fn nombre_de(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Jellyfin acepta theme.* y la carpeta theme-music; si ya existe algo, no se toca.
pub fn ya_tiene_tema(ruta: &Path) -> bool {
    ["mp3", "flac", "m4a", "ogg", "wav", "opus"].iter().any(|x| ruta.join(format!("theme.{x}")).exists())
        || ruta.join("theme-music").is_dir()
}

fn crear(ruta: &Path) -> Serie {
    let carpeta = nombre_de(ruta);
    let (titulo, anio, id) = leer_nombre(&carpeta);
    Serie { ruta: ruta.to_path_buf(), titulo, anio, id, tiene_tema: ya_tiene_tema(ruta), carpeta }
}

/// Busca series en la carpeta elegida y hasta 3 niveles de categorías por debajo.
pub fn buscar_series(raiz: &Path, parar: &AtomicBool) -> Result<Vec<Serie>, String> {
    std::fs::read_dir(raiz).map_err(|e| format!("No se puede leer la carpeta: {e}"))?;
    let mut salida = Vec::new();
    recorrer(raiz, 0, parar, &mut salida);
    Ok(salida)
}

fn recorrer(ruta: &Path, nivel: u8, parar: &AtomicBool, salida: &mut Vec<Serie>) {
    if parar.load(Ordering::Relaxed) {
        return;
    }
    let (_, anio, id) = leer_nombre(&nombre_de(ruta));
    if id.is_some() || (nivel > 0 && anio.is_some()) {
        salida.push(crear(ruta));
        return;
    }
    let Ok(hijas) = subcarpetas(ruta) else { return };
    if hijas.iter().any(|h| RE_TEMPORADA.is_match(&nombre_de(h))) {
        salida.push(crear(ruta));
    } else if nivel < 3 {
        for h in hijas {
            recorrer(&h, nivel + 1, parar, salida);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres() {
        let (t, a, i) = leer_nombre("¡Hola! Sandybell (1981) {tvdb-129541}");
        assert_eq!((t.as_str(), a.as_deref(), i), ("¡Hola! Sandybell", Some("1981"), Some(Id::Tvdb("129541".into()))));
        let (t, _, i) = leer_nombre("Adultos (2025) [Disney Plus] [Comedia] {tmdb-260458}");
        assert_eq!((t.as_str(), i), ("Adultos", Some(Id::Tmdb("260458".into()))));
        let (t, _, i) = leer_nombre("Lost [imdbid-tt0411008]");
        assert_eq!((t.as_str(), i), ("Lost", Some(Id::Imdb("tt0411008".into()))));
        assert_eq!(leer_nombre("3- SERIES TV 2000"), ("3- SERIES TV 2000".into(), None, None));
        assert_eq!(leer_nombre("Teherán (2020-2022) Temporada 1-2").1.as_deref(), Some("2020"));
        assert_eq!(leer_nombre("Prison Break (2005- )").0, "Prison Break (2005- )");
    }

    #[test]
    fn carpetas() {
        let d = tempfile::tempdir().unwrap();
        for p in ["Netflix/Lost (2004) {tmdb-4607}/Season 01", "Sin nada/Temporada 1", "Vacia", ".oculta/X (2000)"] {
            std::fs::create_dir_all(d.path().join(p)).unwrap();
        }
        std::fs::write(d.path().join("Netflix/Lost (2004) {tmdb-4607}/theme.mp3"), b"x").unwrap();
        let s = buscar_series(d.path(), &AtomicBool::new(false)).unwrap();
        let n: Vec<_> = s.iter().map(|x| (x.titulo.as_str(), x.tiene_tema)).collect();
        assert_eq!(n, [("Lost", true), ("Sin nada", false)]);
        assert!(buscar_series(&d.path().join("no existe"), &AtomicBool::new(false)).is_err());
    }
}

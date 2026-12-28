//! Índice de títulos de ThemerrDB: permite encontrar series sin identificador de TMDB ni clave.
use crate::fuentes::{json, AGENTE};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

const BASE: &str = "https://themerr.lizardbyte.dev/ThemerrDB/tv_shows";
const CADUCA: Duration = Duration::from_secs(7 * 24 * 3600);

#[derive(Deserialize)]
struct Entrada {
    id: u64,
    title: String,
}

#[derive(Default)]
pub struct Indice(HashMap<String, Vec<String>>);

/// Deja solo letras y números en minúscula y sin acentos, para comparar títulos.
pub fn normalizar(t: &str) -> String {
    t.replace('&', " and ")
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ō' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'ū' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}

fn archivo() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("ThemeDescargador").join("indice.json"))
}

impl Indice {
    fn de(entradas: impl IntoIterator<Item = (u64, String)>) -> Self {
        let mut m: HashMap<String, Vec<String>> = HashMap::new();
        for (id, t) in entradas {
            m.entry(normalizar(&t)).or_default().push(id.to_string());
        }
        m.remove("");
        Self(m)
    }

    pub fn ids(&self, titulo: &str) -> &[String] {
        self.0.get(&normalizar(titulo)).map_or(&[], |v| v)
    }

    pub fn total(&self) -> usize {
        self.0.values().map(Vec::len).sum()
    }

    /// Usa la copia guardada si tiene menos de una semana; si no, lo descarga.
    pub fn cargar(parar: &AtomicBool) -> Result<Self, String> {
        let ruta = archivo().ok_or("Falta LOCALAPPDATA")?;
        let reciente = std::fs::metadata(&ruta)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|e| e < CADUCA));
        if reciente {
            if let Some(v) = std::fs::read(&ruta).ok().and_then(|b| serde_json::from_slice::<Vec<(u64, String)>>(&b).ok()) {
                return Ok(Self::de(v));
            }
        }
        let v = descargar(parar)?;
        // Si no se puede guardar, solo se pierde la copia: se volverá a descargar.
        let _ = std::fs::create_dir_all(ruta.parent().unwrap());
        let _ = std::fs::write(&ruta, serde_json::to_vec(&v).unwrap());
        Ok(Self::de(v))
    }
}

fn descargar(parar: &AtomicBool) -> Result<Vec<(u64, String)>, String> {
    let paginas = json(AGENTE.get(&format!("{BASE}/pages.json")), "ThemerrDB")?
        .and_then(|v| v["pages"].as_u64())
        .filter(|n| (1..=5000).contains(n))
        .ok_or("ThemerrDB: índice no válido")?;
    let (sig, todo, fallo) = (AtomicU64::new(1), Mutex::new(Vec::new()), Mutex::new(None));
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| loop {
                let n = sig.fetch_add(1, Ordering::Relaxed);
                if n > paginas || parar.load(Ordering::Relaxed) || fallo.lock().unwrap().is_some() {
                    break;
                }
                let r = json(AGENTE.get(&format!("{BASE}/all_page_{n}.json")), "ThemerrDB")
                    .and_then(|v| serde_json::from_value::<Vec<Entrada>>(v.unwrap_or_default()).map_err(|_| "ThemerrDB: índice no válido".into()));
                match r {
                    Ok(p) => todo.lock().unwrap().extend(p.into_iter().map(|e| (e.id, e.title))),
                    Err(e) => *fallo.lock().unwrap() = Some(e),
                }
            });
        }
    });
    if parar.load(Ordering::Relaxed) {
        return Err("cancelado".into());
    }
    match fallo.into_inner().unwrap() {
        Some(e) => Err(e),
        None => Ok(todo.into_inner().unwrap()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn titulos() {
        let i = Indice::de([(1, "The Office".into()), (2, "The Office".into()), (3, "Pokémon: Ñu & Co.".into()), (4, "!!".into())]);
        assert_eq!(i.ids("the office"), ["1", "2"]);
        assert_eq!(i.ids("Pokemon - Nu and Co"), ["3"]);
        assert!(i.ids("??").is_empty() && i.ids("Office").is_empty());
    }
}

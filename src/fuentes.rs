//! Dónde se buscan los temas: ThemerrDB, TMDB y YouTube.
use crate::herramientas::{self, Herramientas};
use crate::indice::Indice;
use crate::series::{Id, Serie};
use regex::Regex;
use serde_json::Value;
use std::sync::atomic::AtomicBool;
use std::sync::LazyLock;
use std::time::Duration;

pub const MAXIMO: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fuente {
    ThemerrDb,
    Tmdb,
    YouTube,
}

impl Fuente {
    pub fn nombre(self) -> &'static str {
        match self {
            Fuente::ThemerrDb => "ThemerrDB",
            Fuente::Tmdb => "TMDB",
            Fuente::YouTube => "YouTube",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Candidato {
    pub fuente: Fuente,
    pub titulo: String,
    pub video: String,
    pub duracion: Option<u32>,
}

impl Candidato {
    pub fn url(&self) -> String {
        format!("https://www.youtube.com/watch?v={}", self.video)
    }

    pub fn etiqueta(&self) -> String {
        let d = self.duracion.map(|s| format!(" ({}:{:02})", s / 60, s % 60)).unwrap_or_default();
        format!("{}: {}{d}", self.fuente.nombre(), self.titulo)
    }
}

#[derive(Default, Debug)]
pub struct Resultado {
    pub candidatos: Vec<Candidato>,
    pub imdb: Option<String>,
    pub avisos: Vec<String>,
}

pub(crate) static AGENTE: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(25))
        .user_agent(concat!("theme-descargador/", env!("CARGO_PKG_VERSION")))
        .build()
});

static RE_VIDEO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^https?://(?:(?:www|m|music)\.)?(?:youtube\.com/watch\?(?:[^#]*&)?v=|youtu\.be/)([A-Za-z0-9_-]{11})(?:[?&#].*)?$").unwrap()
});

/// Solo se aceptan enlaces de YouTube con un identificador válido.
pub fn id_de_video(url: &str) -> Option<String> {
    RE_VIDEO.captures(url.trim()).map(|c| c[1].to_string())
}

/// `Ok(None)` significa que no existe. Los errores nunca incluyen la dirección, que puede llevar la clave.
pub(crate) fn json(pet: ureq::Request, sitio: &str) -> Result<Option<Value>, String> {
    match pet.call() {
        Ok(r) => r.into_json().map(Some).map_err(|_| format!("{sitio}: respuesta no válida")),
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(ureq::Error::Status(401, _)) => Err(format!("{sitio}: la clave no es válida")),
        Err(ureq::Error::Status(429, _)) => Err(format!("{sitio}: demasiadas peticiones, espera un poco")),
        Err(ureq::Error::Status(n, _)) => Err(format!("{sitio}: error {n}")),
        Err(_) => Err(format!("{sitio}: sin conexión")),
    }
}

fn themerr(tmdb: &str) -> Result<Option<Candidato>, String> {
    Ok(ficha(tmdb)?.and_then(|v| tema_de(&v)))
}

/// Busca por título y exige que el año coincida, porque hay series distintas con el mismo nombre.
fn por_titulo(s: &Serie, indice: &Indice) -> Result<Option<String>, String> {
    let Some(anio) = &s.anio else { return Ok(None) };
    for id in indice.ids(&s.titulo) {
        if ficha(id)?.is_some_and(|v| v["first_air_date"].as_str().is_some_and(|f| f.starts_with(anio.as_str()))) {
            return Ok(Some(id.clone()));
        }
    }
    Ok(None)
}

fn ficha(tmdb: &str) -> Result<Option<Value>, String> {
    let u = format!("https://themerr.lizardbyte.dev/ThemerrDB/tv_shows/themoviedb/{tmdb}.json");
    json(AGENTE.get(&u), "ThemerrDB")
}

fn tema_de(v: &Value) -> Option<Candidato> {
    v["youtube_theme_url"].as_str().and_then(id_de_video).map(|video| Candidato {
        fuente: Fuente::ThemerrDb,
        titulo: v["name"].as_str().unwrap_or("Tema").to_string(),
        video,
        duracion: None,
    })
}

fn tmdb(ruta: &str, clave: &str) -> ureq::Request {
    let p = AGENTE.get(&format!("https://api.themoviedb.org/3/{ruta}"));
    // TMDB da dos tipos de clave: la larga (v4) va en la cabecera y la corta (v3) en la consulta.
    if clave.starts_with("eyJ") { p.set("Authorization", &format!("Bearer {clave}")) } else { p.query("api_key", clave) }
}

pub fn probar_clave(clave: &str) -> Result<(), String> {
    json(tmdb("configuration", clave.trim()), "TMDB").map(|_| ())
}

fn numero(v: &Value) -> Option<String> {
    v["id"].as_u64().map(|n| n.to_string())
}

fn a_tmdb(s: &Serie, clave: &str) -> Result<Option<String>, String> {
    let (id, origen) = match &s.id {
        Some(Id::Tmdb(n)) => return Ok(Some(n.clone())),
        Some(Id::Tvdb(n)) => (n, "tvdb_id"),
        Some(Id::Imdb(n)) => (n, "imdb_id"),
        None => {
            // Sin identificador solo se acepta una coincidencia si también cuadra el año.
            let Some(anio) = &s.anio else { return Ok(None) };
            let p = tmdb("search/tv", clave).query("query", &s.titulo).query("language", "es").query("first_air_date_year", anio);
            return Ok(json(p, "TMDB")?.and_then(|v| numero(&v["results"][0])));
        }
    };
    let v = json(tmdb(&format!("find/{id}"), clave).query("external_source", origen), "TMDB")?;
    Ok(v.and_then(|v| numero(&v["tv_results"][0])))
}

fn cabeceras(id: &str, clave: &str) -> Result<(Vec<Candidato>, Option<String>), String> {
    let p = tmdb(&format!("tv/{id}"), clave)
        .query("append_to_response", "videos,external_ids")
        .query("include_video_language", "es,en,ja,ko,tr,pt,null");
    let Some(v) = json(p, "TMDB")? else { return Ok((vec![], None)) };
    let imdb = v["external_ids"]["imdb_id"].as_str().filter(|s| !s.is_empty()).map(String::from);
    let c = v["videos"]["results"].as_array().into_iter().flatten()
        .filter(|x| x["site"] == "YouTube" && x["type"] == "Opening Credits")
        .filter_map(|x| {
            let video = id_de_video(&format!("https://youtu.be/{}", x["key"].as_str()?))?;
            Some(Candidato { fuente: Fuente::Tmdb, titulo: x["name"].as_str().unwrap_or("Cabecera").into(), video, duracion: None })
        })
        .collect();
    Ok((c, imdb))
}

pub fn leer_busqueda(salida: &str) -> Vec<Candidato> {
    salida.lines().filter_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        let video = id_de_video(&format!("https://youtu.be/{}", v["id"].as_str()?))?;
        let d = v["duration"].as_f64()? as u32;
        // Ni avisos de pocos segundos ni recopilaciones o episodios completos.
        (15..=600).contains(&d).then(|| Candidato {
            fuente: Fuente::YouTube,
            titulo: v["title"].as_str().unwrap_or("Sin título").into(),
            video,
            duracion: Some(d),
        })
    }).collect()
}

fn youtube(s: &Serie, h: &Herramientas, parar: &AtomicBool) -> Result<Vec<Candidato>, String> {
    let consulta = format!("ytsearch8:{} {} opening theme song", s.titulo, s.anio.as_deref().unwrap_or(""));
    let mut c = h.yt_dlp();
    c.args(["--flat-playlist", "--dump-json", "--", &consulta]);
    let r = herramientas::ejecutar(c, Duration::from_secs(60), parar)?;
    Ok(leer_busqueda(&r.salida))
}

/// Reúne hasta 3 temas, primero los de las bases de datos y después los de YouTube.
pub fn buscar(s: &Serie, clave: &str, indice: &Indice, h: Option<&Herramientas>, parar: &AtomicBool) -> Resultado {
    let clave = clave.trim();
    let mut r = Resultado::default();
    let id = match &s.id {
        Some(Id::Tmdb(n)) => Some(n.clone()),
        _ if clave.is_empty() => None,
        _ => a_tmdb(s, clave).unwrap_or_else(|e| { r.avisos.push(e); None }),
    };
    let id = id.or_else(|| por_titulo(s, indice).unwrap_or_else(|e| { r.avisos.push(e); None }));
    if let Some(Id::Imdb(n)) = &s.id {
        r.imdb = Some(n.clone());
    }
    if let Some(id) = &id {
        match themerr(id) {
            Ok(c) => r.candidatos.extend(c),
            Err(e) => r.avisos.push(e),
        }
        if !clave.is_empty() {
            match cabeceras(id, clave) {
                Ok((c, i)) => { r.candidatos.extend(c); r.imdb = r.imdb.take().or(i); }
                Err(e) => r.avisos.push(e),
            }
        }
    }
    if let Some(h) = h.filter(|_| r.candidatos.len() < MAXIMO) {
        match youtube(s, h, parar) {
            Ok(c) => r.candidatos.extend(c),
            Err(e) => r.avisos.push(format!("YouTube: {e}")),
        }
    }
    r.candidatos = sin_repetir(std::mem::take(&mut r.candidatos));
    r.avisos.dedup();
    r
}

fn sin_repetir(c: Vec<Candidato>) -> Vec<Candidato> {
    let mut vistos = std::collections::HashSet::new();
    c.into_iter().filter(|x| vistos.insert(x.video.clone())).take(MAXIMO).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn enlaces() {
        for u in ["https://www.youtube.com/watch?v=dQw4w9WgXcQ", "https://youtu.be/dQw4w9WgXcQ?t=3", "https://youtube.com/watch?list=x&v=dQw4w9WgXcQ&a=b"] {
            assert_eq!(id_de_video(u).as_deref(), Some("dQw4w9WgXcQ"), "{u}");
        }
        for u in ["https://malo.com/watch?v=dQw4w9WgXcQ", "file:///c:/x", "--exec calc", "https://youtu.be/corto", "https://youtube.com.malo.com/watch?v=dQw4w9WgXcQ"] {
            assert_eq!(id_de_video(u), None, "{u}");
        }
    }

    #[test]
    fn busqueda() {
        let l = |id: &str, d: &str| format!(r#"{{"id":"{id}","title":"T","duration":{d}}}"#);
        let t = [l("aaaaaaaaaaa", "90.0"), l("bbbbbbbbbbb", "3600"), l("ccccccccccc", "null"), "basura".into(), l("aaaaaaaaaaa", "90")].join("\n");
        let c = leer_busqueda(&t);
        assert_eq!(c.len(), 2);
        assert_eq!(sin_repetir(c).len(), 1);
    }
}

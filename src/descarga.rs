//! Convierte un audio en theme.mp3 y lo guarda sin reemplazar nada.
use crate::fuentes::Candidato;
use crate::herramientas::{ejecutar, Herramientas};
use crate::series::ya_tiene_tema;
use regex::Regex;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub enum Origen {
    Video(Candidato),
    Archivo(PathBuf),
}

pub const VIDEO_NO_DISPONIBLE: &str = "YouTube no permite usar este vídeo";

/// Pasa a español los fallos habituales de YouTube. Los demás se muestran tal cual.
fn explicar(e: &str) -> String {
    let b = e.to_lowercase();
    let motivo = if b.contains("country") {
        "está bloqueado en tu país"
    } else if b.contains("not a bot") || b.contains("429") {
        return "YouTube está limitando las descargas. Espera un rato y vuelve a intentarlo.".into();
    } else if b.contains("confirm your age") || b.contains("age-restricted") {
        "tiene restricción de edad"
    } else if b.contains("private video") {
        "es privado"
    } else if b.contains("unavailable") || b.contains("not available") || b.contains("removed") {
        "ya no está disponible"
    } else {
        return e.to_string();
    };
    format!("{VIDEO_NO_DISPONIBLE}: {motivo}.")
}

pub fn duracion(texto: &str) -> Option<f64> {
    let c = Regex::new(r"Duration: (\d+):(\d+):(\d+(?:\.\d+)?)").unwrap().captures(texto)?;
    let n = |i: usize| c[i].parse::<f64>().ok();
    Some(n(1)? * 3600.0 + n(2)? * 60.0 + n(3)?)
}

/// `segundos` = 0 conserva el audio completo.
pub fn filtro(total: Option<f64>, segundos: u32) -> String {
    let base = "loudnorm=I=-18:TP=-1.5:LRA=11".to_string();
    let fin = match (total, segundos) {
        (t, 0) => t,
        (Some(t), s) => Some(t.min(s as f64)),
        (None, _) => None,
    };
    match fin.filter(|f| *f > 6.0) {
        Some(f) => format!("{base},afade=t=out:st={:.2}:d=2", f - 2.0),
        None => base,
    }
}

pub fn guardar_tema(serie: &Path, origen: &Origen, segundos: u32, h: &Herramientas, parar: &AtomicBool) -> Result<(), String> {
    if ya_tiene_tema(serie) {
        return Err("ya tenía un tema; no se ha cambiado".into());
    }
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let audio = match origen {
        Origen::Archivo(p) => p.clone(),
        Origen::Video(c) => {
            let mut y = h.yt_dlp();
            y.args(["-f", "bestaudio/best", "--no-playlist", "--no-part", "--max-filesize", "150M", "-o"]);
            y.arg(tmp.path().join("audio.%(ext)s")).arg("--").arg(c.url());
            ejecutar(y, Duration::from_secs(300), parar).map_err(|e| explicar(&e))?;
            std::fs::read_dir(tmp.path()).map_err(|e| e.to_string())?.flatten().map(|e| e.path())
                .find(|p| p.file_stem().is_some_and(|s| s == "audio"))
                .ok_or("no se descargó ningún audio")?
        }
    };

    // ffmpeg indica la duración; si no hay pista de audio, falla aquí.
    let mut c = h.ffmpeg();
    c.arg("-i").arg(&audio).args(["-map", "0:a:0", "-c", "copy", "-f", "null", "-"]);
    let total = duracion(&ejecutar(c, Duration::from_secs(120), parar)?.errores);

    let mp3 = tmp.path().join("theme.mp3");
    let mut c = h.ffmpeg();
    c.arg("-i").arg(&audio);
    if segundos > 0 {
        c.args(["-t", &segundos.to_string()]);
    }
    c.args(["-map", "0:a:0", "-map_metadata", "-1", "-af", &filtro(total, segundos)]);
    c.args(["-ar", "44100", "-ac", "2", "-c:a", "libmp3lame", "-b:a", "192k"]).arg(&mp3);
    ejecutar(c, Duration::from_secs(300), parar)?;
    copiar_nuevo(&mp3, &serie.join("theme.mp3"))
}

/// `create_new` falla si el archivo existe, así que nunca se reemplaza.
fn copiar_nuevo(de: &Path, a: &Path) -> Result<(), String> {
    let datos = std::fs::read(de).map_err(|e| e.to_string())?;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(a)
        .map_err(|e| format!("no se puede escribir en la carpeta: {e}"))?;
    if let Err(e) = f.write_all(&datos).and_then(|_| f.sync_all()) {
        drop(f);
        let _ = std::fs::remove_file(a);
        return Err(format!("no se pudo guardar: {e}"));
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tiempos() {
        assert_eq!(duracion("  Duration: 00:01:30.50, start"), Some(90.5));
        assert!(filtro(Some(90.0), 60).ends_with("st=58.00:d=2"));
        assert!(filtro(Some(30.0), 60).ends_with("st=28.00:d=2"));
        assert!(filtro(Some(90.0), 0).ends_with("st=88.00:d=2"));
        assert!(!filtro(None, 60).contains("afade"));
    }

    #[test]
    fn errores_de_youtube() {
        let e = explicar("ERROR: [youtube] x: The uploader has not made this video available in your country");
        assert!(e.starts_with(VIDEO_NO_DISPONIBLE) && e.contains("país"));
        assert!(!explicar("ERROR: Sign in to confirm you're not a bot").starts_with(VIDEO_NO_DISPONIBLE));
        assert_eq!(explicar("otra cosa"), "otra cosa");
    }

    #[test]
    fn no_reemplaza() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a"), d.path().join("b"));
        std::fs::write(&a, "nuevo").unwrap();
        std::fs::write(&b, "mio").unwrap();
        assert!(copiar_nuevo(&a, &b).is_err());
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "mio");
    }
}

//! Descarga verificada y ejecución de yt-dlp, ffmpeg y deno.
use crate::trabajo::Trabajo;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const SIN_VENTANA: u32 = 0x0800_0000;

#[derive(Clone)]
pub struct Herramientas {
    dir: PathBuf,
}

pub struct Salida {
    pub salida: String,
    pub errores: String,
}

struct Paquete {
    exe: &'static str,
    url: &'static str,
    sumas: &'static str,
}

const PAQUETES: [Paquete; 3] = [
    Paquete {
        exe: "yt-dlp.exe",
        url: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe",
        sumas: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS",
    },
    Paquete {
        exe: "deno.exe",
        url: "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip",
        sumas: "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip.sha256sum",
    },
    Paquete {
        exe: "ffmpeg.exe",
        url: "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip",
        sumas: "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/checksums.sha256",
    },
];

fn oculto(programa: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(programa);
    #[cfg(windows)]
    c.creation_flags(SIN_VENTANA);
    c
}

/// Lee la suma del archivo pedido; también acepta el formato de una sola suma de deno.
fn suma_para(texto: &str, archivo: &str) -> Option<String> {
    let re = Regex::new(r"(?i)\b[0-9a-f]{64}\b").unwrap();
    let linea = texto.lines().find(|l| l.split_whitespace().last().is_some_and(|n| n.trim_start_matches('*') == archivo));
    let todas: Vec<_> = re.find_iter(linea.unwrap_or(texto)).collect();
    (todas.len() == 1).then(|| todas[0].as_str().to_lowercase())
}

impl Herramientas {
    pub fn nuevas() -> Result<Self, String> {
        let base = std::env::var_os("LOCALAPPDATA").ok_or("Falta LOCALAPPDATA")?;
        Ok(Self { dir: PathBuf::from(base).join("ThemeDescargador").join("herramientas") })
    }

    pub fn listas(&self) -> bool {
        PAQUETES.iter().all(|p| self.dir.join(p.exe).is_file())
    }

    pub fn instalar(&self, solo_yt_dlp: bool, parar: &AtomicBool, aviso: &dyn Fn(String)) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        for p in &PAQUETES {
            let destino = self.dir.join(p.exe);
            if if solo_yt_dlp { p.exe != "yt-dlp.exe" } else { destino.is_file() } {
                continue;
            }
            self.bajar(p, &destino, parar, aviso).map_err(|e| format!("{}: {e}", p.exe))?;
        }
        Ok(())
    }

    fn bajar(&self, p: &Paquete, destino: &Path, parar: &AtomicBool, aviso: &dyn Fn(String)) -> Result<(), String> {
        let red = |_| "no se pudo descargar; revisa la conexión".to_string();
        let agente = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(60)).build();
        let archivo = p.url.rsplit('/').next().unwrap();
        let sumas = agente.get(p.sumas).call().map_err(red)?.into_string().map_err(|e| e.to_string())?;
        let esperada = suma_para(&sumas, archivo).ok_or("no se encontró su suma de verificación")?;

        let resp = agente.get(p.url).call().map_err(red)?;
        let total: u64 = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
        let tmp = tempfile::tempdir_in(&self.dir).map_err(|e| e.to_string())?;
        let bajado = tmp.path().join(archivo);
        let mut f = std::fs::File::create(&bajado).map_err(|e| e.to_string())?;
        let (mut lector, mut hash, mut buf, mut n) = (resp.into_reader(), Sha256::new(), vec![0u8; 1 << 18], 0u64);
        let mut ultimo = 101;
        loop {
            if parar.load(Ordering::Relaxed) {
                return Err("cancelado".into());
            }
            let k = lector.read(&mut buf).map_err(|e| e.to_string())?;
            if k == 0 { break }
            f.write_all(&buf[..k]).map_err(|e| e.to_string())?;
            hash.update(&buf[..k]);
            n += k as u64;
            let pc = (n * 100).checked_div(total).unwrap_or(0);
            if pc != ultimo {
                ultimo = pc;
                aviso(format!("Descargando {} {pc} %", p.exe));
            }
        }
        drop(f);
        if format!("{:x}", hash.finalize()) != esperada {
            return Err("la verificación ha fallado; no se instala".into());
        }
        let listo = if archivo.ends_with(".zip") {
            aviso(format!("Extrayendo {}", p.exe));
            let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join("tar.exe");
            let mut c = oculto(tar);
            c.arg("-xf").arg(&bajado).arg("-C").arg(tmp.path());
            ejecutar(c, Duration::from_secs(300), parar)?;
            encontrar(tmp.path(), p.exe).ok_or("el archivo no contiene el programa")?
        } else {
            bajado
        };
        if destino.exists() {
            std::fs::remove_file(destino).map_err(|e| e.to_string())?;
        }
        std::fs::rename(listo, destino).map_err(|e| e.to_string())
    }

    pub fn yt_dlp(&self) -> Command {
        let mut c = oculto(self.dir.join("yt-dlp.exe"));
        c.env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1");
        c.args(["--ignore-config", "--no-warnings", "--encoding", "utf-8", "--js-runtimes"]);
        c.arg(format!("deno:{}", self.dir.join("deno.exe").display()));
        c.arg("--ffmpeg-location").arg(&self.dir);
        c
    }

    pub fn ffmpeg(&self) -> Command {
        let mut c = oculto(self.dir.join("ffmpeg.exe"));
        c.args(["-hide_banner", "-nostdin"]);
        c
    }
}

fn encontrar(dir: &Path, nombre: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(x) = encontrar(&p, nombre) { return Some(x) }
        } else if e.file_name() == nombre {
            return Some(p);
        }
    }
    None
}

fn ultima_linea(t: &str) -> String {
    let l = t.lines().rev().find(|l| l.contains("ERROR")).or_else(|| t.lines().rev().find(|l| !l.trim().is_empty()));
    l.unwrap_or("falló sin dar detalles").trim().chars().take(220).collect()
}

/// Ejecuta sin abrir ventana, con límite de tiempo y cancelable.
pub fn ejecutar(mut c: Command, limite: Duration, parar: &AtomicBool) -> Result<Salida, String> {
    let mut h = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("no se pudo iniciar: {e}"))?;
    let grupo = Trabajo::con(&h);
    let leer = |mut r: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = r.read_to_end(&mut b);
            String::from_utf8_lossy(&b).into_owned()
        })
    };
    let (o, e) = (leer(Box::new(h.stdout.take().unwrap())), leer(Box::new(h.stderr.take().unwrap())));
    let inicio = Instant::now();
    let fin = loop {
        if let Some(s) = h.try_wait().map_err(|e| e.to_string())? { break Ok(s) }
        let motivo = if parar.load(Ordering::Relaxed) { "cancelado" } else if inicio.elapsed() > limite { "tardó demasiado" } else {
            std::thread::sleep(Duration::from_millis(80));
            continue;
        };
        // yt-dlp abre procesos hijos: se cierran todos a la vez.
        grupo.terminar();
        let _ = h.kill();
        let _ = h.wait();
        break Err(motivo.to_string());
    };
    let r = Salida { salida: o.join().unwrap_or_default(), errores: e.join().unwrap_or_default() };
    if fin?.success() { Ok(r) } else { Err(ultima_linea(&r.errores)) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sumas() {
        let (a, b) = ("a".repeat(64), "B".repeat(64));
        let t = format!("{a}  yt-dlp\n{b} *yt-dlp.exe\n");
        assert_eq!(suma_para(&t, "yt-dlp.exe"), Some("b".repeat(64)));
        assert_eq!(suma_para(&t, "otro.exe"), None);
        assert_eq!(suma_para(&format!("Algorithm : SHA256\nHash      : {b}\nPath : C:\\x y.zip"), "d.zip"), Some("b".repeat(64)));
    }

    #[test]
    fn limite_de_tiempo() {
        let mut c = oculto("ping");
        c.args(["-n", "20", "127.0.0.1"]);
        let t = Instant::now();
        assert_eq!(ejecutar(c, Duration::from_millis(300), &AtomicBool::new(false)).err().unwrap(), "tardó demasiado");
        assert!(t.elapsed() < Duration::from_secs(8));
    }
}

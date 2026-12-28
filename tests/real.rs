//! Necesitan internet y las herramientas instaladas: cargo test --test real -- --ignored
use std::sync::atomic::AtomicBool;
use theme_core::{descarga::*, fuentes, herramientas::*};

#[test]
#[ignore]
fn audio_propio() {
    let (d, h, no) = (tempfile::tempdir().unwrap(), Herramientas::nuevas().unwrap(), AtomicBool::new(false));
    let (wav, malo) = (d.path().join("mío ñ.wav"), d.path().join("malo.mp3"));
    let mut c = h.ffmpeg();
    c.args(["-f", "lavfi", "-i", "sine=duration=40"]).arg(&wav);
    ejecutar(c, std::time::Duration::from_secs(20), &no).unwrap();
    std::fs::write(&malo, "esto no es audio").unwrap();
    let serie = d.path().join("Año (2000)");
    std::fs::create_dir(&serie).unwrap();
    let tema = serie.join("theme.mp3");

    assert!(guardar_tema(&serie, &Origen::Archivo(malo), 30, &h, &no).is_err());
    assert!(!tema.exists());
    assert!(guardar_tema(&serie, &Origen::Archivo(wav.clone()), 30, &h, &AtomicBool::new(true)).is_err());
    assert!(!tema.exists());
    guardar_tema(&serie, &Origen::Archivo(wav.clone()), 30, &h, &no).unwrap();
    let antes = std::fs::read(&tema).unwrap();
    assert!(antes.len() > 600_000);
    assert!(guardar_tema(&serie, &Origen::Archivo(wav), 60, &h, &no).is_err());
    assert_eq!(std::fs::read(&tema).unwrap(), antes);
}

#[test]
#[ignore]
fn clave_incorrecta() {
    for k in ["clave-falsa", "eyJ-falsa"] {
        let e = fuentes::probar_clave(k).unwrap_err();
        assert!(e.contains("clave no es válida") && !e.contains(k), "{e}");
    }
}

/// Cancela yt-dlp en distintos momentos del arranque: debe terminar enseguida y sin dejar procesos.
#[test]
#[ignore]
fn cancelar_al_arrancar() {
    use std::{sync::atomic::Ordering, time::{Duration, Instant}};
    theme_core::sin_avisos_de_windows();
    let h = Herramientas::nuevas().unwrap();
    for ms in (0..1500).step_by(50) {
        let parar = AtomicBool::new(false);
        std::thread::scope(|s| {
            let t = s.spawn(|| {
                let mut c = h.yt_dlp();
                c.args(["--flat-playlist", "--dump-json", "--", "ytsearch8:Lost opening"]);
                ejecutar(c, Duration::from_secs(60), &parar).map(|_| ())
            });
            std::thread::sleep(Duration::from_millis(ms));
            parar.store(true, Ordering::Relaxed);
            let i = Instant::now();
            let _ = t.join().unwrap();
            assert!(i.elapsed() < Duration::from_secs(2), "cancelar a los {ms} ms tardó {:?}", i.elapsed());
        });
    }
}

#[test]
#[ignore]
fn encuentra_por_titulo_sin_clave() {
    let (no, si) = (AtomicBool::new(false), theme_core::indice::Indice::cargar(&AtomicBool::new(false)).unwrap());
    assert!(si.total() > 2000);
    let d = tempfile::tempdir().unwrap();
    for (n, hay) in [("Prison Break (2005) {tvdb-360115}", true), ("Prison Break (1950) {tvdb-1}", false)] {
        std::fs::create_dir(d.path().join(n)).unwrap();
        let s = theme_core::series::buscar_series(&d.path().join(n), &no).unwrap().remove(0);
        assert_eq!(fuentes::buscar(&s, "", &si, None, &no).candidatos.len(), hay as usize, "{n}");
    }
}

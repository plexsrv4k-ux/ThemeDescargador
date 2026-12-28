//! Prueba de principio a fin sin ventana: cargo run --release --example probar -- CARPETA
use std::sync::atomic::AtomicBool;
use theme_core::{config::Config, descarga::*, fuentes, herramientas::Herramientas, indice::Indice, series};

fn main() -> Result<(), String> {
    let raiz = std::env::args().nth(1).ok_or("Falta la carpeta")?;
    let parar = AtomicBool::new(false);
    let h = Herramientas::nuevas()?;
    h.instalar(false, &parar, &|m| if m.ends_with("0 %") || !m.contains('%') { println!("{m}") })?;
    let indice = Indice::cargar(&parar)?;
    println!("Índice: {} series", indice.total());
    let cfg = Config::cargar();
    for s in series::buscar_series(raiz.as_ref(), &parar)? {
        println!("\n{} | {:?} | tiene tema: {}", s.titulo, s.id, s.tiene_tema);
        if s.tiene_tema { continue }
        let r = fuentes::buscar(&s, &cfg.clave_tmdb, &indice, Some(&h), &parar);
        r.candidatos.iter().for_each(|c| println!("  {}  {}", c.etiqueta(), c.url()));
        r.avisos.iter().for_each(|a| println!("  aviso: {a}"));
        if let Some(c) = r.candidatos.first() {
            println!("  guardar: {:?}", guardar_tema(&s.ruta, &Origen::Video(c.clone()), 30, &h, &parar));
        }
    }
    Ok(())
}

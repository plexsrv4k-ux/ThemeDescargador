#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, RichText};
use egui_extras::{Column, TableBuilder};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use theme_core::config::Config;
use theme_core::descarga::{guardar_tema, Origen, VIDEO_NO_DISPONIBLE};
use theme_core::fuentes::{self, Candidato, Fuente, Resultado};
use theme_core::herramientas::Herramientas;
use theme_core::indice::Indice;
use theme_core::series::{self, Serie};

const VERDE: Color32 = Color32::from_rgb(88, 190, 140);
const AMBAR: Color32 = Color32::from_rgb(230, 175, 80);
const ROJO: Color32 = Color32::from_rgb(235, 110, 100);

enum Msg {
    Series(Result<Vec<Serie>, String>),
    Estado(String),
    Trabajando(usize, &'static str),
    Encontrado(usize, Resultado),
    Guardado(usize, Result<(), String>),
    Avance(usize, usize),
    Fin(Result<String, String>),
}

#[derive(PartialEq)]
enum Estado {
    Pendiente,
    Tiene,
    Trabajando(&'static str),
    Listo,
    Revisar,
    Nada(String),
    Guardado,
    Error(String),
    Otro(String),
}

struct Fila {
    serie: Serie,
    estado: Estado,
    candidatos: Vec<Candidato>,
    elegido: usize,
    marcada: bool,
    imdb: Option<String>,
}

#[derive(PartialEq, Clone, Copy)]
enum Filtro {
    Todas,
    SinTema,
    Marcadas,
}

struct App {
    cfg: Config,
    filas: Vec<Fila>,
    texto: String,
    filtro: Filtro,
    linea: (String, Color32),
    avance: Option<(usize, usize)>,
    ocupado: bool,
    parar: Arc<AtomicBool>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ajustes: bool,
    herramientas: Result<Herramientas, String>,
    listas: bool,
}

impl App {
    fn nueva() -> Self {
        let (tx, rx) = channel();
        let herramientas = Herramientas::nuevas();
        let listas = herramientas.as_ref().is_ok_and(|h| h.listas());
        Self {
            cfg: Config::cargar(),
            filas: vec![],
            texto: String::new(),
            filtro: Filtro::Todas,
            linea: ("Elige la carpeta donde están tus series.".into(), Color32::GRAY),
            avance: None,
            ocupado: false,
            parar: Arc::default(),
            tx,
            rx,
            ajustes: false,
            herramientas,
            listas,
        }
    }

    fn lanzar(&mut self, ctx: &egui::Context, f: impl FnOnce(&dyn Fn(Msg), &AtomicBool) + Send + 'static) {
        self.ocupado = true;
        self.avance = None;
        self.parar = Arc::default();
        let (tx, parar, ctx) = (self.tx.clone(), self.parar.clone(), ctx.clone());
        std::thread::spawn(move || {
            f(
                &|m| {
                    let _ = tx.send(m);
                    ctx.request_repaint();
                },
                &parar,
            )
        });
    }

    fn leer_carpeta(&mut self, ctx: &egui::Context, carpeta: PathBuf) {
        self.cfg.carpeta = Some(carpeta.clone());
        self.guardar_config();
        self.linea = ("Leyendo carpetas. En una unidad de Google Drive puede tardar...".into(), Color32::GRAY);
        self.lanzar(ctx, move |enviar, parar| enviar(Msg::Series(series::buscar_series(&carpeta, parar))));
    }

    fn guardar_config(&mut self) {
        if let Err(e) = self.cfg.guardar() {
            self.linea = (format!("No se guardaron los ajustes: {e}"), ROJO);
        }
    }

    fn instalar(&mut self, ctx: &egui::Context, solo_yt_dlp: bool) {
        let Ok(h) = self.herramientas.clone() else { return };
        self.lanzar(ctx, move |enviar, parar| {
            let r = h.instalar(solo_yt_dlp, parar, &|m| enviar(Msg::Estado(m)));
            enviar(Msg::Fin(r.map(|_| "Herramientas listas.".into())));
        });
    }

    fn buscar(&mut self, ctx: &egui::Context) {
        let Ok(h) = self.herramientas.clone() else { return };
        let trabajo: Vec<(usize, Serie)> =
            self.filas.iter().enumerate().filter(|(_, f)| f.marcada).map(|(i, f)| (i, f.serie.clone())).collect();
        let clave = self.cfg.clave_tmdb.clone();
        self.linea = ("Buscando temas...".into(), Color32::GRAY);
        self.lanzar(ctx, move |enviar, parar| {
            enviar(Msg::Estado("Preparando el índice de temas...".into()));
            let (indice, aviso) = match Indice::cargar(parar) {
                Ok(i) => (i, "Buscando temas...".into()),
                Err(e) => (Indice::default(), format!("Buscando sin el índice de ThemerrDB ({e})...")),
            };
            enviar(Msg::Estado(aviso));
            let (sig, hechas, total) = (AtomicUsize::new(0), AtomicUsize::new(0), trabajo.len());
            // Pocas búsquedas a la vez para no provocar bloqueos de YouTube.
            let (tx, rx) = channel();
            std::thread::scope(|s| {
                for _ in 0..3 {
                    let tx = tx.clone();
                    let (sig, trabajo, h, clave, indice) = (&sig, &trabajo, &h, &clave, &indice);
                    s.spawn(move || {
                        while let Some((i, serie)) = trabajo.get(sig.fetch_add(1, Ordering::Relaxed)) {
                            if parar.load(Ordering::Relaxed) {
                                break;
                            }
                            let _ = tx.send(Msg::Trabajando(*i, "Buscando..."));
                            let r = fuentes::buscar(serie, clave, indice, Some(h), parar);
                            // Una búsqueda cortada a medias no significa que no haya tema.
                            if parar.load(Ordering::Relaxed) {
                                break;
                            }
                            let _ = tx.send(Msg::Encontrado(*i, r));
                        }
                    });
                }
                drop(tx);
                for m in rx {
                    if matches!(m, Msg::Encontrado(..)) {
                        enviar(Msg::Avance(hechas.fetch_add(1, Ordering::Relaxed) + 1, total));
                    }
                    enviar(m);
                }
            });
            enviar(Msg::Fin(if parar.load(Ordering::Relaxed) {
                Err("Búsqueda cancelada.".into())
            } else {
                Ok("Búsqueda terminada. Las marcadas están listas; revisa las que dicen «Revisar».".into())
            }));
        });
    }

    fn descargar(&mut self, ctx: &egui::Context, trabajo: Vec<(usize, PathBuf, Origen)>) {
        let Ok(h) = self.herramientas.clone() else { return };
        let segundos = self.cfg.segundos;
        self.linea = ("Guardando temas...".into(), Color32::GRAY);
        self.lanzar(ctx, move |enviar, parar| {
            let (total, mut bien, mut hechas) = (trabajo.len(), 0, 0);
            for (i, ruta, origen) in trabajo {
                if parar.load(Ordering::Relaxed) {
                    break;
                }
                enviar(Msg::Trabajando(i, "Guardando..."));
                let r = guardar_tema(&ruta, &origen, segundos, &h, parar);
                hechas += 1;
                bien += r.is_ok() as usize;
                enviar(Msg::Guardado(i, r));
                enviar(Msg::Avance(hechas, total));
            }
            let t = format!("{bien} de {total} temas guardados.{}", if bien < total { " Deja el ratón sobre el estado de las demás para ver el motivo." } else { "" });
            enviar(Msg::Fin(if bien == total { Ok(t) } else { Err(t) }));
        });
    }

    fn recibir(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Series(r) => {
                    self.ocupado = false;
                    match r {
                        Err(e) => self.linea = (e, ROJO),
                        Ok(_) if self.parar.load(Ordering::Relaxed) => self.linea = ("Lectura cancelada.".into(), AMBAR),
                        Ok(v) => {
                            let con = v.iter().filter(|s| s.tiene_tema).count();
                            self.linea = if v.is_empty() {
                                ("No se encontraron series en esa carpeta.".into(), AMBAR)
                            } else {
                                (format!("{} series: {con} ya tienen tema y {} no.", v.len(), v.len() - con), VERDE)
                            };
                            self.filas = v
                                .into_iter()
                                .map(|serie| Fila {
                                    estado: if serie.tiene_tema { Estado::Tiene } else { Estado::Pendiente },
                                    serie,
                                    candidatos: vec![],
                                    elegido: 0,
                                    marcada: false,
                                    imdb: None,
                                })
                                .collect();
                        }
                    }
                }
                Msg::Estado(t) => self.linea = (t, Color32::GRAY),
                Msg::Trabajando(i, t) => self.filas[i].estado = Estado::Trabajando(t),
                Msg::Avance(a, b) => self.avance = Some((a, b)),
                Msg::Encontrado(i, r) => {
                    let f = &mut self.filas[i];
                    f.imdb = r.imdb;
                    f.elegido = 0;
                    // Lo que sale de una búsqueda libre puede ser otra cosa: lo confirma el usuario.
                    let fiable = r.candidatos.first().is_some_and(|c| c.fuente != Fuente::YouTube);
                    f.marcada = fiable;
                    f.estado = match (r.candidatos.is_empty(), fiable) {
                        (true, _) => Estado::Nada(r.avisos.join("\n")),
                        (_, true) => Estado::Listo,
                        _ => Estado::Revisar,
                    };
                    f.candidatos = r.candidatos;
                }
                Msg::Guardado(i, r) => {
                    let f = &mut self.filas[i];
                    f.marcada = false;
                    f.estado = match r {
                        Ok(()) => {
                            f.serie.tiene_tema = true;
                            Estado::Guardado
                        }
                        // Se propone el siguiente, pero lo confirma el usuario.
                        Err(e) if e.starts_with(VIDEO_NO_DISPONIBLE) && f.elegido + 1 < f.candidatos.len() => {
                            f.elegido += 1;
                            Estado::Otro(format!("{e}\nSe ha elegido el siguiente tema. Escúchalo y márcalo si es correcto."))
                        }
                        Err(e) => Estado::Error(e),
                    };
                }
                Msg::Fin(r) => {
                    self.ocupado = false;
                    self.avance = None;
                    self.listas = self.herramientas.as_ref().is_ok_and(|h| h.listas());
                    for f in &mut self.filas {
                        if matches!(f.estado, Estado::Trabajando(_)) {
                            f.estado = Estado::Pendiente;
                        }
                    }
                    self.linea = match r {
                        Ok(t) => (t, VERDE),
                        Err(t) => (t, AMBAR),
                    };
                }
            }
        }
    }

    fn visibles(&self) -> Vec<usize> {
        let t = self.texto.trim().to_lowercase();
        (0..self.filas.len())
            .filter(|&i| {
                let f = &self.filas[i];
                (t.is_empty() || f.serie.carpeta.to_lowercase().contains(&t))
                    && match self.filtro {
                        Filtro::Todas => true,
                        Filtro::SinTema => !f.serie.tiene_tema,
                        Filtro::Marcadas => f.marcada,
                    }
            })
            .collect()
    }

    fn barra(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let libre = !self.ocupado;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(libre, egui::Button::new("Elegir carpeta...")).clicked() {
                let mut d = rfd::FileDialog::new().set_title("Carpeta de tus series");
                if let Some(c) = &self.cfg.carpeta {
                    d = d.set_directory(c);
                }
                if let Some(c) = d.pick_folder() {
                    self.leer_carpeta(ctx, c);
                }
            }
            if let Some(c) = self.cfg.carpeta.clone() {
                if ui.add_enabled(libre, egui::Button::new("Volver a leer")).clicked() {
                    self.leer_carpeta(ctx, c.clone());
                }
                ui.add(egui::Label::new(RichText::new(c.display().to_string()).weak()).truncate());
            }
        });
        ui.add_space(4.0);

        if !self.listas {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(AMBAR, "Faltan yt-dlp, ffmpeg y deno (unos 270 MB). Se descargan de sus páginas oficiales de GitHub y se verifican.");
                if ui.add_enabled(libre, egui::Button::new("Instalar herramientas")).clicked() {
                    self.instalar(ctx, false);
                }
            });
            ui.add_space(4.0);
        }

        let vis = self.visibles();
        let marcadas = self.filas.iter().filter(|f| f.marcada).count();
        let para_bajar = self.filas.iter().filter(|f| f.marcada && !f.candidatos.is_empty()).count();
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.texto).hint_text("Filtrar por nombre").desired_width(170.0));
            for (f, t) in [(Filtro::Todas, "Todas"), (Filtro::SinTema, "Sin tema"), (Filtro::Marcadas, "Marcadas")] {
                ui.selectable_value(&mut self.filtro, f, t);
            }
            ui.separator();
            ui.add_enabled_ui(libre, |ui| {
                if ui.button("Marcar visibles").on_hover_text("Marca las series de la lista que no tienen tema").clicked() {
                    vis.iter().for_each(|&i| self.filas[i].marcada = !self.filas[i].serie.tiene_tema);
                }
                if ui.button("Desmarcar todas").clicked() {
                    self.filas.iter_mut().for_each(|f| f.marcada = false);
                }
            });
            ui.separator();
            if ui.add_enabled(libre && self.listas && marcadas > 0, egui::Button::new(format!("1. Buscar temas ({marcadas})"))).clicked() {
                self.buscar(ctx);
            }
            if ui.add_enabled(libre && self.listas && para_bajar > 0, egui::Button::new(format!("2. Descargar ({para_bajar})"))).clicked() {
                let t = self
                    .filas
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.marcada && !f.candidatos.is_empty())
                    .map(|(i, f)| (i, f.serie.ruta.clone(), Origen::Video(f.candidatos[f.elegido].clone())))
                    .collect();
                self.descargar(ctx, t);
            }
            if self.ocupado && ui.button("Cancelar").clicked() {
                self.parar.store(true, Ordering::Relaxed);
                self.linea = ("Cancelando...".into(), AMBAR);
            }
            if ui.button("Ajustes").clicked() {
                self.ajustes = true;
            }
        });
        ui.add_space(6.0);
    }

    fn tabla(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let vis = self.visibles();
        let libre = !self.ocupado;
        let mut propio = None;
        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::exact(24.0))
            .column(Column::remainder().at_least(200.0).clip(true))
            .column(Column::initial(120.0).clip(true))
            .column(Column::initial(110.0).clip(true))
            .column(Column::initial(300.0).clip(true))
            .column(Column::exact(235.0))
            .header(24.0, |mut h| {
                for t in ["", "Serie", "Identificador", "Estado", "Tema elegido", ""] {
                    h.col(|ui| {
                        ui.strong(t);
                    });
                }
            })
            .body(|b| {
                b.rows(30.0, vis.len(), |mut r| {
                    let i = vis[r.index()];
                    let f = &mut self.filas[i];
                    r.col(|ui| {
                        ui.add_enabled(libre && !f.serie.tiene_tema, egui::Checkbox::without_text(&mut f.marcada));
                    });
                    r.col(|ui| {
                        let anio = f.serie.anio.as_deref().map(|a| format!(" ({a})")).unwrap_or_default();
                        ui.add(egui::Label::new(format!("{}{anio}", f.serie.titulo)).truncate()).on_hover_text(f.serie.ruta.display().to_string());
                    });
                    r.col(|ui| {
                        ui.weak(f.serie.id.as_ref().map_or("sin identificador".into(), |i| i.to_string()));
                    });
                    r.col(|ui| {
                        let (t, c, d) = match &f.estado {
                            Estado::Pendiente => ("Sin tema", Color32::GRAY, ""),
                            Estado::Tiene => ("Ya tiene tema", VERDE, ""),
                            Estado::Trabajando(t) => (*t, AMBAR, ""),
                            Estado::Listo => ("Encontrado", VERDE, "Sale de una base de datos de temas o cabeceras"),
                            Estado::Revisar => ("Revisar", AMBAR, "Sale de una búsqueda en YouTube. Escúchalo antes de marcarlo."),
                            Estado::Nada(d) => ("No encontrado", ROJO, d.as_str()),
                            Estado::Guardado => ("Guardado", VERDE, ""),
                            Estado::Error(d) => ("Error (ver)", ROJO, d.as_str()),
                            Estado::Otro(d) => ("Revisar otro", AMBAR, d.as_str()),
                        };
                        let l = ui.colored_label(c, t);
                        if !d.is_empty() {
                            l.on_hover_text(d);
                        }
                    });
                    r.col(|ui| {
                        if f.candidatos.is_empty() {
                            return;
                        }
                        ui.add_enabled_ui(libre && !f.serie.tiene_tema, |ui| {
                            egui::ComboBox::from_id_salt(i)
                                .width(ui.available_width() - 8.0)
                                .truncate()
                                .selected_text(f.candidatos[f.elegido].etiqueta())
                                .show_ui(ui, |ui| {
                                    for (k, c) in f.candidatos.iter().enumerate() {
                                        ui.selectable_value(&mut f.elegido, k, c.etiqueta());
                                    }
                                });
                        });
                    });
                    r.col(|ui| {
                        if let Some(c) = f.candidatos.get(f.elegido) {
                            if ui.button("Escuchar").on_hover_text("Abre el vídeo en el navegador").clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(c.url()));
                            }
                        }
                        if let Some(n) = &f.imdb {
                            if ui.button("IMDb").on_hover_text("Abre la banda sonora de la serie en IMDb").clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(format!("https://www.imdb.com/title/{n}/soundtrack/")));
                            }
                        }
                        if !f.serie.tiene_tema
                            && ui.add_enabled(libre && self.listas, egui::Button::new("Mi audio...")).on_hover_text("Usa un archivo de tu PC como tema").clicked()
                        {
                            propio = Some((i, f.serie.ruta.clone()));
                        }
                    });
                });
            });
        if let Some((i, ruta)) = propio {
            let d = rfd::FileDialog::new().add_filter("Audio", &["mp3", "m4a", "flac", "ogg", "opus", "wav", "aac"]);
            if let Some(a) = d.pick_file() {
                self.descargar(ctx, vec![(i, ruta, Origen::Archivo(a))]);
            }
        }
    }

    fn ventana_ajustes(&mut self, ctx: &egui::Context) {
        let mut abierta = self.ajustes;
        egui::Window::new("Ajustes").open(&mut abierta).collapsible(false).resizable(false).default_width(430.0).show(ctx, |ui| {
            ui.strong("Duración del tema");
            ui.horizontal(|ui| {
                for (s, t) in [(30, "30 s"), (60, "60 s"), (90, "90 s"), (0, "Completo")] {
                    if ui.radio_value(&mut self.cfg.segundos, s, t).changed() {
                        let _ = self.cfg.guardar();
                    }
                }
            });
            ui.separator();
            ui.strong("Clave de TMDB (gratuita)");
            ui.label("Opcional. Encuentra más temas en las carpetas con número de TVDB o IMDb, y añade cabeceras oficiales.");
            ui.hyperlink_to("Conseguir la clave", "https://www.themoviedb.org/settings/api");
            ui.add(egui::TextEdit::singleline(&mut self.cfg.clave_tmdb).password(true).desired_width(400.0));
            if ui.add_enabled(!self.ocupado, egui::Button::new("Guardar y probar")).clicked() {
                self.cfg.clave_tmdb = self.cfg.clave_tmdb.trim().to_string();
                self.guardar_config();
                let clave = self.cfg.clave_tmdb.clone();
                self.lanzar(ctx, move |enviar, _| {
                    let r = if clave.is_empty() { Ok("Clave borrada.".into()) } else { fuentes::probar_clave(&clave).map(|_| "La clave de TMDB funciona.".into()) };
                    enviar(Msg::Fin(r));
                });
            }
            ui.label(RichText::new("Se guarda sin cifrar en tu usuario de Windows.").weak());
            ui.separator();
            ui.strong("Si YouTube deja de funcionar");
            if ui.add_enabled(!self.ocupado && self.listas, egui::Button::new("Actualizar yt-dlp")).clicked() {
                self.instalar(ctx, true);
            }
            ui.separator();
            ui.label(RichText::new("Para uso personal. Respeta los derechos de autor y las condiciones de cada sitio. Este producto usa la API de TMDB, pero no está avalado ni certificado por TMDB.").weak());
            ui.label(RichText::new(concat!("Versión ", env!("CARGO_PKG_VERSION"))).weak());
        });
        self.ajustes = abierta;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.recibir();
        egui::TopBottomPanel::top("barra").show(ctx, |ui| self.barra(ctx, ui));
        egui::TopBottomPanel::bottom("estado").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if self.ocupado {
                    ui.spinner();
                }
                if let Some((a, b)) = self.avance {
                    ui.add(egui::ProgressBar::new(a as f32 / b.max(1) as f32).desired_width(180.0).text(format!("{a} de {b}")));
                }
                ui.colored_label(self.linea.1, &self.linea.0);
            });
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| self.tabla(ctx, ui));
        self.ventana_ajustes(ctx);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.parar.store(true, Ordering::Relaxed);
    }
}

fn main() -> eframe::Result {
    theme_core::sin_avisos_de_windows();
    let icono = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icono.png")).expect("icono");
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1120.0, 700.0]).with_min_inner_size([860.0, 420.0]).with_icon(icono),
        ..Default::default()
    };
    eframe::run_native(
        "Theme Descargador",
        opciones,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            cc.egui_ctx.style_mut_of(egui::Theme::Dark, |s| {
                s.spacing.button_padding = egui::vec2(10.0, 5.0);
                s.text_styles.values_mut().for_each(|f| f.size *= 1.08);
            });
            Ok(Box::new(App::nueva()))
        }),
    )
}

# Theme Descargador

Programa gratuito para Windows que busca la música de cabecera de tus series y la guarda como `theme.mp3` en la carpeta de cada una. Jellyfin, Emby y Plex pueden reproducir ese archivo cuando abres la ficha de la serie.

**[Descargar el instalador para Windows](https://github.com/plexsrv4k-ux/ThemeDescargador/releases/latest)**

![Lista de series con los temas encontrados](docs/2-temas.png)

## Qué hace

1. Lee la carpeta donde tienes tus series, aunque estén repartidas en categorías.
2. Detecta cuáles ya tienen tema y cuáles no.
3. Busca hasta **3 temas por serie** en ThemerrDB, TMDB y YouTube.
4. Te deja escucharlos y elegir el correcto.
5. Descarga el elegido, lo recorta, iguala el volumen, añade un final suave y lo guarda en su sitio:

```
Series/
└── Prison Break (2005) {tmdb-2288}/
    ├── theme.mp3      <- lo que añade el programa
    └── Season 01/
```

Nunca reemplaza un tema que ya exista, y no cambia ni borra tus vídeos.

## Requisitos

- Windows 10 u 11 de 64 bits.
- Conexión a internet y unos 300 MB libres.
- Permiso de escritura en la carpeta de las series. Un montaje de solo lectura no sirve.

## Instalar

1. Descarga `ThemeDescargador-0.1.0-instalador.exe` desde [Releases](https://github.com/plexsrv4k-ux/ThemeDescargador/releases/latest) y ábrelo. No pide permisos de administrador.
2. El instalador no está firmado, así que Windows puede mostrar un aviso. Si lo has descargado de este repositorio, pulsa **Más información > Ejecutar de todas formas**.
3. Abre el programa y pulsa **Instalar herramientas**, solo la primera vez. Descarga yt-dlp, ffmpeg y deno (unos 270 MB) de sus páginas oficiales de GitHub y comprueba su suma SHA-256.

## Usar

### 1. Elige la carpeta

Pulsa **Elegir carpeta** y selecciona la que contiene tus series. La lista muestra cuáles ya tienen tema.

![Lista de series recién leída](docs/1-lista.png)

### 2. Busca los temas

Pulsa **Marcar visibles**, o marca solo las series que quieras, y después **1. Buscar temas**. Con **Escuchar** se abre el tema en el navegador. Si no es el correcto, elige otro en la lista desplegable.

### 3. Descarga

Pulsa **2. Descargar**. Solo se guardan los temas de las series marcadas.

![Temas guardados](docs/3-guardados.png)

### Qué significa cada estado

| Estado | Significado |
|---|---|
| Sin tema | Todavía no se ha buscado |
| Ya tiene tema | Hay un tema en la carpeta; no se toca |
| Encontrado | Sale de ThemerrDB o TMDB. Queda marcado |
| Revisar | Sale de una búsqueda en YouTube, que puede equivocarse. Escúchalo y márcalo tú |
| Revisar otro | YouTube no permite usar ese vídeo y se ha elegido el siguiente. Escúchalo y márcalo |
| Guardado | `theme.mp3` ya está en la carpeta |
| No encontrado / Error (ver) | Deja el ratón encima para ver el motivo, si se conoce |

### Usar tu propio audio

**Mi audio** convierte un archivo de tu PC (MP3, M4A, FLAC, OGG, OPUS, WAV o AAC) en el tema de esa serie.

## Ajustes

![Ventana de ajustes](docs/4-ajustes.png)

- **Duración del tema**: 30, 60 o 90 segundos, o completo. Al empezar son 60.
- **Clave de TMDB**: opcional y gratuita. Encuentra más temas en las carpetas con número de TVDB o IMDb. Se consigue en <https://www.themoviedb.org/settings/api>.
- **Actualizar yt-dlp**: úsalo si YouTube deja de funcionar.

## De dónde salen los temas

| Fuente | Qué aporta | Necesita clave |
|---|---|---|
| [ThemerrDB](https://github.com/LizardByte/ThemerrDB) | Temas elegidos por personas. Busca por `{tmdb-123}` o por título y año | No |
| [TMDB](https://www.themoviedb.org/) | Cabeceras, y convierte los números de TVDB e IMDb para encontrar más temas | Sí, gratuita y opcional |
| YouTube | Búsqueda por nombre y año | No |
| IMDb | Botón que abre la banda sonora de la serie en el navegador | No |

IMDb no ofrece los audios y no permite la lectura automática de su web, por eso solo se abre en el navegador.

## Nombres de carpeta que reconoce

| Ejemplo | Cómo la busca |
|---|---|
| `Lost (2004) {tmdb-4607}` | Por su número de TMDB, lo más exacto |
| `Lost (2004) {tvdb-73739}` | Por TVDB si hay clave de TMDB; si no, por título y año |
| `Lost (2004) {imdb-tt0411008}` | Por IMDb si hay clave de TMDB; si no, por título y año |
| `Lost (2004)` | Por título y año |

También acepta corchetes y la forma `[tvdbid-73739]`. Conviene poner el año, porque hay series distintas con el mismo nombre.

## Problemas frecuentes

- **YouTube deja de funcionar**: Ajustes > Actualizar yt-dlp.
- **YouTube está limitando las descargas**: espera un rato y busca menos series a la vez.
- **No se puede escribir en la carpeta**: comprueba que puedes crear archivos en ella desde el Explorador.
- **No suena en Jellyfin**: vuelve a escanear la biblioteca y activa las canciones de cabecera en los ajustes de pantalla de tu usuario.

## Privacidad

El programa no tiene cuentas, publicidad ni estadísticas. Solo se conecta a GitHub, ThemerrDB, TMDB y YouTube para buscar y descargar. La carpeta elegida y la clave de TMDB se guardan sin cifrar en `%APPDATA%\ThemeDescargador\config.json`, en tu PC.

## Desinstalar

Desde **Configuración > Aplicaciones** de Windows. Tus `theme.mp3` y tus ajustes se conservan.

## Compilar

Requiere [Rust](https://rustup.rs/) con las herramientas de C++ de Visual Studio y, para el instalador, [NSIS 3](https://nsis.sourceforge.io/).

```powershell
cargo test --lib
.\instalador\crear.ps1
```

El instalador queda en `dist\`. Las pruebas con internet necesitan las herramientas ya instaladas: `cargo test --test real -- --ignored`.

| Archivo | Contenido |
|---|---|
| `src/main.rs` | Ventana del programa |
| `src/series.rs` | Lectura de carpetas y nombres |
| `src/fuentes.rs`, `src/indice.rs` | Búsqueda en ThemerrDB, TMDB y YouTube |
| `src/descarga.rs` | Conversión y guardado de `theme.mp3` |
| `src/herramientas.rs`, `src/trabajo.rs` | Descarga verificada y ejecución de yt-dlp, ffmpeg y deno |
| `instalador/` | Instalador de Windows |

## Aviso legal

Para uso personal. Respeta los derechos de autor y las condiciones de cada sitio; las de YouTube restringen las descargas. Este repositorio no incluye música. Este producto usa la API de TMDB, pero no está avalado ni certificado por TMDB.

ThemerrDB es la base de temas del proyecto [Themerr](https://github.com/Themerr/Themerr). Este programa es independiente: consulta esa base, pero no incluye código de Themerr.

Licencia [MIT](LICENSE). yt-dlp, ffmpeg y deno tienen sus propias licencias y no se incluyen aquí.

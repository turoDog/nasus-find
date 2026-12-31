# nasus-find

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="README.en.md">English</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <strong>Español</strong> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.hi.md">हिन्दी</a>
</p>

Un entorno de búsqueda local ultrarrápido y de código abierto para desarrolladores de Windows y usuarios avanzados de IA (construido con Rust + Tauri v2). Diseñado como un punto de entrada local unificado, más rápido que la búsqueda del sistema y profundamente adaptado a flujos de programación e IA.

> Estado actual: MVP 2 y renovación de interfaz Command Deck completados -- sobre el índice compacto de 32 B, el servicio NTFS MFT / USN independiente de solo lectura y la búsqueda de texto completo con `tantivy 0.27` + CJK Bigram sin diccionario, incorpora barra de comandos fusionada, 8 temas completos en modo claro y oscuro, 4 fondos ambientales animados, logotipo vectorial/icono de bandeja adaptable al tema e interfaz bilingüe (zh-CN / English).

## Capturas de pantalla

**Pergamino crema cálido (Claro) -- Búsqueda de texto completo y vista previa de conversaciones de IA**

![Pergamino crema claro -- Búsqueda de texto completo y conversaciones de IA](../images/showcase-light.png)

**Cobalto crepuscular (Oscuro + Luciérnagas) -- Base de conocimiento y vista previa Markdown**

![Cobalto crepuscular oscuro -- Base de conocimiento y vista previa Markdown](../images/showcase-dark.png)

**Pino nórdico (Configuración) -- 8 temas de color, 4 fondos dinámicos, idioma y modo de indexación**

![Pino nórdico configuración -- Apariencia, fondos dinámicos y modo de indexación](../images/showcase-settings.png)

## Características principales

- **Motor de indexación compacto y concurrente**: `CompactNode` de 32 B + `StringArena` UTF-8 contiguo + `PinyinPool` disperso + prefiltrado L2 con máscara de bits de 4 B + búsqueda Top-K multihilo particionada. Probado en **60.90 MB** de RAM para 1.02 millones de nodos sintéticos, con latencias típicas de **1.92--13.31 ms**.
- **Búsqueda ultrarrápida en modo dual (Área de trabajo / Disco completo NTFS)**: La aplicación principal siempre se ejecuta sin elevación UAC mediante escaneo rápido con soporte `.gitignore` y vigilancia en tiempo real. Opcionalmente puedes instalar el servicio independiente de 311 KB `nasus-find-ntfs.exe` (un único aviso UAC explícito) para desbloquear búsqueda en todo el disco NTFS y sincronización incremental USN cada 200 ms mediante Named Pipe binario protegido con SDDL.
- **Compatible con Pinyin y CamelCase**: Soporte nativo para Pinyin completo / iniciales, abreviaturas CamelCase, sintaxis compuesta estilo Windows, penalización automática de `.gitignore` y directorios ruidosos, además de ordenación persistente por Frecency.
- **Sesiones locales de IA de solo lectura y búsqueda de texto completo (MVP 2)**: Analizadores estrictamente de solo lectura para historiales locales de Antigravity / Gemini, Codex y Claude Code. El motor integrado `tantivy 0.27` + CJK Bigram/Unigram sin diccionario permite buscar en conversaciones largas completas y directorios de conocimiento configurados (Markdown / notas / código) mediante `fts:`, `fts:ai:`, `fts:doc:` o la pestaña superior de texto completo, devolviendo fragmentos resaltados y centrando la vista previa en los turnos coincidentes. El `IndexWriter` de 15 MB se libera inmediatamente tras cada confirmación con sincronización incremental por huella, sin escanear el contenido de todo el disco.
- **Vista previa instantánea enriquecida e interacción fluida**: Resaltado de sintaxis de código, alternancia entre Markdown renderizado y código fuente, vista previa directa de imágenes de hasta 4 MB (incluyendo SVG en sandbox), exploración de directorios ordenada (clic para profundizar / doble clic para abrir), chips de filtro eliminables, historial de búsqueda y panel dividido arrastrable con memoria.
- **8 temas de superficie completa, fondos ambientales e interfaz bilingüe**: Modos Sistema / Claro / Oscuro combinados con 8 paletas completas, logotipo vectorial Radar Pulse adaptable al color activo, cambio instantáneo entre chino simplificado e inglés y 4 efectos ambientales opcionales (Tormenta con gotas en cristal, Primera nieve con acumulación, Lluvia de meteoros y Luciérnagas con anillo luminoso en el divisor; desactivado por defecto con 0 KB y pausa automática al ocultarse).
- **Experiencia completa de escritorio Windows**: Protección de instancia única con reactivación al relanzar, ocultación automática al perder el foco (con protección para diálogos nativos), detección real de IDE (Cursor / VS Code / IntelliJ IDEA, sin destellos de consola), atajo global personalizable e inicio automático sin UAC.

## Instalación y compilación desde código fuente

**Descarga directa (Recomendado)**: Obtén el instalador más reciente en [GitHub Releases](https://github.com/turoDog/nasus-find/releases):

- `nasus-find_0.1.0_x64-setup.exe` (instalador NSIS, listo para usar en modo área de trabajo sin UAC)
- `nasus-find_0.1.0_x64_en-US.msi` (paquete estándar Windows Installer MSI)
- Para habilitar la búsqueda NTFS en todo el disco, descarga opcionalmente `nasus-find-ntfs.exe`, colócalo junto al ejecutable principal y pulsa «Instalar servicio de disco completo» en Configuración.

**Desarrollo y compilación local**: Requiere Windows 10/11, Rust (`rustc` / `cargo`), Visual Studio C++ Build Tools, Node.js (verificado en v26+) y WebView2 Runtime (incluido en Windows 11).

Iniciar modo desarrollo con recarga en caliente (frontend Vite + ventana Tauri):

```powershell
npm.cmd install
npm.cmd run tauri dev
```

Compilar ejecutable independiente de lanzamiento (frontend incrustado, GUI puro) y servicio NTFS opcional:

```powershell
npm.cmd run build
cargo build -p nasus-find --release --features custom-protocol -j 1
cargo build -p nasus-find-ntfs --release -j 1
```

Los binarios se generan en `target\release\nasus-find.exe` y `target\release\nasus-find-ntfs.exe`.

Generar instaladores de Windows (NSIS / MSI):

```powershell
npm.cmd run tauri build
```

## Sintaxis de búsqueda (filtrado en tiempo real sin crecimiento de memoria)

- **Búsqueda de texto completo**: `fts:bloqueo distribuido` (busca en historiales largos de IA y documentos de conocimiento con fragmentos resaltados), `fts:ai: Redisson` (solo sesiones de IA), `fts:doc: ext:md arquitectura` (solo documentos de conocimiento), `fts:arquitectura !obsoleto` (exclusión)
- **Booleanos y exclusión**: espacio para AND (admite `"frases entre comillas"`), `|` para OR (`makefile | *.rs`), `!` para NOT (`readme !node_modules`)
- **Comodines y expresiones regulares**: `*.rs`, `User*Service.java`, `regex:^IMG_\d+`
- **Extensiones y categorías**: `ext:rs;ts;tsx`, `noext:`, `kind:code|doc|image|video|audio|archive|config`, `file:` / `folder:` / `p:` / `ai:`
- **Tamaño y fecha de modificación**: `size:>10mb`, `size:1mb..5mb`, `size:empty`, `dm:today`, `dm:7d`, `dm:2026-12-01..2026-12-30`
- **Ámbito de ruta Windows y pegado inteligente**: `D:\projects\ matcher`, `in:nasus`, `~/Desktop/`; limpia automáticamente rutas pegadas con `file:///...`, comillas o `:línea:columna`

## Atajos de teclado

- `Alt + Space` (personalizable en Configuración con respaldo automático): Mostrar / ocultar el buscador flotante globalmente
- `Ctrl + /` o `F1`: Abrir / cerrar la guía rápida de sintaxis y atajos (haz clic en cualquier ejemplo para probarlo)
- `Ctrl + ,`: Abrir / cerrar Configuración; `F5` / `Ctrl + R`: Reconstruir el índice en segundo plano
- `↑` / `↓` o `Ctrl + N` / `Ctrl + P`: Moverse por los resultados; `PageUp` / `PageDown`: Cambiar de página; `Ctrl + Tab`: Cambiar pestañas de ámbito
- `Alt + 1` ~ `Alt + 9`: Abrir directamente los elementos 1--9; `Alt + ↑ / ↓`: Recorrer el historial reciente; `Alt + P`: Mostrar / ocultar vista previa; `Ctrl + L`: Enfocar y seleccionar la barra de búsqueda
- `Enter`: Abrir con la app predeterminada; `Ctrl + Enter` / `Ctrl + O`: Mostrar en el Explorador; `Ctrl + E`: Abrir en el IDE preferido; `Ctrl + T`: Abrir terminal en el directorio
- `Ctrl + C`: Copiar ruta completa o conversación de IA; `Ctrl + Shift + C`: Copiar solo el nombre de archivo; `Esc`: Retroceder paso a paso u ocultar ventana

## Documentación

- [Hoja de ruta y verificación](../../ROADMAP.md)
- [Arquitectura del sistema](../architecture.md)

## Licencia

Distribuido bajo la licencia [MIT License](../../LICENSE).

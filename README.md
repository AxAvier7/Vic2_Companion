# Victoria II Companion

Aplicación de escritorio ligera que unifica dos herramientas de análisis de
Victoria II:

- **VickyWarAnalyzer-plus-Mods** (guerras, batallas, bajas, objetivos de guerra, mods)
- **vic2_economy_analyzer / SGEA** (economía, países, productos, PIB, historial)

## Stack

- **Núcleo:** Rust (`crates/vic2-core`) — parser Clausewitz en streaming, modelos y análisis.
- **CLI de validación:** `crates/vic2-cli` — mismo núcleo sin UI para tests de paridad.
- **Escritorio:** Tauri 2 (`src-tauri`) — binario ligero usando WebView2 del sistema.
- **Interfaz:** Svelte 5 + TypeScript + Vite (`ui`), gráficas con uPlot.
- **Recursos compartidos:** banderas PNG en `ui/public/flags` (219 archivos, ~543 KB).

## Estructura

```
crates/
  vic2-core/      librería headless (parser, modelo, análisis)
  vic2-cli/       utilidades de línea de comandos y validación
src-tauri/        backend Tauri y comandos expuestos a la UI
ui/               frontend Svelte + TypeScript
baseline/         (ignorado por git) salidas de referencia de las apps Java
```

## Estado actual (Fase 1 completa)

- [x] Tokenizer Rust zero-copy con soporte de comentarios, cadenas y cp1252.
- [x] Extracción de metadatos (`date`, `player`, `start_date`) y guerras
      (`active_war` / `previous_war`) con modelo serializable a JSON.
- [x] Paridad verificada contra VickyWarAnalyzer: 10/10 guerras en `autosave.v2`
      y 285/285 en un save GFM (`Hungary1868_03_14.v2`), sin diferencias de
      fechas, CB, batallas, bajas ni objetivos (Rust además decodifica bien los
      nombres acentuados que Java mostraba mal).
- [x] Resolución de mods (puerto de `ModFinder`): rutas del usuario, detección
      automática del mod del save (incluidas iniciales como `DoD` →
      `Divergences of Darkness`), carpeta del juego inferida desde
      `<juego>/mod/<mod>`.
- [x] Localización de países (puerto de `Localisation` + `GovernmentReader`):
      nombres por gobierno (`TAG_government`), prioridad de mods y CSV en
      UTF-8/cp1252.
- [x] Banderas de mods/juego (puerto de `ModFlags` + `TgaReader`): índice por
      carpeta, variantes por gobierno, decodificación TGA → PNG sin
      dependencias; fallback a las 219 banderas vanilla incluidas en la UI.
- [x] Módulo de guerras en la UI: resumen, buscador/filtro/orden, tabla con
      nombres y banderas localizados, detalle con participantes, objetivos de
      guerra, bajas por bando (tierra/naval) y batallas con líderes y unidades.
- [x] Ajustes persistentes (carpeta del juego y mods) con diagnóstico de la
      última carga.
- [ ] Módulo de economía y mercado — Fase 2.
- [ ] Historial/watcher y exportación — Fase 4.
- [ ] Empaquetado release y medición de tamaño — Fase 5.

## Desarrollo

### Requisitos

- Rust (toolchain estable; en Windows funciona con MSVC o GNU/MinGW)
- Node.js 20+ y npm
- Tauri CLI 2: `cargo install tauri-cli --version "^2"` o `npm install -g @tauri-apps/cli`
- WebView2 (incluido en Windows 10/11)

### Comandos

```powershell
# Probar el núcleo y el CLI
cargo test -p vic2-core
cargo run -p vic2-cli -- summary "ruta\al\save.v2"
cargo run -p vic2-cli -- wars-json "ruta\al\save.v2" --output wars.json

# Contexto enriquecido (nombres, gobierno, mods, banderas) con un mod GFM
cargo run -p vic2-cli -- context-json "ruta\Hungary1868_03_14.v2" `
    --mod "D:\...\mod\GFM" --output context.json

# Exportar una bandera (convierte TGA a PNG)
cargo run -p vic2-cli -- flag HUN --mod "D:\...\mod\GFM" --output HUN.png

# Interfaz (desde ui/)
cd ui
npm install
npm run dev
npm run build

# App de escritorio (Tauri CLI instalada como devDependency en ui/;
# el script entra en src-tauri, donde vive tauri.conf.json)
cd ui
npm run tauri dev
npm run tauri build -- --no-bundle   # ejecutable release sin instalador
```

### Notas para Windows con toolchain GNU

- Añade `C:\Strawberry\c\bin` al `PATH` para que `x86_64-w64-mingw32-gcc` esté
  disponible.
- `src-tauri` se compila solo como `rlib`: incluir `cdylib` (necesario únicamente
  para móviles) hace que el linker de MinGW falle con
  `export ordinal too large` en escritorio.
- Con MSVC este ajuste no es necesario, pero el resultado es el mismo.

## Licencias y atribuciones

El código original de VickyWarAnalyzer-plus-Mods es MIT (© Tõnis Kasekamp) y
el de vic2_economy_analyzer es BSD (© Nashetovich y colaboradores). Este
proyecto conserva esas atribuciones bajo `MIT OR BSD-3-Clause`.

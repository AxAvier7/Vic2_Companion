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

## Estado actual (Fases 1 y 2 completas)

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
- [x] **Fase 2 — Economía y mercado** (`crates/vic2-core/src/economy.rs`):
      puerto de `vic2_economy_analyzer`. Lee `common/goods.txt` (categorías,
      coste y color; los mods sobreescriben al juego base), parsea en streaming
      el save (`worldmarket`, países, fábricas, provincias, POPs, RGO y
      artesanos) y calcula precios, inflación, tendencias, oferta/demanda,
      consumo, producción vendida, PIB por país y sector, PIB per cápita,
      empleo/desempleo RGO y fábricas, salarios, ingresos de oro, exportaciones
      e importaciones. Localiza nombres de países y bienes reutilizando
      `localisation`.
- [x] **Paridad económica contra Java** (`baseline/compare-eco.cjs`):
      `autosave.v2` (vanilla) → 128 países y 48 productos, 0 diferencias;
      `Hungary1868_03_14.v2` (GFM) → 262 países y 56 productos, únicamente
      difiere el orden de `JAN`/`KWT` (ambos con PIB 0; Java desempata con un
      `HashMap` no determinista). Análisis en ~0,36 s (vanilla) y ~1,3 s (GFM).
- [x] Módulo de economía en la UI: subpestañas **Resumen** (KPIs, mercado
      mundial, top países por PIB, productos más inflados y mayor consumo),
      **Países** (buscador, orden por columnas, tabla y detalle con desglose
      por producto) y **Productos** (filtro por categoría, orden, tabla y
      detalle con desglose por país y gráficas de barras con uPlot).
- [ ] Historial/watcher y exportación — Fase 4.
- [ ] Empaquetado release y medición de tamaño — Fase 5.

### Desviaciones deliberadas respecto a `vic2_economy_analyzer`

- El país sintético `TOT` (provincias sin dueño) no entra en el ranking ni en
  los totales. Java lo puntúa como nº 1 y lo autoacumula, deformando puestos,
  `gdpPart` y `actualSupply`.
- `product.actualSupply` es la suma limpia de lo vendido por cada país (Java la
  contamina con `TOT` y duplica ventas).
- `gdpPart` se calcula sobre el PIB total real y los valores `NaN`/`Inf` de
  Java (p. ej. desempleo sin mano de obra) se emiten como `0`.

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

# Análisis económico completo (mercado, países, productos, PIB)
cargo run -p vic2-cli -- economy-json "ruta\autosave.v2" `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" --output eco.json
cargo run -p vic2-cli -- economy-json "ruta\Hungary1868_03_14.v2" `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" `
    --mod "D:\...\Victoria.II.v3.04.Incl.All.DLCs\mod\GFM" --output eco-gfm.json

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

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
- **Recursos compartidos:** banderas PNG vanilla en `ui/public/flags`
  (219 archivos, ~543 KB). Las banderas de países se resuelven en tiempo de
  carga desde los mods activos y el juego base (TGA → PNG); las vanilla
  empaquetadas son solo el último fallback.

## Estructura

```
crates/
  vic2-core/      librería headless (parser, modelo, análisis)
  vic2-cli/       utilidades de línea de comandos y validación
src-tauri/        backend Tauri y comandos expuestos a la UI
ui/               frontend Svelte + TypeScript
baseline/         (ignorado por git) salidas de referencia de las apps Java
```

## Estado actual (Fases 1–6 completas)

- [x] Tokenizer Rust zero-copy con soporte de comentarios, cadenas y cp1252.
- [x] Extracción de metadatos (`date`, `player`, `start_date`) y guerras
      (`active_war` / `previous_war`) con modelo serializable a JSON.
- [x] Paridad verificada contra VickyWarAnalyzer: 10/10 guerras en `autosave.v2`
      y 285/285 en un save GFM (`Hungary1868_03_14.v2`), sin diferencias de
      fechas, CB, batallas, bajas ni objetivos (Rust además decodifica bien los
      nombres acentuados que Java mostraba mal).
- [x] Resolución de mods (puerto de `ModFinder`): varias rutas de mods del
      usuario en orden de prioridad, detección automática del mod del save por
      carpeta, nombre o iniciales (`DoD` → `Divergences of Darkness`),
      búsqueda en `<juego>/mod` y Documentos con `.mod` (`name`, `user_dir`,
      `dependencies`), carga automática de dependencias (p. ej. submods de GFM)
      y carpeta del juego inferida desde `<juego>/mod/<mod>`.
- [x] Localización de países (puerto de `Localisation` + `GovernmentReader`):
      nombres por gobierno (`TAG_government`), precedencia mod1 → mod2 → juego
      por carpeta (un mod de menor prioridad no pisa nombres del de mayor) y
      CSV en UTF-8/cp1252.
- [x] Banderas de mods/juego (puerto de `ModFlags` + `TgaReader`): índice por
      carpeta para todos los mods y el juego, variantes por gobierno,
      decodificación TGA → PNG sin dependencias y fallback si el archivo de
      mayor prioridad está corrupto; en la UI se muestran en guerras, economía y
      gráficas con recarga correcta al cambiar de save/mods.
- [x] Iconos de productos desde las hojas de sprites del juego/mods
      (`GFX_resources` en `interface/core.gfx` → DDS 32/16 bits, DXT1/3/5 o TGA):
      cada mod resuelve sus propios bienes con su `common/goods.txt` y su hoja,
      respetando prioridad mod1 → mod2 → juego; así los productos exclusivos de
      un mod muestran su icono real y, si una capa no tiene hoja propia, no se
      reutiliza una posición incorrecta de otra hoja (se busca el bien por
      nombre en capas inferiores). En la UI aparecen en Economía (resumen,
      países, productos y detalle) e Historial, con recarga al cambiar de save y
      swatch de color como fallback si no hay icono.
- [x] Módulo de guerras en la UI: resumen, buscador/filtro/orden, tabla con
      nombres y banderas localizados, detalle con participantes, objetivos de
      guerra (incluidas banderas de objetivos), bajas por bando (tierra/naval)
      y batallas con líderes y unidades.
- [x] Ajustes persistentes (carpeta del juego y mods) con diagnóstico de la
      última carga, selección múltiple de carpetas de mods y reordenación de
      prioridad.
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
      detalle con desglose por país y gráficas de barras con uPlot con
      banderas y nombres completos al pasar el cursor).
- [x] **Fase 4 — Historial, comparación, watcher y exportación**
      (`crates/vic2-core/src/history.rs`, `export.rs`):
      - Cada save analizado se registra como snapshot ligero (`Snapshot` en JSON
        camelCase: metadatos, fecha de juego, guerras, nombres de países y, si ya
        está lista, la economía con PIB/población/precios). El historial se
        guarda en la carpeta de datos de la app (`history/index.json` +
        `history/snapshots/<id>.json`, escritura atómica) y se lista del más
        reciente al más antiguo.
      - Deduplicación por ruta + fecha de juego + tamaño + fecha de modificación
        + mods: volver a analizar el mismo save no crea otro snapshot; si el
        snapshot existente se guardó solo con guerras y después llega la
        economía, se actualiza en sitio conservando `id` y `savedAtMs`.
        Mismo instante con datos distintos recibe sufijo `-2`, `-3`…
      - Comparativa entre dos snapshots (`compare_snapshots`): KPIs de totales
        (PIB, población, PIB per cápita, consumo/exportación/importación,
        ingresos de oro, precio medio, guerras, batallas y bajas), variación por
        país (Δ PIB, Δ %, puesto, población, PIB per cápita, entradas/salidas),
        por producto (precio, Δ %, inflación, oferta/demanda/consumo) y guerras
        iniciadas, finalizadas y en curso, con días de juego transcurridos.
      - Exportación JSON y CSV (RFC 4180, CRLF, UTF-8 con BOM, números con
        punto decimal): análisis actual de guerras (`wars-json`, `wars-csv`,
        `battles-csv`, `countries-csv`) y economía (`economy-json`,
        `economy-summary-csv`, `economy-countries-csv`,
        `economy-products-csv`), snapshots (`snapshot-json`) y comparativas
        (`comparison-json`, `comparison-summary-csv`,
        `comparison-countries-csv`, `comparison-products-csv`,
        `comparison-wars-csv`). La UI añade menús «Exportar» en Guerras y
        Economía, exportación en Historial y PNG de la gráfica Top 10 países por
        PIB.
      - Vigilancia de carpeta de saves por sondeo ligero (sin dependencias y
        sin eventos del sistema): espera a que el `.v2` más reciente esté
        estable durante un intervalo completo antes de avisar, ignora los saves
        existentes al iniciar y emite el evento Tauri `save-changed`; la UI
        recarga el save automáticamente o solo avisa según Ajustes.
      - Pestaña **Historial** en la UI: listado, selección desde/hasta con
        invertir orden, tarjetas de totales, tablas filtrables y ordenadas por
        magnitud de cambio, guerras y acciones de exportar/eliminar; se refresca
        sola al terminar cada análisis.
- [x] Empaquetado release y medición de tamaño — Fase 5: ejecutable portable
  `vic2-companion.exe` de ~4,3 MiB con perfil release optimizado (`strip`,
  `lto`, `opt-level = "s"`, `panic = "abort"`) y compilación con remapeo de
  rutas (`scripts/build-release.ps1`) para no incluir rutas ni usuario locales.
  El script también genera `vic2-companion-v<versión>-windows-x64.zip` con el
  ejecutable y `WebView2Loader.dll`: la toolchain GNU enlaza ese DLL
  dinámicamente y el `.exe` suelto no arranca si no está junto a él.
- [x] **Fase 6 — Evolución** (`crates/vic2-core/src/evolution.rs`,
  `scan.rs`, pestaña «Evolución»):
  - Línea temporal construida con todos los snapshots con economía del
    historial, un punto por fecha de juego; los duplicados de fecha se
    combinan prefiriendo el snapshot extendido y el más reciente. La pestaña
    lista las cabeceras (`.v2`, fecha de juego, país, mods, estado en el
    historial) de los saves de una carpeta y deja al usuario marcar qué saves
    incluir antes de analizarlos con la configuración de juego/mods de Ajustes;
    cada archivo seleccionado se registra ordenado por fecha y muestra su
    progreso (un error no aborta el resto). Avisa si la selección mezcla países
    o mods de partida distintos.
  - Series mundiales y por país: PIB total, PIB per cápita, cuota mundial del
    PIB, exportaciones, importaciones, ingresos de oro, población,
    crecimiento demográfico, alfabetización, militancia, conciencia, brigadas
    y fuerza militar (hombres), barcos y fuerza naval.
  - Desgloses por país y mundo de tipos de POP (`farmers`, `craftsmen`…),
    culturas/etnias y religiones con población y porcentaje por fecha; los
    nombres de culturas/religiones se localizan desde `localisation/text.csv`.
    Los snapshots antiguos sin estos datos siguen cargando
    (`hasEvolution=false`) y se completan al volver a analizarlos.
  - Vista **Mundo** o selector de país con bandera, tarjetas de indicadores,
    gráficos de línea uPlot por fecha, rankings de barras o **pastel**
    conmutable (con «Otros»/«Resto del mundo» y exportación PNG), tablas
    filtrables, comparación mundial en la última fecha (PIB, población,
    ejército y marina, con salto directo a cada país) y exportación
    JSON/CSV/PNG.
  - CLI: `history-scan`, `evolution-json` y `evolution-export` (kinds
    `evolution-json`, `evolution-world-csv`, `evolution-countries-csv`,
    `evolution-cultures-csv`, `evolution-religions-csv`,
    `evolution-pop-types-csv`, con `--tag` para el ámbito de país).

### Desviaciones deliberadas respecto a `vic2_economy_analyzer`

- El país sintético `TOT` (provincias sin dueño) no entra en el ranking ni en
  los totales. Java lo puntúa como nº 1 y lo autoacumula, deformando puestos,
  `gdpPart` y `actualSupply`.
- `product.actualSupply` es la suma limpia de lo vendido por cada país (Java la
  contamina con `TOT` y duplica ventas).
- `gdpPart` se calcula sobre el PIB total real y los valores `NaN`/`Inf` de
  Java (p. ej. desempleo sin mano de obra) se emiten como `0`.

### Mods, prioridad y banderas

- Se pueden cargar varios mods a la vez. En **Ajustes** se añaden una o varias
  carpetas (o la carpeta `mod` que los contiene), se pegan rutas separadas por
  `;` o se reordena la lista con ↑/↓. **El orden de la lista es la prioridad**:
  ante el mismo nombre de país, bien o bandera gana el mod situado más arriba;
  todos los mods tienen prioridad sobre el juego base, que actúa como último
  fallback.
- Si no se indica la carpeta del juego, se deduce de una ruta con forma
  `<juego>/mod/<mod>`.
- El mod del save se detecta automáticamente por la carpeta que contiene
  `save games` (nombre, `user_dir` del `.mod` o iniciales) y se añade con sus
  dependencias declaradas en el `.mod`. Los saves vanilla no aplican mods
  automáticos.
- Las banderas se indexan para todos los mods activos y el juego. La bandera
  mostrada sigue la forma de gobierno real del país en el save: se lee
  `common/governments.txt` de los mods y del juego para obtener su `flagType`
  (`republic`, `monarchy`, `communist`, `fascist`, `slot1`…) y se elige
  `TAG_<flagType>` (por ejemplo `ARG_republic` para una democracia en GFM o
  `ENG_monarchy` para el Reino Unido); si esa variante no existe, se usa
  `TAG`. Si un archivo no se puede decodificar se prueba el siguiente
  candidato y, por último, `/flags/TAG.png` empaquetado.
- Al cambiar de save se invalidan las cachés de banderas y las cargas
  asíncronas obsoletas (secuencia en backend y época en frontend), de modo que
  una economía lenta de un save anterior no pisa las banderas del nuevo.

### Historial, exportación y watcher (Fase 4)

- El backend Tauri cachea el último análisis de guerras y economía por ruta
  para que grabar un snapshot o exportar no reenvíe los JSON completos por IPC;
  cargar un save nuevo limpia la economía anterior y las peticiones antiguas no
  pisan las más recientes. Las mutaciones del historial están serializadas.
- **Dónde se guarda:** en Windows, `%APPDATA%\com.vic2companion.app\history`
  (`index.json` y `snapshots\`). En Ajustes se muestra la carpeta y se activa o
  desactiva el autoguardado de snapshots, la recarga automática y la vigilancia
  con su intervalo (1, 2 o 5 s) y arranque automático.
- **Exportaciones:** los CSV usan CRLF, escapado RFC 4180 y BOM UTF-8, con
  punto decimal invariante (sin coma decimal) para que Excel y otras hojas de
  cálculo los lean igual; los valores no finitos se escriben como `0`. El PNG de
  la gráfica compone el canvas de uPlot sobre fondo oscuro con título y el
  diálogo nativo elige el destino; el backend decodifica base64 y escribe el
  archivo.

## Desarrollo

### Requisitos

- Rust (toolchain estable; en Windows funciona con MSVC o GNU/MinGW)
- Node.js 20+ y npm
- Tauri CLI 2: `cargo install tauri-cli --version "^2"` o `npm install -g @tauri-apps/cli`
- WebView2 (incluido en Windows 10/11)

### Comandos

```powershell
# Probar el núcleo (incluye tests multi-mod y resolución de dependencias)
cargo test --workspace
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

# Varios mods a la vez: el primero tiene mayor prioridad
cargo run -p vic2-cli -- context-json "ruta\Hungary1868_03_14.v2" `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" `
    --mod "D:\...\mod\GFM" --mod "D:\...\mod\GFM More Cultures" `
    --output context-mods.json

# Exportar una bandera (convierte TGA a PNG); --government usa el flagType
# de common/governments.txt (aquí GFM: democracy -> republic)
cargo run -p vic2-cli -- flag ARG --government democracy `
    --mod "D:\...\mod\GFM" --output ARG.png

# Exportar el icono de un producto desde la hoja del juego o de un mod
cargo run -p vic2-cli -- product-icon sugar `
    --mod "D:\...\mod\GFM" --output sugar.png
cargo run -p vic2-cli -- product-icon computers `
    --mod "D:\...\mod\NWO" --output computers.png

# Exportar análisis actual a JSON/CSV (kinds: wars-json, wars-csv,
# battles-csv, countries-csv, economy-json, economy-summary-csv,
# economy-countries-csv, economy-products-csv)
cargo run -p vic2-cli -- export "ruta\autosave.v2" --kind economy-countries-csv `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" --output paises.csv
cargo run -p vic2-cli -- export "ruta\Hungary1868_03_14.v2" --kind economy-json `
    --mod "D:\...\mod\GFM" --output eco-gfm.json

# Historial: grabar snapshots (deduplica; --no-economy guarda solo guerras)
cargo run -p vic2-cli -- history-record "ruta\autosave.v2" `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" --data-dir C:\temp\vic2-history
cargo run -p vic2-cli -- history-list --data-dir C:\temp\vic2-history

# Comparar dos snapshots y exportar la comparativa
cargo run -p vic2-cli -- history-compare s1700000000000 s1700001000000 `
    --data-dir C:\temp\vic2-history --kind comparison-summary-csv `
    --output comparativa.csv
cargo run -p vic2-cli -- history-export s1700000000000 `
    --data-dir C:\temp\vic2-history --output snapshot.json
cargo run -p vic2-cli -- history-delete s1700000000000 --data-dir C:\temp\vic2-history

# Evolución: analizar una carpeta de saves, construir el timeline y exportar
cargo run -p vic2-cli -- history-scan "ruta\a\save games" `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" `
    --data-dir C:\temp\vic2-history --output escaneo.json
cargo run -p vic2-cli -- evolution-json --data-dir C:\temp\vic2-history `
    --output evolucion.json
cargo run -p vic2-cli -- evolution-export --kind evolution-cultures-csv `
    --tag MUS --data-dir C:\temp\vic2-history --output culturas-mus.csv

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

# Release limpio para distribuir (remapea las rutas locales del usuario en el .exe)
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
```

El build directo con Cargo requiere la feature `custom-protocol`
(`cargo build --release --manifest-path src-tauri\Cargo.toml --features custom-protocol`);
sin ella Tauri usa `devUrl` y el ejecutable intenta abrir `http://localhost:1420`.

`scripts\build-release.ps1` compila la UI y el binario con
`--remap-path-prefix` para que el `.exe` distribuible no incruste rutas locales
como `C:\Users\<usuario>\...`; úsalo para preparar releases públicos.

En GitHub se mantiene publicada únicamente la **release más reciente**: al
publicar una versión nueva se eliminan las releases y etiquetas antiguas para
que la página de Releases no acumule binarios obsoletos.

### Notas para Windows con toolchain GNU

- Añade `C:\Strawberry\c\bin` al `PATH` para que `x86_64-w64-mingw32-gcc` esté
  disponible.
- `src-tauri` se compila solo como `rlib`: incluir `cdylib` (necesario únicamente
  para móviles) hace que el linker de MinGW falle con
  `export ordinal too large` en escritorio.
- Con MSVC este ajuste no es necesario, pero el resultado es el mismo.

## Licencias y atribuciones

Victoria II Companion forkifica, unifica y mejora dos herramientas originales
de análisis de Victoria II, cuyos créditos se muestran también en la pestaña
**Ajustes**:

- **VickyWarAnalyzer** — [TKasekamp/VickyWarAnalyzer](https://github.com/TKasekamp/VickyWarAnalyzer)
  (y sus mejoras VickyWarAnalyzer-plus-Mods): base del análisis de guerras,
  batallas, bajas y objetivos de guerra. Licencia MIT, © Tõnis Kasekamp.
- **vic2_economy_analyzer** — [aekrylov/vic2_economy_analyzer](https://github.com/aekrylov/vic2_economy_analyzer):
  base del análisis económico, mercado mundial, PIB, población y productos.
  Licencia BSD, © Nashetovich y colaboradores.

Este proyecto conserva esas atribuciones bajo `MIT OR BSD-3-Clause`.

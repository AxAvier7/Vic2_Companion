**Español** | [English](HOW_TO_RUN.md)

# Cómo ejecutar Victoria II Companion (estado actual, Fases 1–6)

Guía breve para compilar, arrancar y probar la app con lo implementado hasta la Fase 6 (guerras, economía, multi-mod/banderas, historial, comparación, comparador libre, evolución, watcher y exportación).

## 1. Requisitos

- Windows 10/11 con WebView2.
- Rust estable (toolchain GNU/MSVC). En este proyecto se usó GNU:
  `stable-x86_64-pc-windows-gnu`.
- Node.js 20+ y npm.
- Si usas la toolchain GNU: añade `C:\Strawberry\c\bin` al `PATH` para tener
  `x86_64-w64-mingw32-gcc`.
- Tauri CLI ya está como `devDependency` en `ui/`; no hace falta instalarla global.

```powershell
$env:Path="$env:USERPROFILE\.cargo\bin;C:\Strawberry\c\bin;$env:Path"
cd ui
npm install
cd ..
```

## 2. Arranque rápido (binario release ya compilado)

```powershell
.\src-tauri\target\release\vic2-companion.exe
```

## 3. Compilar y ejecutar

### Desarrollo (recarga de UI y backend Tauri)

```powershell
cd ui
npm run tauri dev
```

### Release

```powershell
$env:Path="$env:USERPROFILE\.cargo\bin;C:\Strawberry\c\bin;$env:Path"
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1

# Después de publicar el release: elimina builds temporales
powershell -ExecutionPolicy Bypass -File scripts\clean-release-temp.ps1
```

El ejecutable resultante queda en `src-tauri\target\release\vic2-companion.exe`
(la UI se compila antes automáticamente en `ui\dist`). El script remapea las
rutas locales para que el `.exe` no incruste tu nombre de usuario ni rutas
`C:\Users\...`; usa este método para distribuir el binario.

El script también crea `vic2-companion-v<versión>-windows-x64.zip` junto al
`.exe` versionado, e imprime el SHA-256 de ambos. **Distribuye el ZIP**: la
toolchain GNU necesita `WebView2Loader.dll` en la misma carpeta que el
ejecutable. El `.exe` suelto falla en equipos sin ese DLL.

En la página de Releases de GitHub solo se conserva la versión más reciente
(las releases y etiquetas antiguas se eliminan al publicar una nueva).

### Alternativa manual (UI + binario)

```powershell
cd ui
npm run build
cd ..
$env:Path="$env:USERPROFILE\.cargo\bin;C:\Strawberry\c\bin;$env:Path"
cargo build --release --manifest-path src-tauri\Cargo.toml --features custom-protocol
.\src-tauri\target\release\vic2-companion.exe
```

> **Importante:** no uses `cargo build --release` a secas. Sin la feature
> `custom-protocol` Tauri compila la app en modo desarrollo y el `.exe` intenta
> abrir `http://localhost:1420` (`ERR_CONNECTION_REFUSED`). Usa
> `npm run tauri build -- --no-bundle` o añade `--features custom-protocol`.
> `tauri dev` no necesita ese flag porque ahí sí debe cargar el servidor Vite.

### Solo frontend en navegador (sin backend)

```powershell
cd ui
npm run dev
```

Sirve para revisar el aspecto, pero historial, exportación, diálogo nativo y
watcher solo funcionan en la app Tauri.

## 4. Primeros pasos en la app

1. **Ajustes**
   - Elige el idioma de la interfaz (español o inglés). El cambio es inmediato
     y se guarda en el equipo. Están traducidas todas las pestañas: interfaz
     general, Ajustes, Resumen, País, Guerras, Economía, Mapa, Historial,
     Comparador y Evolución.
   - Indica la carpeta de Victoria II (opcional si los mods están en `<juego>\mod`,
     pero necesaria para leer el mapa político si ningún mod aporta `map/`).
   - Añade una o varias carpetas de mods; **el orden es la prioridad** (arriba gana).
   - Configura historial/vigilancia: carpeta de saves, intervalo (1/2/5 s),
     auto-inicio, recarga automática y autoguardado de snapshots.
2. **Leer save**
   - Pega la ruta de un `.v2` o elige el archivo con `…` y pulsa **Leer save**.
   - Se muestran primero las guerras y después la economía en segundo plano.
3. **Resumen / País / Guerras / Economía**
   - En **País** elige cualquier país (o usa el buscador) para ver su ficha
     completa: gobierno, capital, puesto por PIB, población, PIB per cápita,
     alfabetización, militancia, conciencia, culturas/etnias, religiones, tipos
     de POP, ejército y marina, esfera y relaciones, sectores económicos y
     guerras. Desde la ficha puedes saltar a Evolución, Historial, Comparador,
     Economía o Guerras; también hay accesos a la ficha desde Resumen, Economía
     y Guerras.
   - Explora guerras, países (con su esfera y si son puppet o subestado de otro
     país), productos, las 8 esferas de influencia y gráficas. Cada esfera
     incluye su PIB, porcentaje del PIB mundial, reparto del PIB entre sus
     países, producción por producto, población, ejércitos, armadas, comercio,
     ingresos de oro y los puppets/subestados marcados dentro de sus países
     (sin una sección aparte). Los productos muestran el icono de la hoja del
     mod/juego (con swatch de color si faltara).
   - El PIB es el valor añadido con recetas (producción menos insumos a precio
     de mercado, sin truncar bienes ni actividades), con desglose por sector
     (RGO, fábricas y artesanos), PIB real a precios base y deflactor
     (nominal / real × 100). El detalle de país, productos y esferas muestra
     valor añadido nominal y real; si falta `common/production_types.txt` se
     usa la estimación legacy.
   - Pulsa **Esc** o **Backspace** (fuera de un campo de texto) para volver a
     la pestaña anterior.
   - Usa **Exportar** para JSON/CSV y **PNG** en la gráfica Top 10 países.
4. **Mapa**
   - Abre la pestaña **Mapa** tras cargar un save. El mapa se dibuja a la
     resolución nativa de `map/provinces.bmp` usando `map/definition.csv`,
     `map/default.map` (agua y zonas marítimas), `map/region.txt` (estados y su
     localización) y los colores de país de tu instalación de Victoria II y de
     los mods activos (los mods tienen prioridad y el mapa se cachea hasta que
     cambien esos archivos).
   - Elige una categoría (**Político**, **Diplomático**, **Económico** o
     **Social**) y un tema dentro de ella. Político incluye país dueño,
     provincias y estados. Diplomático incluye esferas de influencia (color
     del líder, miembros más claros y rayado para títeres/subestados) y
     relaciones de dependencia (color del soberano; independientes en gris).
     Económico incluye PIB total, PIB real, PIB per cápita, PIB real per
     cápita, deflactor, PIB RGO/fábricas/artesanos, producto seleccionado
     (producción vendida o exportación neta), producto principal (con filtro de
     categoría), ingresos de oro, exportaciones, importaciones, balanza
     comercial, desempleo, industrialización y salarios RGO/fábrica. Social
     incluye población por provincia, densidad aproximada, alfabetización,
     militancia, conciencia, cultura dominante, religión dominante y POP
     dominante. Los temas que dependen de la economía muestran un aviso y un
     botón de reintento mientras la economía termina de cargar o si falló.
   - Pasa el cursor por una provincia para ver su bandera, nombre, estado,
     dueño, controlador, población y las filas del tema activo; haz clic en una
     provincia para abrir la ficha de su país.
   - Usa la rueda del ratón o los botones **+ / −** para hacer zoom; con el mapa
     ampliado, arrastra para moverlo. Pulsa el porcentaje para volver al 100 %.
   - Usa la lista o el buscador lateral para seleccionar un país (se resalta con
     un contorno dorado, muestra el valor del tema activo y su recuento solo
     incluye provincias visibles) y pulsa **Abrir ficha** (o haz doble clic en
     la fila) para ver su ficha. La tarjeta del país seleccionado añade las
     filas del tema activo y la leyenda muestra swatches o escala, «sin datos»
     y el país seleccionado, con un botón para quitarlo.
   - **Restablecer vista** limpia la búsqueda, la selección y el zoom;
     **Exportar PNG** guarda la vista activa completa con el título del tema
     (incluido el producto si procede) y la fecha.
   - Si faltan `map/provinces.bmp`, `map/definition.csv` o la carpeta del juego,
     la pestaña muestra un error claro en el idioma activo.
5. **Historial**
   - Cada análisis se guarda como snapshot (si está activado).
   - Selecciona **Desde (base)** y **Hasta (nuevo)**, pulsa **Comparar** y revisa
     KPIs, países, productos y guerras.
   - Exporta la comparativa a JSON/CSV o elimina snapshots.
   - Datos en: `%APPDATA%\com.vic2companion.app\history`.
6. **Comparador**
   - Elige el modo **Dos países** (mismo snapshot, dos países distintos) o
     **Dos fechas** (dos snapshots; cada lado puede ser un país o **Mundo**).
   - Selecciona los lados A y B con su buscador de país o usa el botón para
     intercambiarlos; el resultado se actualiza al instante. Si abres el
     comparador desde la ficha de un país, ese país se preselecciona como A.
   - Revisa las tarjetas A/B (puesto por PIB, PIB, PIB real, deflactor,
     población, PIB per cápita, PIB real per cápita, sectores, alfabetización,
     militancia, brigadas y barcos), las barras comparativas, la trayectoria
     histórica (elige la métrica, incluido PIB real y deflactor) y la tabla de
     métricas con el lado más favorable y el cambio resaltados. También incluye
     productos del mercado mundial, desgloses de población y sociedad y guerras
     entre fechas.
   - Exporta a JSON o CSV (métricas, productos, sociedad) con etiquetas en el
     idioma activo. Los linajes del historial se aplican a ambos lados.
7. **Evolución**
   - La línea temporal usa los snapshots con economía del historial (un punto
     por fecha de juego; los duplicados se combinan).
   - En «Analizar carpeta de saves» elige la carpeta con `.v2` y pulsa
     **Listar saves**: verás cada archivo con su fecha de juego, país, mods y
     si ya está en el historial. Marca solo los saves de la partida que quieras
     incluir (o usa **Seleccionar todos**, **Solo pendientes** / **Ninguno** y
     el filtro); también puedes seleccionar varias saves a la vez con
     **Shift+clic** o arrastrando el ratón sobre la lista. Pulsa
     **Analizar seleccionados**: se analizan con el
     juego/mods de Ajustes, se registran ordenados por fecha y se muestra el
     resultado por archivo. Si mezclas países o mods de partida distintos, la
     app avisa antes de combinar sus series. La selección de saves se
     conserva al cambiar de pestaña y volver a Evolución.
   - Alterna entre **Mundo**, el **país del jugador** (siempre como segunda
     opción) y cualquier otro país; usa el buscador para filtrar la lista por
     nombre o etiqueta. Para ver PIB,
     PIB real, deflactor, PIB por sector, PIB per cápita (nominal y real),
     cuota mundial, comercio, oro, población, crecimiento, alfabetización,
     militancia/conciencia, tipos de POP, culturas/etnias, religiones, ejército
     y marina en gráficas de línea por fecha, rankings de barras, tablas y
     comparación mundial.
   - En los rankings de desgloses y de comparación mundial puedes cambiar entre
     **Barras** y **Pastel**; el pastel muestra porcentajes, leyenda con
     detalle al pasar el cursor (y permite seleccionar un país en la leyenda de
     la comparación mundial) y se puede exportar a PNG.
   - «Exportar ▾» guarda JSON/CSV (mundo, países o desglose del ámbito
     seleccionado) y el botón **PNG** de cada gráfica clave la exporta como
     imagen.
   - **Linaje y predecesores por save:** con un país seleccionado (o el país
     del jugador en Mundo) aparece un panel **plegable/desplegable** (empieza
     plegado; pulsa su título para mostrar las saves). Puedes asignar como
     máximo un país con tag distinto al actual de esa save para representarlo en
     fechas anteriores, usando una sugerencia (con su motivo) o el selector libre
     con buscador de cualquier país presente en la save. Si el tag actual ya
     existe en una save, esa save no permite elegir predecesor y se cuenta a sí
     misma (se ignora con aviso cualquier vínculo guardado ahí). Al asignar un
     predecesor, su tag se aplica automáticamente en todas las saves anteriores
     o posteriores donde exista ese tag y falte el actual (sin reemplazar otro
     predecesor explícito ni saltarse conflictos con otros linajes).
     Los vínculos se guardan por id de snapshot en `history\lineages.json`, no
     modifican los snapshots y solo afectan a la partida/mod del historial; se
     aplican a las series, totales mundiales, desgloses, comparaciones y
     exportaciones (que incluyen tag original y linaje). Al borrar un snapshot
     se eliminan sus vínculos.
8. **Preferencias de vista**
   - La app recuerda por pestaña la pestaña activa, las columnas visibles, el
     orden, los filtros, los rangos, las búsquedas y la selección de países,
     snapshots y saves. En las tablas puedes ocultar o mostrar columnas con el
     botón **Columnas**.
   - Pulsa **Restablecer vista** en la cabecera de una pestaña para devolver
     solo esa pestaña a sus valores por defecto (filtros vacíos, orden inicial,
     todas las columnas visibles y selección por defecto).
9. **Watcher**
   - En Ajustes pulsa **Iniciar vigilancia** sobre la carpeta de saves.
   - Al guardar la partida, espera a que el `.v2` esté estable y avisa;
     recarga solo si la recarga automática está activada.

## 5. Comprobaciones y pruebas

```powershell
$env:Path="$env:USERPROFILE\.cargo\bin;C:\Strawberry\c\bin;$env:Path"

# Núcleo + CLI
cargo test --workspace

# Backend Tauri
cargo test --manifest-path src-tauri\Cargo.toml

# Frontend
cd ui
npm run check
npm run build
```

## 6. CLI de validación (crates/vic2-cli)

```powershell
# Exportar el icono de un producto (PNG desde la hoja del mod/juego)
cargo run -p vic2-cli -- product-icon precious_goods `
    --mod "D:\...\mod\Divergences of Darkness" --output precious_goods.png

# Exportar análisis actual (kinds: wars-json, wars-csv, battles-csv,
# countries-csv, economy-json, economy-summary-csv, economy-countries-csv,
# economy-products-csv)
cargo run -p vic2-cli -- export "ruta\autosave.v2" --kind economy-countries-csv `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" --output paises.csv

# Grabar y listar snapshots
cargo run -p vic2-cli -- history-record "ruta\Hungary1868_03_14.v2" `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" `
    --mod "D:\...\mod\GFM" --data-dir C:\temp\vic2-history
cargo run -p vic2-cli -- history-list --data-dir C:\temp\vic2-history

# Comparar dos snapshots (ids devueltos por history-list)
cargo run -p vic2-cli -- history-compare s1700000000000 s1700001000000 `
    --data-dir C:\temp\vic2-history --kind comparison-summary-csv `
    --output comparativa.csv

# Exportar snapshot o borrarlo
cargo run -p vic2-cli -- history-export s1700000000000 `
    --data-dir C:\temp\vic2-history --output snapshot.json
cargo run -p vic2-cli -- history-delete s1700000000000 --data-dir C:\temp\vic2-history

# Evolución: analizar todos los .v2 de una carpeta (--mod repetible y --game-dir)
cargo run -p vic2-cli -- history-scan "ruta\a\save games" `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" --mod "D:\...\mod\GFM" `
    --data-dir C:\temp\vic2-history --output escaneo.json

# Timeline completo en JSON y exportaciones CSV (mundo, países o desglose)
cargo run -p vic2-cli -- evolution-json --data-dir C:\temp\vic2-history `
    --output evolucion.json
cargo run -p vic2-cli -- evolution-export --kind evolution-world-csv `
    --data-dir C:\temp\vic2-history --output mundo.csv
cargo run -p vic2-cli -- evolution-export --kind evolution-cultures-csv `
    --tag MUS --data-dir C:\temp\vic2-history --output culturas-mus.csv

# kinds de evolution-export: evolution-json, evolution-world-csv,
# evolution-countries-csv, evolution-cultures-csv, evolution-religions-csv,
# evolution-pop-types-csv (--tag elige país en los tres desgloses; sin --tag, mundo)
```

## 7. Créditos y atribuciones

Este proyecto integra y amplía dos proyectos originales:

- **VickyWarAnalyzer** — https://github.com/TKasekamp/VickyWarAnalyzer
  (MIT, © Tõnis Kasekamp).
- **vic2_economy_analyzer** — https://github.com/aekrylov/vic2_economy_analyzer
  (BSD, © Nashetovich y colaboradores).

Atribuciones conservadas bajo `MIT OR BSD-3-Clause`; también aparecen en
**Ajustes → Créditos y atribuciones**.

Más detalle en `README.md`.

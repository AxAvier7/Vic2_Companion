**Español** | [English](README.en.md)

# Victoria II Companion

Aplicación de escritorio ligera y portable para analizar partidas de **Victoria II**. Funciona con el juego base y con mods, sin necesitar Java.

## Funciones principales

- **Guerras:** resumen, búsqueda, filtros y orden; participantes, objetivos de guerra, bajas por bando y batallas con líderes y unidades.
- **Ficha de país:** pestaña propia con buscador y selector de países; muestra gobierno, capital, puesto por PIB, población, PIB per cápita, alfabetización, militancia, conciencia, culturas/etnias, religiones, tipos de POP, ejército y marina con tipos de unidad, esfera y relaciones (líder, miembros, puppet, subestado), principales sectores económicos y guerras del país. Incluye accesos directos a Evolución, Historial, Economía y Guerras, además de enlaces a la ficha desde Resumen, Economía y Guerras.
- **Economía:** PIB nominal y real, PIB per cápita (nominal y real), deflactor, valor añadido con recetas por producto y sector (RGO, fábricas y artesanos), mercado mundial, precios e inflación, productos, países, empleo, salarios, ingresos de oro, comercio, iconos reales de productos y las 8 esferas de influencia de las grandes potencias. Cada esfera muestra gráficas de su PIB, su peso en el PIB mundial, el reparto del PIB entre sus países y su producción por producto, además de población, ejércitos, armadas, comercio, ingresos de oro y las relaciones de dependencia (puppets y subestados) integradas en la esfera de cada país.
- **Mapa:** pestaña propia con mapa mundial interactivo a resolución nativa y temas agrupados en cuatro categorías: **Político** (país dueño, provincias y estados, con color propio por provincia o estado leído de `map/region.txt` y su localización), **Diplomático** (esferas de influencia con el color de cada gran potencia, miembros en tono más claro y rayado para títeres/subestados; relaciones de dependencia coloreadas por soberano), **Económico** (PIB total, PIB real, PIB per cápita, PIB real per cápita, deflactor, PIB RGO/fábricas/artesanos, producto seleccionado con producción o exportación neta y escala del color del producto, producto principal por categoría, ingresos de oro, exportaciones, importaciones, balanza comercial divergente, desempleo combinado, industrialización y salarios RGO/fábrica) y **Social** (población por provincia, densidad aproximada por píxeles, alfabetización, militancia, conciencia, cultura dominante, religión dominante y POP dominante). Incluye fronteras jerárquicas, leyendas con swatches o escalas y «sin datos», tooltip con filas del tema, lista lateral con el valor del tema y tarjeta del país seleccionado, aviso y reintento si la economía aún no está analizada, zoom y arrastre, y exportación a PNG de la vista activa a resolución completa con título y fecha. Los recuentos de países solo incluyen provincias visibles en el mapa.
- **Historial y comparación:** guarda cada save analizado como snapshot, compara dos fechas y muestra los cambios por país (incluidos PIB real, deflactor y sectores), producto y guerra.
- **Comparador libre:** pestaña propia para comparar dos países en una misma fecha o dos fechas de la partida (con opción de usar el mundo en cualquiera de los lados). Muestra tarjetas A/B con PIB nominal/real, deflactor y sectores, barras comparativas, trayectoria histórica, tabla de métricas con el mejor lado y el cambio resaltados, mercado mundial de productos, desgloses de población y sociedad y guerras entre fechas. Exporta la comparación a JSON y CSV (métricas, productos y sociedad) con etiquetas en el idioma activo y aplica los linajes del historial.
- **Evolución:** línea temporal por fecha de juego con series del mundo, del país del jugador y de cualquier país (con buscador); permite listar los `.v2` de una carpeta y elegir qué saves analizar, conservando la selección al cambiar de pestaña. Incluye PIB real, deflactor, PIB por sector de actividad y desgloses de tipos de POP, culturas/etnias y religiones.
- **Preferencias de vista por pestaña:** recuerda pestaña activa, columnas visibles, orden, filtros, rangos, búsquedas y selección de países, snapshots y saves. Cada pestaña incluye un botón **Restablecer vista** para volver a los valores por defecto.
- **Linajes por save:** panel plegable en Evolución para asignar manualmente como máximo un país con tag distinto por save y representar a un país en fechas anteriores (predecesores de formables o cambios de tag). La app propone sugerencias con su motivo y permite elegir cualquier país presente en la save; si el tag actual existe en una save no se permite elegir predecesor ahí. Al asignar un predecesor, su tag se aplica automáticamente en todas las saves anteriores o posteriores donde exista y falte el tag actual (sin reemplazar otro predecesor explícito ni saltarse conflictos). Los vínculos se guardan por snapshot, nunca se fusionan tags automáticamente y cada save cuenta un solo tag por linaje. Se aplican en Evolución, comparaciones y exportaciones.
- **Gráficas:** líneas por fecha, rankings de barras o pastel y tablas filtrables.
- **Multi-mod:** carga varios mods con prioridad configurable, detecta el mod del save y aplica sus dependencias.
- **Exportación:** JSON, CSV y gráficas en PNG.
- **Ajustes:** idioma de la interfaz (español/inglés), carpeta del juego, mods, historial, recarga automática y vigilancia de la carpeta de saves.

## Inicio rápido

1. Descarga el ZIP de la última versión en [Releases](https://github.com/AxAvier7/Vic2_Companion/releases/latest).
2. Descomprímelo y ejecuta `vic2-companion.exe` manteniendo `WebView2Loader.dll` en la misma carpeta.
3. En **Ajustes**, indica la carpeta de Victoria II y añade las carpetas de los mods que uses.
4. Elige un save `.v2` y analízalo; consulta la **Ficha de país**, **Guerras**, **Economía**, **Mapa** o **Resumen**.
5. En **Historial** compara snapshots; en **Comparador** enfrenta dos países o dos fechas; en **Evolución**, lista una carpeta de saves, marca los que quieras incluir (con Shift+clic o arrastrando el ratón puedes seleccionar varias saves a la vez) y pulsa **Analizar seleccionados**.

Requisitos: Windows 10/11 con WebView2 (incluido de serie).

## Mods y banderas

- El **orden de la lista de mods es la prioridad**: los mods de arriba tienen preferencia sobre los de abajo, y todos sobre el juego base.
- El mod de un save se detecta automáticamente por su carpeta, nombre o iniciales; si es un submod, se cargan también sus dependencias.
- Las banderas y los nombres de países se resuelven desde los mods activos y el juego base, incluyendo variantes según la forma de gobierno.
- El **Mapa** lee `map/provinces.bmp`, `map/definition.csv`, `map/default.map` (zonas marítimas), `map/region.txt` (estados y su localización) y los colores políticos (`common/countries.txt` y `common/countries/*.txt`) de tu instalación del juego y de los mods activos, dando prioridad a los mods; los temas económicos y sociales usan los datos del save (incluida la carga en segundo plano de la economía). La aplicación no incluye mapas ni datos gráficos del juego; si faltan los archivos del mapa se muestra un error claro en el idioma activo.

## Modelo económico

- El PIB de cada país es el **valor añadido con recetas**: producción × precio de mercado menos insumos × precio de mercado, sin truncar actividades ni bienes. Las recetas se leen de `common/production_types.txt` del juego y de los mods activos (con herencia de plantillas y prioridad de mods).
- Las fábricas se escalan por `produces / recipe.value`, los artesanos suman su producción por tipo y los RGO usan el residual de oferta no transformada (o `last_income / precio` como respaldo). Los bienes dinero (`money = yes`) se contabilizan por su ingreso en oro.
- El **PIB real** valora producción e insumos a precios base de `goods.txt`; el **deflactor** es PIB nominal / PIB real × 100. El desglose sectorial separa RGO, fábricas y artesanos, en términos nominales y reales.
- Si falta el catálogo de recetas se conserva el cálculo legacy y se rellena `PIB real = PIB`, deflactor 100 y sectores a cero. Los snapshots antiguos siguen siendo compatibles mediante esos mismos valores por defecto.

## Datos y exportaciones

- El historial se guarda en `%APPDATA%\com.vic2companion.app\history` (`index.json` y `snapshots\`). Los linajes manuales se guardan aparte en `history\lineages.json` y se limpian al borrar sus snapshots.
- Las preferencias de vista se guardan en el almacenamiento local de la app (WebView2) con validación defensiva; **Restablecer vista** de cada pestaña las devuelve a sus valores por defecto.
- El watcher vigila la carpeta de saves y puede avisar o recargar automáticamente al aparecer un save nuevo.
- Las exportaciones CSV están preparadas para hojas de cálculo (UTF-8 con BOM, CRLF y punto decimal).
- En la página de Releases se mantiene únicamente la versión más reciente.

## Compilar desde el código

Requisitos: Rust estable, Node.js 20+ y Tauri CLI 2.

```powershell
cargo test --workspace
cd ui
npm install
npm run tauri dev

# Release portable (exe + WebView2Loader.dll en ZIP)
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1

# Tras publicar el release: limpia builds temporales y conserva solo los artefactos
powershell -ExecutionPolicy Bypass -File scripts\clean-release-temp.ps1
```

Guía más detallada en [`COMO_EJECUTAR.md`](COMO_EJECUTAR.md).

## Créditos y licencias

- **VickyWarAnalyzer** — [TKasekamp/VickyWarAnalyzer](https://github.com/TKasekamp/VickyWarAnalyzer): base del análisis de guerras, batallas, bajas y objetivos de guerra. Licencia MIT, © Tõnis Kasekamp.
- **vic2_economy_analyzer** — [aekrylov/vic2_economy_analyzer](https://github.com/aekrylov/vic2_economy_analyzer): base del análisis económico, mercado mundial, PIB, población y productos. Licencia BSD, © Nashetovich y colaboradores.

Este proyecto conserva ambas atribuciones y se distribuye bajo `MIT OR BSD-3-Clause`. Los créditos también aparecen en **Ajustes → Créditos y atribuciones**.

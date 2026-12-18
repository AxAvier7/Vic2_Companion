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

## Estado actual (Fase 0/1)

- [x] Tokenizer Rust zero-copy con soporte de comentarios, cadenas y cp1252.
- [x] Extracción de metadatos (`date`, `player`, `start_date`) y guerras
      (`active_war` / `previous_war`) con modelo serializable a JSON.
- [x] Scaffold de app Tauri 2 + Svelte 5 con vista de Resumen, Guerras y detalle.
- [ ] Paridad verificada contra la salida de VickyWarAnalyzer (en curso).
- [ ] Localización, mods y banderas compartidas (TGA/PNG) — Fase 1.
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

# Interfaz (desde ui/)
cd ui
npm install
npm run dev
npm run build

# App de escritorio (desde src-tauri/, requiere tauri-cli)
cd src-tauri
cargo tauri dev
cargo tauri build
```

## Licencias y atribuciones

El código original de VickyWarAnalyzer-plus-Mods es MIT (© Tõnis Kasekamp) y
el de vic2_economy_analyzer es BSD (© Nashetovich y colaboradores). Este
proyecto conserva esas atribuciones bajo `MIT OR BSD-3-Clause`.

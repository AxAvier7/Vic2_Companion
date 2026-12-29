[Español](COMO_EJECUTAR.md) | **English**

# How to run Victoria II Companion (current status, Phases 1–6)

Short guide to build, launch and test the app with everything implemented up to Phase 6 (wars, economy, multi-mod/flags, history, comparison, free comparator, evolution, watcher and export).

## 1. Requirements

- Windows 10/11 with WebView2.
- Stable Rust (GNU/MSVC toolchain). This project used GNU:
  `stable-x86_64-pc-windows-gnu`.
- Node.js 20+ and npm.
- If you use the GNU toolchain: add `C:\Strawberry\c\bin` to `PATH` so
  `x86_64-w64-mingw32-gcc` is available.
- Tauri CLI is already a `devDependency` in `ui/`; no global install is needed.

```powershell
$env:Path="$env:USERPROFILE\.cargo\bin;C:\Strawberry\c\bin;$env:Path"
cd ui
npm install
cd ..
```

## 2. Quick start (prebuilt release binary)

```powershell
.\src-tauri\target\release\vic2-companion.exe
```

## 3. Build and run

### Development (UI and Tauri backend reload)

```powershell
cd ui
npm run tauri dev
```

### Release

```powershell
$env:Path="$env:USERPROFILE\.cargo\bin;C:\Strawberry\c\bin;$env:Path"
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1

# After publishing the release: remove temporary builds
powershell -ExecutionPolicy Bypass -File scripts\clean-release-temp.ps1
```

The resulting executable is placed at `src-tauri\target\release\vic2-companion.exe`
(the UI is built automatically beforehand into `ui\dist`). The script remaps
local paths so the `.exe` does not embed your username or `C:\Users\...` paths;
use this method to distribute the binary.

The script also creates `vic2-companion-v<version>-windows-x64.zip` next to the
versioned `.exe`, and prints the SHA-256 of both. **Distribute the ZIP**: the
GNU toolchain needs `WebView2Loader.dll` in the same folder as the executable.
The standalone `.exe` fails on machines without that DLL.

On the GitHub Releases page only the most recent version is kept (older
releases and tags are deleted when publishing a new one).

### Manual alternative (UI + binary)

```powershell
cd ui
npm run build
cd ..
$env:Path="$env:USERPROFILE\.cargo\bin;C:\Strawberry\c\bin;$env:Path"
cargo build --release --manifest-path src-tauri\Cargo.toml --features custom-protocol
.\src-tauri\target\release\vic2-companion.exe
```

> **Important:** do not use plain `cargo build --release`. Without the
> `custom-protocol` feature Tauri compiles the app in development mode and the
> `.exe` tries to open `http://localhost:1420` (`ERR_CONNECTION_REFUSED`). Use
> `npm run tauri build -- --no-bundle` or add `--features custom-protocol`.
> `tauri dev` does not need that flag because that is where it should load the
> Vite server.

### Frontend only in browser (no backend)

```powershell
cd ui
npm run dev
```

Useful to check the look, but history, export, native dialog and watcher only
work in the Tauri app.

## 4. First steps in the app

1. **Settings**
   - Choose the interface language (Spanish or English). The change is immediate
     and saved on your computer. All tabs are translated: general interface,
     Settings, Overview, Country, Wars, Economy, Map, History, Compare and
     Evolution.
   - Set the Victoria II folder (optional if mods are in `<game>\mod`, but
     required to read the political map if no mod provides `map/`).
   - Add one or more mod folders; **order is priority** (top wins).
   - Configure history/watching: saves folder, interval (1/2/5 s),
     auto-start, auto-reload and snapshot autosave.
2. **Load save**
   - Paste a `.v2` path or choose the file with `…` and press **Load save**.
   - Wars are shown first and then the economy in the background.
3. **Overview / Country / Wars / Economy**
   - In **Country**, pick any country (or use the search box) to see its full
     profile: government, capital, GDP rank, population, GDP per capita,
     literacy, militancy, consciousness, cultures/ethnicities, religions, POP
     types, army and navy, sphere and relations, top economic sectors and wars.
     From the profile you can jump to Evolution, History, Compare, Economy or
     Wars; the profile is also linked from Overview, Economy and Wars.
   - Explore wars, countries (with their sphere and whether they are a puppet or
     substate of another country), products, the 8 spheres of influence and
     charts. Each sphere includes its GDP, share of world GDP, distribution of
     GDP among its countries, production by product, population, armies, navies,
     trade, gold income and the puppets/substates marked within its countries
     (without a separate section). Products show the icon from the mod/game
     sprite sheet (with a colour swatch if missing).
   - GDP is value added from recipes (output minus inputs at market price,
     without truncating goods or activities), broken down by sector (RGO,
     factories and artisans), with real GDP at base prices and the deflator
     (nominal / real × 100). Country, product and sphere details show nominal
     and real value added; if `common/production_types.txt` is missing the
     legacy estimate is used.
   - Press **Esc** or **Backspace** (outside a text field) to return to the
     previous tab.
   - Use **Export** for JSON/CSV and **PNG** on the Top 10 countries chart.
4. **Map**
   - Open the **Map** tab after loading a save. The map is rendered at the native
     resolution of `map/provinces.bmp` using `map/definition.csv`,
     `map/default.map` (water and sea zones), `map/region.txt` (states and their
     localisation) and country colours from your Victoria II installation and
     active mods (mods take priority and the map is cached until those files
     change).
   - Pick a category (**Political**, **Diplomatic**, **Economic** or **Social**)
     and a theme inside it. Political includes owning country, provinces and
     states. Diplomatic includes spheres of influence (leader colour, lighter
     members and hatching for puppets/substates) and dependency relations
     (overlord colour; independents in grey). Economic includes total GDP, real
     GDP, GDP per capita, real GDP per capita, deflator, RGO/factory/artisan
     GDP, selected product (sold production or net export), main product (with
     a category filter), gold income, exports, imports, trade balance,
     unemployment, industrialisation and RGO/factory wages. Social includes
     population per province, approximate density, literacy, militancy,
     consciousness, dominant culture, dominant religion and dominant POP.
     Themes that depend on the economy show a notice and a retry button while
     the economy finishes loading or if it failed.
   - Hover over a province to see its flag, name, state, owner, controller,
     population and the active theme rows; click a province to open its
     country profile.
   - Use the mouse wheel or the **+ / −** buttons to zoom; while zoomed, drag to
     pan the map. Click the percentage to return to 100%.
   - Use the side list or search box to select a country (it is outlined in gold,
     shows the active theme value and its counts only include visible
     provinces) and press **Open profile** (or double-click the row) to view
     its profile. The selected-country card adds the active theme rows and the
     legend shows swatches or scale, "no data" and the selected country, with a
     button to clear it.
   - **Reset view** clears the search, selection and zoom; **Export PNG** saves
     the full active view with the theme title (including the product when
     applicable) and date.
   - If `map/provinces.bmp`, `map/definition.csv` or the game folder are missing,
     the tab shows a clear error in the active language.
5. **History**
   - Each analysis is stored as a snapshot (if enabled).
   - Select **From (base)** and **To (new)**, press **Compare** and review KPIs,
     countries, products and wars.
   - Export the comparison to JSON/CSV or delete snapshots.
   - Data in: `%APPDATA%\com.vic2companion.app\history`.
6. **Compare**
   - Choose **Two countries** (same snapshot, two different countries) or
     **Two dates** (two snapshots; each side can be a country or **World**).
   - Select sides A and B with their country search boxes or use the swap
     button; the result updates immediately. When you open the comparator from
     a country profile, that country is preselected as A.
   - Review the A/B cards (GDP rank, GDP, real GDP, deflator, population, GDP
     per capita, real GDP per capita, sectors, literacy, militancy, brigades
     and ships), the comparison bars, the historical trajectory (pick the
     metric, including real GDP and deflator) and the metrics table highlighting
     the better side and the change. It also includes world market products,
     population and society breakdowns, and wars between dates.
   - Export to JSON or CSV (metrics, products, society) with labels in the
     active language. History lineages are applied to both sides.
7. **Evolution**
   - The timeline uses history snapshots with economy data (one point per game
     date; duplicates are merged).
   - In **Analyse saves folder**, choose the folder with `.v2` files and press
     **List saves**: you will see each file with its game date, country, mods
     and whether it is already in history. Select only the saves from the
     campaign you want to include (or use **Select all**, **Pending only** /
     **None** and the filter); you can also select several saves at once with
     **Shift+click** or by dragging the mouse over the list. Press
     **Analyse selected**: they are analysed with the game/mods from Settings,
     recorded sorted by date and the result is shown per file. If you mix
     different countries or campaign mods, the app warns you before combining
     their series. The save selection is kept when switching tabs and returning
     to Evolution.
   - Switch between **World**, the **player country** (always the second option)
     and any other country; use the search box to filter the list by name or tag.
     View GDP, real GDP, deflator, GDP by sector, GDP per capita (nominal and
     real), world share, trade, gold, population, growth, literacy,
     militancy/consciousness, POP types, cultures/ethnicities, religions, army
     and navy in line charts by date, bar rankings, tables and world
     comparison.
   - In the breakdown and world comparison rankings you can switch between
     **Bars** and **Pie**; the pie chart shows percentages, a legend with detail
     on hover (and lets you select a country in the world comparison legend) and
     can be exported to PNG.
   - **Export ▾** saves JSON/CSV (world, countries or breakdown for the selected
     scope) and the **PNG** button on each key chart exports it as an image.
   - **Lineage and predecessors per save:** with a country selected (or the
     player country in World), a **collapsible panel** appears (it starts
     collapsed; click its title to show the saves). You can assign at most one
     country with a tag different from that save's current tag to represent it
     on earlier dates, using a suggestion (with its reason) or the free picker
     with search for any country present in the save. If the current tag already
     exists in a save, that save does not allow choosing a predecessor and counts
     itself (any saved link there is ignored with a warning). When you assign a
     predecessor, its tag is automatically applied to all earlier or later saves
     where that tag exists and the current one is missing (without replacing
     another explicit predecessor or skipping conflicts with other lineages).
     Links are stored per snapshot id in `history\lineages.json`, do not modify
     the snapshots and only affect the history's campaign/mod; they are applied
     to series, world totals, breakdowns, comparisons and exports (which include
     original tag and lineage). Deleting a snapshot removes its links.
8. **View preferences**
   - The app remembers per tab the active tab, visible columns, sorting,
     filters, ranges, searches and the selection of countries, snapshots and
     saves. In tables you can hide or show columns with the **Columns** button.
   - Press **Reset view** in a tab's header to restore only that tab to its
     defaults (empty filters, initial sorting, all columns visible and default
     selection).
9. **Watcher**
   - In Settings press **Start watching** on the saves folder.
   - When you save the game, wait for the `.v2` to be stable and notify;
     reload only if auto-reload is enabled.

## 5. Checks and tests

```powershell
$env:Path="$env:USERPROFILE\.cargo\bin;C:\Strawberry\c\bin;$env:Path"

# Core + CLI
cargo test --workspace

# Tauri backend
cargo test --manifest-path src-tauri\Cargo.toml

# Frontend
cd ui
npm run check
npm run build
```

## 6. Validation CLI (crates/vic2-cli)

```powershell
# Export a product icon (PNG from the mod/game sprite sheet)
cargo run -p vic2-cli -- product-icon precious_goods `
    --mod "D:\...\mod\Divergences of Darkness" --output precious_goods.png

# Export current analysis (kinds: wars-json, wars-csv, battles-csv,
# countries-csv, economy-json, economy-summary-csv, economy-countries-csv,
# economy-products-csv)
cargo run -p vic2-cli -- export "path\autosave.v2" --kind economy-countries-csv `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" --output countries.csv

# Record and list snapshots
cargo run -p vic2-cli -- history-record "path\Hungary1868_03_14.v2" `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" `
    --mod "D:\...\mod\GFM" --data-dir C:\temp\vic2-history
cargo run -p vic2-cli -- history-list --data-dir C:\temp\vic2-history

# Compare two snapshots (ids returned by history-list)
cargo run -p vic2-cli -- history-compare s1700000000000 s1700001000000 `
    --data-dir C:\temp\vic2-history --kind comparison-summary-csv `
    --output comparison.csv

# Export a snapshot or delete it
cargo run -p vic2-cli -- history-export s1700000000000 `
    --data-dir C:\temp\vic2-history --output snapshot.json
cargo run -p vic2-cli -- history-delete s1700000000000 --data-dir C:\temp\vic2-history

# Evolution: analyse all .v2 files in a folder (--mod repeatable and --game-dir)
cargo run -p vic2-cli -- history-scan "path\a\save games" `
    --game-dir "D:\...\Victoria.II.v3.04.Incl.All.DLCs" --mod "D:\...\mod\GFM" `
    --data-dir C:\temp\vic2-history --output scan.json

# Full timeline in JSON and CSV exports (world, countries or breakdown)
cargo run -p vic2-cli -- evolution-json --data-dir C:\temp\vic2-history `
    --output evolution.json
cargo run -p vic2-cli -- evolution-export --kind evolution-world-csv `
    --data-dir C:\temp\vic2-history --output world.csv
cargo run -p vic2-cli -- evolution-export --kind evolution-cultures-csv `
    --tag MUS --data-dir C:\temp\vic2-history --output cultures-mus.csv

# evolution-export kinds: evolution-json, evolution-world-csv,
# evolution-countries-csv, evolution-cultures-csv, evolution-religions-csv,
# evolution-pop-types-csv (--tag selects a country in the three breakdowns; without --tag, world)
```

## 7. Credits and attributions

This project integrates and extends two original projects:

- **VickyWarAnalyzer** — https://github.com/TKasekamp/VickyWarAnalyzer
  (MIT, © Tõnis Kasekamp).
- **vic2_economy_analyzer** — https://github.com/aekrylov/vic2_economy_analyzer
  (BSD, © Nashetovich and contributors).

Attributions preserved under `MIT OR BSD-3-Clause`; they also appear in
**Settings → Credits and attributions**.

More details in `README.en.md`.

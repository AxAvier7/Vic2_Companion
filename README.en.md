[Español](README.md) | **English**

# Victoria II Companion

Lightweight, portable desktop application for analysing **Victoria II** saves. Works with the base game and mods, with no Java required.

## Main features

- **Wars:** summary, search, filters and sorting; participants, war goals, casualties by side and battles with leaders and units.
- **Country profile:** dedicated tab with country search and selector; shows government, capital, GDP rank, population, GDP per capita, literacy, militancy, consciousness, cultures/ethnicities, religions, POP types, army and navy with unit types, sphere and relations (leader, members, puppet, substate), top economic sectors and the country's wars. Includes shortcuts to Evolution, History, Economy and Wars, plus links to the profile from Overview, Economy and Wars.
- **Economy:** nominal and real GDP, GDP per capita (nominal and real), deflator, value added from recipes by product and sector (RGO, factories and artisans), world market, prices and inflation, products, countries, employment, wages, gold income, trade, real product icons and the 8 spheres of influence of the great powers. Each sphere shows charts for its GDP, its share of world GDP, the distribution of GDP among its countries and its production by product, plus population, armies, navies, trade, gold income and dependency relations (puppets and substates) integrated into each country's sphere.
- **Map:** dedicated tab with an interactive native-resolution world map and themes grouped into four categories: **Political** (owning country, provinces and states, with own colour per province or state read from `map/region.txt` and its localisation), **Diplomatic** (spheres of influence using each great power's colour, members in a lighter tone and hatching for puppets/substates; dependency relations coloured by overlord), **Economic** (total GDP, real GDP, GDP per capita, real GDP per capita, deflator, RGO/factory/artisan GDP, selected product with production or net export and a scale derived from the product colour, main product by category, gold income, exports, imports, diverging trade balance, combined unemployment, industrialisation and RGO/factory wages) and **Social** (population per province, approximate density by pixels, literacy, militancy, consciousness, dominant culture, dominant religion and dominant POP). Includes hierarchical borders, legends with swatches or scales and "no data", tooltips with theme rows, a side list showing the theme value and a selected-country card, a notice and retry when the economy has not been analysed yet, zoom and pan, and full-resolution PNG export of the active view with title and date. Country counts only include provinces visible on the map.
- **History and comparison:** stores each analysed save as a snapshot, compares two dates and shows changes by country (including real GDP, deflator and sectors), product and war.
- **Free comparator:** dedicated tab to compare two countries on the same date or two dates of the campaign (with the option to use the world on either side). Shows A/B cards with nominal/real GDP, deflator and sectors, comparison bars, historical trajectory, a metrics table highlighting the better side and the change, world market products, population and society breakdowns, and wars between dates. Exports the comparison to JSON and CSV (metrics, products and society) with labels in the active language and applies history lineages.
- **Evolution:** timeline by game date with series for the world, the player's country and any country (with search); lets you list the `.v2` files in a folder and choose which saves to analyse, keeping the selection when switching tabs. Includes real GDP, deflator, GDP by activity sector and breakdowns of POP types, cultures/ethnicities and religions.
- **Per-tab view preferences:** remembers the active tab, visible columns, sorting, filters, ranges, searches and the selection of countries, snapshots and saves. Each tab includes a **Reset view** button to return to the defaults.
- **Lineages per save:** collapsible panel in Evolution to manually assign at most one country with a different tag per save and represent a country on earlier dates (predecessors of formables or tag changes). The app proposes suggestions with their reason and lets you choose any country present in the save; if the current tag exists in a save, no predecessor can be chosen there. When you assign a predecessor, its tag is automatically applied to all earlier or later saves where it exists and the current tag is missing (without replacing another explicit predecessor or skipping conflicts). Links are stored per snapshot, tags are never merged automatically and each save counts one tag per lineage. They are applied in Evolution, comparisons and exports.
- **Charts:** line charts by date, bar or pie rankings and filterable tables.
- **Multi-mod:** loads several mods with configurable priority, detects the save's mod and applies its dependencies.
- **Export:** JSON, CSV and charts as PNG.
- **Settings:** interface language (Spanish/English), game folder, mods, history, auto-reload and saves folder watching.

## Quick start

1. Download the ZIP of the latest version from [Releases](https://github.com/AxAvier7/Vic2_Companion/releases/latest).
2. Extract it and run `vic2-companion.exe`, keeping `WebView2Loader.dll` in the same folder.
3. In **Settings**, set the Victoria II folder and add the folders of the mods you use.
4. Choose a `.v2` save and analyse it; check the **Country profile**, **Wars**, **Economy**, **Map** or **Overview**.
5. In **History**, compare snapshots; in **Compare**, pit two countries or two dates against each other; in **Evolution**, list a saves folder, select the ones you want to include (Shift+click or dragging the mouse lets you select several saves at once) and press **Analyse selected**.

Requirements: Windows 10/11 with WebView2 (included by default).

## Mods and flags

- The **order of the mod list is the priority**: mods at the top take precedence over those below, and all of them over the base game.
- A save's mod is detected automatically from its folder, name or initials; if it is a submod, its dependencies are loaded too.
- Flags and country names are resolved from the active mods and base game, including variants based on government type.
- The **Map** reads `map/provinces.bmp`, `map/definition.csv`, `map/default.map` (sea zones), `map/region.txt` (states and their localisation) and political colours (`common/countries.txt` and `common/countries/*.txt`) from your game installation and active mods, giving priority to mods; economic and social themes use the save data (including the economy pass loaded in the background). The application does not bundle game map or graphical data; if map files are missing, a clear error is shown in the active language.

## Economic model

- Each country's GDP is **value added from recipes**: output × market price minus inputs × market price, without truncating activities or goods. Recipes are read from `common/production_types.txt` in the base game and active mods (with template inheritance and mod priority).
- Factories are scaled by `produces / recipe.value`, artisans sum their production by type, and RGOs use the leftover untransformed supply (or `last_income / price` as a fallback). Money goods (`money = yes`) are counted through their gold income.
- **Real GDP** values output and inputs at base prices from `goods.txt`; the **deflator** is nominal GDP / real GDP × 100. The sector breakdown separates RGOs, factories and artisans, both nominally and in real terms.
- If the recipe catalogue is missing, the legacy calculation is kept and `real GDP = GDP`, deflator 100 and zero sectors are filled in. Old snapshots remain compatible through those same defaults.

## Data and exports

- History is stored in `%APPDATA%\com.vic2companion.app\history` (`index.json` and `snapshots\`). Manual lineages are stored separately in `history\lineages.json` and cleared when their snapshots are deleted.
- View preferences are stored in the app's local storage (WebView2) with defensive validation; each tab's **Reset view** button restores its defaults.
- The watcher monitors the saves folder and can notify or automatically reload when a new save appears.
- CSV exports are spreadsheet-ready (UTF-8 with BOM, CRLF and decimal point).
- Only the most recent version is kept on the Releases page.

## Build from source

Requirements: stable Rust, Node.js 20+ and Tauri CLI 2.

```powershell
cargo test --workspace
cd ui
npm install
npm run tauri dev

# Portable release (exe + WebView2Loader.dll in ZIP)
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1

# After publishing the release: clean temporary builds and keep only artifacts
powershell -ExecutionPolicy Bypass -File scripts\clean-release-temp.ps1
```

Detailed guide in [`HOW_TO_RUN.md`](HOW_TO_RUN.md).

## Credits and licenses

- **VickyWarAnalyzer** — [TKasekamp/VickyWarAnalyzer](https://github.com/TKasekamp/VickyWarAnalyzer): base for war, battle, casualty and war goal analysis. MIT License, © Tõnis Kasekamp.
- **vic2_economy_analyzer** — [aekrylov/vic2_economy_analyzer](https://github.com/aekrylov/vic2_economy_analyzer): base for economic analysis, world market, GDP, population and products. BSD License, © Nashetovich and contributors.

This project preserves both attributions and is distributed under `MIT OR BSD-3-Clause`. Credits also appear in **Settings → Credits and attributions**.

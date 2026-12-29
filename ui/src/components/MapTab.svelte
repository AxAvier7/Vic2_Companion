<script lang="ts">
  import { untrack } from "svelte";
  import type {
    EconomyContext,
    EconomyProduct,
    GameConfig,
    MapCountry,
    MapMetadata,
    MapProductMetric,
    MapViewMode,
  } from "../lib/types";
  import { invoke, isTauri } from "../lib/brief";
  import { categoryLabel } from "../lib/economy";
  import { exportFileName, pickExportPath, savePngDataUrl } from "../lib/export";
  import { formatNumber } from "../lib/format";
  import { localeTag, t } from "../lib/i18n.svelte";
  import { cssRgb, highlightCountryColor } from "../lib/mapColors";
  import {
    MAP_CATEGORY_ORDER,
    MAP_PRODUCT_CATEGORIES,
    MAP_THEMES_BY_CATEGORY,
    NO_DATA,
    buildMapTheme,
    categoryOfMode,
    mapCategoryLabel,
    modeNeedsEconomy,
    themeLabel,
    type MapThemeCategory,
  } from "../lib/mapThemes";
  import { persistViewPrefs, prefs } from "../lib/prefs.svelte";
  import Flag from "./Flag.svelte";
  import ResetViewButton from "./ResetViewButton.svelte";
  import WorldMap from "./WorldMap.svelte";

  let {
    savePath,
    saveKey = 0,
    config,
    economy = null,
    economyLoading = false,
    economyError = "",
    onRetryEconomy,
    onOpenCountry,
  }: {
    savePath: string;
    saveKey?: number;
    config: GameConfig;
    economy?: EconomyContext | null;
    economyLoading?: boolean;
    economyError?: string;
    onRetryEconomy?: () => void;
    onOpenCountry?: (tag: string) => void;
  } = $props();

  let metadata = $state<MapMetadata | null>(null);
  let raster = $state<Uint16Array | null>(null);
  let pixelCounts = $state<Uint32Array | null>(null);
  let loading = $state(false);
  let error = $state("");
  let request = 0;

  let selectedTag = $state("");
  const initialViewMode = prefs.map.viewMode;
  let viewMode = $state<MapViewMode>(initialViewMode);
  let selectedProduct = $state(prefs.map.product);
  let productCategory = $state(prefs.map.productCategory);
  let productMetric = $state<MapProductMetric>(prefs.map.productMetric);
  let query = $state("");

  const DEFAULT_MODES: Record<MapThemeCategory, MapViewMode> = {
    base: "political",
    diplomatic: "spheres",
    economic: "gdp",
    social: "population",
  };

  const initialCategory = categoryOfMode(initialViewMode);
  let lastModeByCategory = $state<Record<MapThemeCategory, MapViewMode>>({
    base: initialCategory === "base" ? initialViewMode : DEFAULT_MODES.base,
    diplomatic: initialCategory === "diplomatic" ? initialViewMode : DEFAULT_MODES.diplomatic,
    economic: initialCategory === "economic" ? initialViewMode : DEFAULT_MODES.economic,
    social: initialCategory === "social" ? initialViewMode : DEFAULT_MODES.social,
  });

  const activeCategory = $derived(categoryOfMode(viewMode));
  const activeModes = $derived(MAP_THEMES_BY_CATEGORY[activeCategory]);

  let mapRef = $state<{
    pngDataUrl: (title?: string) => string | null;
    resetZoom: () => void;
  } | null>(null);
  let pngBusy = $state(false);
  let pngMsg = $state("");
  let pngError = $state("");

  const countries = $derived.by(() => {
    const meta = metadata;
    if (!meta) return [] as MapCountry[];
    return [...meta.countries]
      .filter((c) => c.provinces > 0)
      .sort((a, b) => {
        const left = (a.name || a.tag).toLocaleLowerCase(localeTag());
        const right = (b.name || b.tag).toLocaleLowerCase(localeTag());
        return left.localeCompare(right, localeTag()) || a.tag.localeCompare(b.tag);
      });
  });

  const filteredCountries = $derived.by(() => {
    const needle = query.trim().toLocaleLowerCase(localeTag());
    if (!needle) return countries;
    return countries.filter(
      (c) =>
        c.tag.toLocaleLowerCase(localeTag()).includes(needle) ||
        (c.name || "").toLocaleLowerCase(localeTag()).includes(needle),
    );
  });

  const productOptions = $derived.by((): EconomyProduct[] => {
    if (!economy) return [];
    return [...economy.products].sort((a, b) =>
      (a.displayName || a.name).localeCompare(b.displayName || b.name, localeTag()),
    );
  });

  const effectiveProduct = $derived.by(() => {
    if (!economy) return selectedProduct;
    if (selectedProduct && productOptions.some((p) => p.name === selectedProduct)) {
      return selectedProduct;
    }
    return productOptions[0]?.name ?? "";
  });

  const mapTheme = $derived.by(() => {
    const meta = metadata;
    if (!meta) return null;
    return buildMapTheme({
      metadata: meta,
      economy,
      mode: viewMode,
      selectedProduct: effectiveProduct,
      productCategory,
      productMetric,
      pixelCounts,
    });
  });

  const selectedCountry = $derived(
    selectedTag
      ? (metadata?.countries.find((c) => c.tag === selectedTag && c.provinces > 0) ?? null)
      : null,
  );

  const selectedRows = $derived(
    selectedCountry && mapTheme ? mapTheme.countryRows(selectedCountry.tag) : [],
  );

  function selectCategory(category: MapThemeCategory) {
    if (category === activeCategory) return;
    viewMode = lastModeByCategory[category] ?? DEFAULT_MODES[category];
  }

  function selectMode(mode: MapViewMode) {
    viewMode = mode;
  }

  function categoryOptionLabel(category: string): string {
    return category === "all" ? t("economy.products.allCategories") : categoryLabel(category);
  }

  $effect(() => {
    lastModeByCategory[categoryOfMode(viewMode)] = viewMode;
  });

  $effect(() => {
    if (!economy) return;
    if (selectedProduct && economy.products.some((p) => p.name === selectedProduct)) {
      return;
    }
    selectedProduct = productOptions[0]?.name ?? "";
  });

  $effect(() => {
    prefs.map.viewMode = viewMode;
    prefs.map.product = selectedProduct;
    prefs.map.productCategory = productCategory;
    prefs.map.productMetric = productMetric;
    persistViewPrefs();
  });

  function resetView() {
    selectedTag = "";
    query = "";
    mapRef?.resetZoom();
  }

  function decodeRaster(raw: unknown, meta: MapMetadata): Uint16Array {
    let bytes: ArrayBuffer;
    if (raw instanceof ArrayBuffer) {
      bytes = raw;
    } else if (ArrayBuffer.isView(raw)) {
      const view = raw as ArrayBufferView;
      bytes = view.buffer.slice(view.byteOffset, view.byteOffset + view.byteLength) as ArrayBuffer;
    } else if (Array.isArray(raw)) {
      const arr = new Uint8Array(raw.length);
      for (let i = 0; i < raw.length; i++) arr[i] = Number(raw[i]) & 0xff;
      bytes = arr.buffer;
    } else {
      throw new Error(t("map.errorRaster"));
    }
    const expected = meta.width * meta.height;
    if (bytes.byteLength !== meta.rasterBytes || bytes.byteLength < expected * 2) {
      throw new Error(t("map.errorRaster"));
    }
    return new Uint16Array(bytes, 0, expected);
  }

  function countPixels(ids: Uint16Array, meta: MapMetadata): Uint32Array {
    const counts = new Uint32Array(65536);
    const total = Math.min(meta.width * meta.height, ids.length);
    for (let index = 0; index < total; index++) {
      const id = ids[index];
      if (id > 0) counts[id]++;
    }
    return counts;
  }

  async function loadMap() {
    const req = ++request;
    error = "";
    metadata = null;
    raster = null;
    pixelCounts = null;
    selectedTag = "";
    loading = true;
    try {
      if (!isTauri()) throw new Error(t("app.noBackend"));
      const path = savePath.trim();
      if (!path) throw new Error(t("app.noPath"));
      const meta = await invoke<MapMetadata>("load_map", { path, config });
      const raw = await invoke<unknown>("load_map_raster", { token: meta.rasterToken });
      if (req !== request) return;
      const ids = decodeRaster(raw, meta);
      if (
        selectedTag &&
        !meta.countries.some((c) => c.tag === selectedTag && c.provinces > 0)
      ) {
        selectedTag = "";
      }
      metadata = meta;
      raster = ids;
      pixelCounts = countPixels(ids, meta);
    } catch (e) {
      if (req === request) {
        error = String(e);
        metadata = null;
        raster = null;
        pixelCounts = null;
      }
    } finally {
      if (req === request) loading = false;
    }
  }

  $effect(() => {
    void savePath;
    void saveKey;
    untrack(() => {
      void loadMap();
    });
  });

  async function exportMapPng() {
    pngMsg = "";
    pngError = "";
    if (!metadata || !mapTheme) {
      pngError = t("map.pngNotReady");
      return;
    }
    const dataUrl = mapRef?.pngDataUrl(
      t("map.pngTitle", { view: mapTheme.title, date: metadata.metadata.date }),
    );
    if (!dataUrl) {
      pngError = t("map.pngNotReady");
      return;
    }
    const productSuffix =
      viewMode === "product" && effectiveProduct ? `-${effectiveProduct}` : "";
    pngBusy = true;
    try {
      const path = await pickExportPath(
        exportFileName(`vic2-mapa-${viewMode}${productSuffix}`, metadata.metadata.date, "png"),
        "png",
        t("map.pngFilter"),
      );
      if (!path) return;
      const result = await savePngDataUrl(dataUrl, path);
      pngMsg = t("map.exported", { path: result.path });
    } catch (e) {
      pngError = String(e);
    } finally {
      pngBusy = false;
    }
  }
</script>

<div class="map-tab">
  <div class="map-head">
    <div>
      <h2>{t("map.title")}</h2>
      <p class="muted intro">{t("map.intro")}</p>
    </div>
    <div class="panel-tools">
      <ResetViewButton onreset={resetView} />
      <button
        type="button"
        class="secondary"
        onclick={() => void exportMapPng()}
        disabled={!metadata || pngBusy}
      >
        {pngBusy ? t("map.exporting") : t("map.exportPng")}
      </button>
    </div>
  </div>

  <div class="theme-bar">
    <div class="category-switch" role="group" aria-label={t("map.categoryAria")}>
      {#each MAP_CATEGORY_ORDER as category (category)}
        <button
          type="button"
          class:active={activeCategory === category}
          aria-pressed={activeCategory === category}
          onclick={() => selectCategory(category)}
        >
          {mapCategoryLabel(category)}
        </button>
      {/each}
    </div>
    <div class="view-switch" role="group" aria-label={t("map.viewMode")}>
      {#each activeModes as mode (mode)}
        <button
          type="button"
          class:active={viewMode === mode}
          aria-pressed={viewMode === mode}
          onclick={() => selectMode(mode)}
        >
          {themeLabel(mode)}
        </button>
      {/each}
    </div>
    {#if viewMode === "product"}
      {#if economy}
        <label class="inline-select">
          <span class="muted">{t("map.productLabel")}</span>
          <select
            value={effectiveProduct}
            onchange={(event) => (selectedProduct = event.currentTarget.value)}
          >
            {#each productOptions as product (product.name)}
              <option value={product.name}>{product.displayName || product.name}</option>
            {/each}
          </select>
        </label>
      {/if}
      <label class="inline-select">
        <span class="muted">{t("map.productMetricLabel")}</span>
        <select bind:value={productMetric}>
          <option value="production">{t("map.productMetric.production")}</option>
          <option value="netExport">{t("map.productMetric.netExport")}</option>
        </select>
      </label>
    {:else if viewMode === "productMain"}
      <label class="inline-select">
        <span class="muted">{t("map.productCategoryLabel")}</span>
        <select bind:value={productCategory}>
          {#each MAP_PRODUCT_CATEGORIES as category (category)}
            <option value={category}>{categoryOptionLabel(category)}</option>
          {/each}
        </select>
      </label>
    {/if}
  </div>

  {#if metadata}
    <div class="meta muted">
      <span>
        {t("map.summary", {
          date: metadata.metadata.date,
          countries: countries.length,
          provinces: metadata.provinces.length,
          states: metadata.states.length,
        })}
      </span>
      {#if metadata.mods.length > 0}
        <span>· {t("map.mods", { mods: metadata.mods.join(", ") })}</span>
      {/if}
    </div>
  {/if}

  {#if pngError}
    <p class="png-msg error">{pngError}</p>
  {:else if pngMsg}
    <p class="png-msg muted">{pngMsg}</p>
  {/if}

  {#if loading}
    <div class="empty">
      <h3>{t("map.loading")}</h3>
    </div>
  {:else if error}
    <div class="empty">
      <h3>{t("map.errorTitle")}</h3>
      <p class="banner error">{error}</p>
      <div>
        <button type="button" class="primary" onclick={() => void loadMap()}>
          {t("app.retry")}
        </button>
      </div>
    </div>
  {:else if metadata && raster && mapTheme}
    {#if modeNeedsEconomy(viewMode) && !economy}
      <div class="econ-notice">
        {#if economyLoading}
          <span class="muted">{t("map.economyLoading")}</span>
        {:else if economyError}
          <span class="econ-error">{t("map.economyError", { error: economyError })}</span>
          {#if onRetryEconomy}
            <button type="button" class="secondary" onclick={() => onRetryEconomy?.()}>
              {t("app.retry")}
            </button>
          {/if}
        {:else}
          <span class="muted">{t("map.economyNotAnalyzed")}</span>
          {#if onRetryEconomy}
            <button type="button" class="secondary" onclick={() => onRetryEconomy?.()}>
              {t("app.analyzeEconomy")}
            </button>
          {/if}
        {/if}
      </div>
    {/if}

    {#if metadata.warnings.length > 0}
      <ul class="warnings">
        {#each metadata.warnings as warning, index (index)}
          <li>{warning}</li>
        {/each}
      </ul>
    {/if}

    <div class="map-layout">
      <div class="map-main">
        <WorldMap
          bind:this={mapRef}
          {metadata}
          {raster}
          theme={mapTheme}
          {selectedTag}
          onOpenCountry={(tag) => onOpenCountry?.(tag)}
        />
        <div class="legend muted">
          <span class="legend-item">
            <span class="swatch water"></span>{t("map.water")}
          </span>
          {#if !mapTheme.isThematic}
            {#if viewMode === "political"}
              <span class="legend-item">
                <span class="swatch unowned"></span>{t("map.unowned")}
              </span>
            {:else}
              <span class="legend-item">
                {viewMode === "provinces"
                  ? t("map.legendProvinces")
                  : t("map.legendStates")}
              </span>
            {/if}
          {:else}
            {#if mapTheme.legend.kind === "swatches"}
              {#each mapTheme.legend.swatches as swatch (swatch.key)}
                <span class="legend-item" title={swatch.detail ?? swatch.label}>
                  <span
                    class="swatch"
                    style={`background: ${cssRgb(swatch.color)};`}
                  ></span>
                  {swatch.label}
                  {#if swatch.detail}
                    <span class="legend-detail">({swatch.detail})</span>
                  {/if}
                </span>
              {/each}
            {:else if mapTheme.legend.steps.length > 0}
              <span class="legend-scale">
                {#each mapTheme.legend.steps as step, index (index)}
                  <span class="legend-step" title={step.label}>
                    <span
                      class="swatch"
                      style={`background: ${cssRgb(step.color)};`}
                    ></span>
                    <span>{step.label}</span>
                  </span>
                {/each}
              </span>
            {/if}
            {#if mapTheme.legend.lowLabel || mapTheme.legend.highLabel}
              <span class="legend-item muted">
                {mapTheme.legend.lowLabel} → {mapTheme.legend.highLabel}
              </span>
            {/if}
            {#if mapTheme.showNoDataLegend}
              <span class="legend-item">
                <span class="swatch" style={`background: ${cssRgb(NO_DATA)};`}></span>
                {t("map.noData")}
              </span>
            {/if}
            {#if mapTheme.dependentTags.size > 0}
              <span class="legend-item">
                <span class="swatch hatched"></span>
                {t("map.legendHatched")}
              </span>
            {/if}
            {#if mapTheme.legend.note}
              <span class="legend-note">{mapTheme.legend.note}</span>
            {/if}
          {/if}
          {#if selectedCountry}
            <span class="legend-item selected-legend">
              <span
                class="swatch selected-swatch"
                style={`background: ${cssRgb(
                  mapTheme.isThematic
                    ? selectedCountry.color
                    : highlightCountryColor(selectedCountry.color),
                )};`}
              ></span>{t("map.selectedLegend")}:
              {selectedCountry.name || selectedCountry.tag}
              <button
                type="button"
                class="link-btn"
                onclick={() => (selectedTag = "")}
                title={t("map.clearSelection")}
              >
                {t("map.clearSelection")}
              </button>
            </span>
          {/if}
          <span class="legend-hints">
            <span>{t("map.zoomHint")}</span>
            <span>{t("map.clickHint")}</span>
          </span>
        </div>
      </div>

      <aside class="map-side">
        <input
          type="search"
          placeholder={t("economy.countries.searchPlaceholder")}
          aria-label={t("economy.countries.searchAria")}
          bind:value={query}
        />
        <p class="muted small">{t("map.selectHint")}</p>
        <div class="country-list">
          {#each filteredCountries as country (country.tag)}
            <button
              type="button"
              class="country-row"
              class:selected={selectedTag === country.tag}
              onclick={() => (selectedTag = country.tag)}
              ondblclick={() => onOpenCountry?.(country.tag)}
            >
              <Flag tag={country.tag} />
              <span class="country-name">{country.name || country.tag}</span>
              <span class="muted small">{country.tag}</span>
              {#if mapTheme.isThematic}
                <span
                  class="muted small row-value"
                  title={mapTheme.countryValueText.get(country.tag) ?? ""}
                >
                  {mapTheme.countryValueText.get(country.tag) ?? ""}
                </span>
              {:else}
                <span class="muted small num">{country.provinces}</span>
              {/if}
            </button>
          {:else}
            <p class="muted small pad">{t("economy.countries.noMatch")}</p>
          {/each}
        </div>
        {#if selectedCountry}
          <div class="selected-card">
            <div class="selected-head">
              <Flag tag={selectedCountry.tag} width={28} />
              <div>
                <strong>{selectedCountry.name || selectedCountry.tag}</strong>
                <div class="muted small">{selectedCountry.tag}</div>
              </div>
            </div>
            <div class="selected-stats">
              <span class="muted">{t("map.provinces")}</span>
              <strong>{formatNumber(selectedCountry.provinces)}</strong>
              <span class="muted">{t("map.population")}</span>
              <strong>{formatNumber(selectedCountry.population)}</strong>
              {#each selectedRows as row, index (index)}
                <span class="muted">{row.label}</span>
                <strong>{row.value}</strong>
              {/each}
            </div>
            <div class="selected-actions">
              <button
                type="button"
                class="primary"
                onclick={() => onOpenCountry?.(selectedCountry.tag)}
              >
                {t("map.openCountry")}
              </button>
              <button type="button" class="secondary" onclick={() => (selectedTag = "")}>
                {t("map.clearSelection")}
              </button>
            </div>
          </div>
        {/if}
      </aside>
    </div>
  {/if}
</div>

<style>
  .map-tab {
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }
  .map-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.8rem;
    flex-wrap: wrap;
  }
  .map-head h2 {
    margin: 0 0 0.25rem;
    font-size: 1.1rem;
  }
  .theme-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
  }
  .category-switch,
  .view-switch {
    display: inline-flex;
    flex-wrap: wrap;
    padding: 0.15rem;
    gap: 0.15rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--panel);
  }
  .category-switch button,
  .view-switch button {
    border: none;
    border-radius: 4px;
    background: transparent;
    color: inherit;
    padding: 0.3rem 0.65rem;
    font-size: 0.82rem;
    cursor: pointer;
  }
  .category-switch button:hover:not(.active),
  .view-switch button:hover:not(.active) {
    background: var(--panel-2);
  }
  .category-switch button.active {
    background: var(--panel-2);
    box-shadow: inset 0 -2px 0 var(--accent);
    font-weight: 600;
  }
  .view-switch button.active {
    background: var(--accent);
    color: #1b1d22;
    font-weight: 600;
  }
  .view-switch button {
    font-size: 0.78rem;
    padding: 0.28rem 0.55rem;
  }
  .inline-select {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.8rem;
  }
  .inline-select select {
    max-width: 220px;
  }
  .econ-notice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    padding: 0.45rem 0.7rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: rgba(201, 162, 39, 0.08);
    font-size: 0.82rem;
  }
  .econ-error {
    color: #ffb4a8;
  }
  .intro {
    margin: 0;
    font-size: 0.85rem;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    font-size: 0.82rem;
  }
  .warnings {
    margin: 0;
    padding: 0.45rem 0.9rem 0.45rem 1.7rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: rgba(201, 162, 39, 0.08);
    font-size: 0.82rem;
    line-height: 1.45;
  }
  .png-msg {
    margin: 0;
    font-size: 0.82rem;
  }
  .png-msg.error {
    color: #ffb4a8;
  }
  .empty {
    text-align: center;
    padding: 1.5rem 1rem;
    display: grid;
    justify-items: center;
    gap: 0.5rem;
  }
  .empty h3 {
    margin: 0;
    font-size: 1rem;
  }
  .map-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 260px;
    gap: 0.75rem;
    align-items: start;
  }
  @media (max-width: 980px) {
    .map-layout {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .map-main {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 0.9rem;
    font-size: 0.78rem;
  }
  .legend-item {
    display: inline-flex;
    align-items: center;
    gap: 0.32rem;
  }
  .swatch {
    display: inline-block;
    width: 0.85rem;
    height: 0.85rem;
    border-radius: 3px;
    border: 1px solid var(--border);
  }
  .swatch.water {
    background: rgb(47, 111, 159);
  }
  .swatch.unowned {
    background: rgb(92, 96, 104);
  }
  .swatch.selected-swatch {
    border-color: rgb(255, 216, 74);
    box-shadow: 0 0 0 1px rgba(26, 24, 20, 0.9);
  }
  .swatch.hatched {
    background: repeating-linear-gradient(
      45deg,
      rgb(120, 124, 132) 0 3px,
      rgb(232, 228, 214) 3px 6px
    );
  }
  .legend-detail {
    opacity: 0.8;
    font-size: 0.72rem;
  }
  .legend-scale {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 0.55rem;
  }
  .legend-step {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    font-variant-numeric: tabular-nums;
  }
  .legend-note {
    flex-basis: 100%;
    font-size: 0.74rem;
    opacity: 0.9;
  }
  .selected-legend {
    color: var(--text);
  }
  .link-btn {
    border: none;
    background: transparent;
    color: var(--accent);
    padding: 0;
    font-size: 0.76rem;
    text-decoration: underline;
    cursor: pointer;
  }
  .legend-hints {
    margin-left: auto;
    display: inline-flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.2rem 0.75rem;
  }
  .map-side {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    min-width: 0;
  }
  .map-side input {
    width: 100%;
  }
  .small {
    font-size: 0.78rem;
    margin: 0;
  }
  .country-list {
    display: flex;
    flex-direction: column;
    max-height: 430px;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--panel);
  }
  .country-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    width: 100%;
    border: none;
    border-bottom: 1px solid var(--border);
    border-radius: 0;
    background: transparent;
    padding: 0.35rem 0.5rem;
    font-size: 0.82rem;
    text-align: left;
  }
  .country-row:last-child {
    border-bottom: none;
  }
  .country-row:hover {
    background: var(--panel-2);
  }
  .country-row.selected {
    background: rgba(201, 162, 39, 0.16);
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .country-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row-value {
    max-width: 44%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: right;
  }
  .selected-card {
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--panel);
    padding: 0.6rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .selected-head {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .selected-stats {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.2rem 0.5rem;
    font-size: 0.82rem;
    align-items: center;
  }
  .selected-actions {
    display: flex;
    gap: 0.4rem;
  }
</style>

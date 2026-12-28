<script lang="ts">
  import { untrack } from "svelte";
  import type { GameConfig, MapCountry, MapMetadata } from "../lib/types";
  import { invoke, isTauri } from "../lib/brief";
  import { exportFileName, pickExportPath, savePngDataUrl } from "../lib/export";
  import { formatNumber } from "../lib/format";
  import { localeTag, t } from "../lib/i18n.svelte";
  import { persistViewPrefs, prefs } from "../lib/prefs.svelte";
  import Flag from "./Flag.svelte";
  import ResetViewButton from "./ResetViewButton.svelte";
  import WorldMap from "./WorldMap.svelte";

  let {
    savePath,
    saveKey = 0,
    config,
    onOpenCountry,
  }: {
    savePath: string;
    saveKey?: number;
    config: GameConfig;
    onOpenCountry?: (tag: string) => void;
  } = $props();

  let metadata = $state<MapMetadata | null>(null);
  let raster = $state<Uint16Array | null>(null);
  let loading = $state(false);
  let error = $state("");
  let request = 0;

  let selectedTag = $state(prefs.map.selectedTag);
  let query = $state("");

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
      .filter((c) => c.provinces > 0 || c.population > 0)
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

  const selectedCountry = $derived(
    selectedTag ? (metadata?.countries.find((c) => c.tag === selectedTag) ?? null) : null,
  );

  $effect(() => {
    prefs.map.selectedTag = selectedTag;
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

  async function loadMap() {
    const req = ++request;
    error = "";
    metadata = null;
    raster = null;
    loading = true;
    try {
      if (!isTauri()) throw new Error(t("app.noBackend"));
      const path = savePath.trim();
      if (!path) throw new Error(t("app.noPath"));
      const meta = await invoke<MapMetadata>("load_map", { path, config });
      const raw = await invoke<unknown>("load_map_raster", { token: meta.rasterToken });
      if (req !== request) return;
      const ids = decodeRaster(raw, meta);
      if (selectedTag && !meta.countries.some((c) => c.tag === selectedTag)) {
        selectedTag = "";
      }
      metadata = meta;
      raster = ids;
    } catch (e) {
      if (req === request) {
        error = String(e);
        metadata = null;
        raster = null;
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
    if (!metadata) {
      pngError = t("map.pngNotReady");
      return;
    }
    const dataUrl = mapRef?.pngDataUrl(t("map.pngTitle", { date: metadata.metadata.date }));
    if (!dataUrl) {
      pngError = t("map.pngNotReady");
      return;
    }
    pngBusy = true;
    try {
      const path = await pickExportPath(
        exportFileName("vic2-mapa-politico", metadata.metadata.date, "png"),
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

  {#if metadata}
    <div class="meta muted">
      <span>
        {t("map.summary", {
          date: metadata.metadata.date,
          countries: metadata.countries.length,
          provinces: metadata.provinces.length,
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
  {:else if metadata && raster}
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
          {selectedTag}
          onOpenCountry={(tag) => onOpenCountry?.(tag)}
        />
        <div class="legend muted">
          <span class="legend-item">
            <span class="swatch water"></span>{t("map.water")}
          </span>
          <span class="legend-item">
            <span class="swatch unowned"></span>{t("map.unowned")}
          </span>
          {#if selectedCountry}
            <span class="legend-item">
              <span
                class="swatch"
                style={`background: rgb(${selectedCountry.color[0]}, ${selectedCountry.color[1]}, ${selectedCountry.color[2]});`}
              ></span>{t("map.selectedLegend")}:
              {selectedCountry.name || selectedCountry.tag}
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
              <span class="muted small num">{country.provinces}</span>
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
            </div>
            <button
              type="button"
              class="primary"
              onclick={() => onOpenCountry?.(selectedCountry.tag)}
            >
              {t("map.openCountry")}
            </button>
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
</style>

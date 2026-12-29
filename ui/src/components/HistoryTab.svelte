<script lang="ts">
  import { untrack } from "svelte";
  import { invoke, isTauri } from "../lib/brief";
  import {
    categoryLabel,
    formatCompact,
    formatMoney,
    formatPerCapita,
    formatPercent,
    formatPrice,
  } from "../lib/economy";
  import {
    exportComparison,
    exportFileName,
    exportSnapshot,
    formatBytes,
    pickExportPath,
  } from "../lib/export";
  import { formatNumber, prettyId } from "../lib/format";
  import { localeTag, t } from "../lib/i18n.svelte";
  import {
    HISTORY_COUNTRY_COLUMN_KEYS,
    HISTORY_LIST_COLUMN_KEYS,
    HISTORY_PRODUCT_COLUMN_KEYS,
    HISTORY_WAR_COLUMN_KEYS,
    persistViewPrefs,
    prefs,
    toggleHiddenColumn,
  } from "../lib/prefs.svelte";
  import type {
    CountryDelta,
    ExportOption,
    ProductDelta,
    SnapshotComparison,
    SnapshotSummary,
    SnapshotWar,
  } from "../lib/types";
  import ColumnPicker from "./ColumnPicker.svelte";
  import Flag from "./Flag.svelte";
  import ProductIcon from "./ProductIcon.svelte";
  import ResetViewButton from "./ResetViewButton.svelte";

  let {
    refreshKey = 0,
    initialCountryTag = "",
  }: {
    refreshKey?: number;
    initialCountryTag?: string;
  } = $props();

  const desktop = isTauri();

  let items = $state<SnapshotSummary[]>([]);
  let loading = $state(false);
  let error = $state("");
  let notice = $state("");
  let dir = $state("");
  let fromId = $state(prefs.history.fromId);
  let toId = $state(prefs.history.toId);
  let comparison = $state<SnapshotComparison | null>(null);
  let compareLoading = $state(false);
  let compareError = $state("");
  let busyId = $state("");
  let cmpBusy = $state("");
  let countryQuery = $state(prefs.history.countryQuery);
  let productQuery = $state(prefs.history.productQuery);
  let showAllCountries = $state(prefs.history.showAllCountries);
  let showAllProducts = $state(prefs.history.showAllProducts);
  let countryHiddenColumns = $state<string[]>([
    ...prefs.history.countryHiddenColumns,
  ]);
  let productHiddenColumns = $state<string[]>([
    ...prefs.history.productHiddenColumns,
  ]);
  let warHiddenColumns = $state<string[]>([...prefs.history.warHiddenColumns]);
  let listHiddenColumns = $state<string[]>([...prefs.history.listHiddenColumns]);
  let appliedInitialCountryTag = "";

  const countryColumnOptions = $derived([
    { key: "country", label: t("history.col.country") },
    { key: "rank", label: t("history.col.rank") },
    { key: "currentGdp", label: t("history.col.currentGdp") },
    { key: "gdpChange", label: t("history.col.gdpChange") },
    { key: "percentChange", label: t("history.col.percentChange") },
    { key: "currentGdpReal", label: t("history.col.currentGdpReal") },
    { key: "gdpRealChange", label: t("history.col.gdpRealChange") },
    { key: "gdpDeflator", label: t("history.col.gdpDeflator") },
    { key: "gdpRgo", label: t("history.col.gdpRgo") },
    { key: "gdpFactory", label: t("history.col.gdpFactory") },
    { key: "gdpArtisan", label: t("history.col.gdpArtisan") },
    { key: "population", label: t("history.col.population") },
    { key: "gdpPerCapita", label: t("history.col.gdpPerCapita") },
    { key: "gdpRealPerCapita", label: t("history.col.gdpRealPerCapita") },
  ]);

  const productColumnOptions = $derived([
    { key: "product", label: t("history.col.product") },
    { key: "price", label: t("history.col.price") },
    { key: "priceChange", label: t("history.col.priceChange") },
    { key: "percentChange", label: t("history.col.percentChange") },
    { key: "currentInflation", label: t("history.col.currentInflation") },
    { key: "supplyDelta", label: t("history.col.supplyDelta") },
    { key: "demandDelta", label: t("history.col.demandDelta") },
    { key: "consumptionDelta", label: t("history.col.consumptionDelta") },
  ]);

  const warColumnOptions = $derived([
    { key: "status", label: t("history.col.status") },
    { key: "war", label: t("history.col.war") },
    { key: "attacker", label: t("history.col.attacker") },
    { key: "defender", label: t("history.col.defender") },
    { key: "startEnd", label: t("history.col.startEnd") },
    { key: "cb", label: t("history.col.cb") },
    { key: "battles", label: t("history.col.battles") },
    { key: "losses", label: t("history.col.losses") },
  ]);

  const listColumnOptions = $derived([
    { key: "gameDate", label: t("history.list.gameDate") },
    { key: "player", label: t("history.list.player") },
    { key: "saved", label: t("history.list.saved") },
    { key: "gdp", label: t("history.list.gdp") },
    { key: "gdpReal", label: t("history.list.gdpReal") },
    { key: "gdpDeflator", label: t("history.list.gdpDeflator") },
    { key: "population", label: t("history.list.population") },
    { key: "wars", label: t("history.list.wars") },
    { key: "countriesGoods", label: t("history.list.countriesGoods") },
    { key: "mods", label: t("history.list.mods") },
    { key: "actions", label: t("history.list.actions") },
  ]);

  $effect(() => {
    prefs.history.fromId = fromId;
    prefs.history.toId = toId;
    prefs.history.countryQuery = countryQuery;
    prefs.history.productQuery = productQuery;
    prefs.history.showAllCountries = showAllCountries;
    prefs.history.showAllProducts = showAllProducts;
    prefs.history.countryHiddenColumns = [...countryHiddenColumns];
    prefs.history.productHiddenColumns = [...productHiddenColumns];
    prefs.history.warHiddenColumns = [...warHiddenColumns];
    prefs.history.listHiddenColumns = [...listHiddenColumns];
    persistViewPrefs();
  });

  function toggleColumn(
    target: "country" | "product" | "war" | "list",
    key: string,
  ) {
    if (target === "country") {
      countryHiddenColumns = toggleHiddenColumn(
        countryHiddenColumns,
        key,
        HISTORY_COUNTRY_COLUMN_KEYS,
      );
    } else if (target === "product") {
      productHiddenColumns = toggleHiddenColumn(
        productHiddenColumns,
        key,
        HISTORY_PRODUCT_COLUMN_KEYS,
      );
    } else if (target === "war") {
      warHiddenColumns = toggleHiddenColumn(
        warHiddenColumns,
        key,
        HISTORY_WAR_COLUMN_KEYS,
      );
    } else {
      listHiddenColumns = toggleHiddenColumn(
        listHiddenColumns,
        key,
        HISTORY_LIST_COLUMN_KEYS,
      );
    }
  }

  function resetView() {
    const newest = items[0]?.id ?? "";
    toId = newest;
    fromId = items.find((s) => s.id !== newest)?.id ?? "";
    comparison = null;
    compareError = "";
    countryQuery = "";
    productQuery = "";
    showAllCountries = false;
    showAllProducts = false;
    countryHiddenColumns = [];
    productHiddenColumns = [];
    warHiddenColumns = [];
    listHiddenColumns = [];
  }

  // Pre-filter the country comparison when arriving from a country profile.
  $effect(() => {
    const preferred = initialCountryTag.trim();
    if (!preferred || preferred === appliedInitialCountryTag) return;
    appliedInitialCountryTag = preferred;
    countryQuery = preferred;
    showAllCountries = true;
  });

  const countryExports = $derived.by((): ExportOption[] => [
    { kind: "comparison-json", label: t("history.export.fullJson"), ext: "json", filter: "JSON" },
    { kind: "comparison-summary-csv", label: t("history.export.summaryCsv"), ext: "csv", filter: "CSV" },
    { kind: "comparison-countries-csv", label: t("history.export.countriesCsv"), ext: "csv", filter: "CSV" },
    { kind: "comparison-products-csv", label: t("history.export.productsCsv"), ext: "csv", filter: "CSV" },
    { kind: "comparison-wars-csv", label: t("history.export.warsCsv"), ext: "csv", filter: "CSV" },
  ]);

  function formatSaved(ms: number): string {
    if (!Number.isFinite(ms) || ms <= 0) return "-";
    try {
      return new Date(ms).toLocaleString(localeTag(), {
        day: "2-digit",
        month: "2-digit",
        year: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      });
    } catch {
      return new Date(ms).toISOString();
    }
  }

  function baseName(path: string): string {
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  function signedNumber(n: number): string {
    if (!Number.isFinite(n)) return "-";
    const text = formatCompact(Math.abs(n));
    return n > 0 ? `+${text}` : n < 0 ? `−${text}` : text;
  }

  function signedInt(n: number): string {
    if (!Number.isFinite(n)) return "-";
    if (n === 0) return "0";
    return `${n > 0 ? "+" : "−"}${formatNumber(Math.abs(n))}`;
  }

  function signedMoney(n: number): string {
    if (!Number.isFinite(n) || n === 0) return formatMoney(0);
    return `${n > 0 ? "+" : "−"}${formatMoney(Math.abs(n))}`;
  }

  function signedPrice(n: number): string {
    if (!Number.isFinite(n) || n === 0) return formatPrice(0);
    return `${n > 0 ? "+" : "−"}${formatPrice(Math.abs(n))}`;
  }

  function signedPerCapita(n: number): string {
    if (!Number.isFinite(n) || n === 0) return formatPerCapita(0);
    return `${n > 0 ? "+" : "−"}${formatPerCapita(Math.abs(n))}`;
  }

  function signedPercent(p: number | null, digits = 1): string {
    if (p === null || !Number.isFinite(p)) return "—";
    return `${p > 0 ? "+" : p < 0 ? "−" : ""}${formatPercent(Math.abs(p), digits)}`;
  }

  function formatDeflator(n: number): string {
    if (!Number.isFinite(n)) return "-";
    return n.toLocaleString(localeTag(), { maximumFractionDigits: 1 });
  }

  function signedDeflator(n: number): string {
    if (!Number.isFinite(n) || n === 0) return formatDeflator(0);
    return `${n > 0 ? "+" : "−"}${formatDeflator(Math.abs(n))}`;
  }

  function perCapitaFrom(gdp: number, population: number): number {
    return population > 0 ? (gdp / population) * 100000 : 0;
  }

  const historySectors = $derived.by(() => {
    if (!comparison) return [];
    const from = comparison.totals.gdpSectorsFrom;
    const to = comparison.totals.gdpSectorsTo;
    const delta = comparison.totals.gdpSectorsDelta;
    return [
      { key: "rgo", label: t("economy.sector.rgo"), from: from.rgo, to: to.rgo, delta: delta.rgo },
      {
        key: "factory",
        label: t("economy.sector.factory"),
        from: from.factory,
        to: to.factory,
        delta: delta.factory,
      },
      {
        key: "artisan",
        label: t("economy.sector.artisan"),
        from: from.artisan,
        to: to.artisan,
        delta: delta.artisan,
      },
    ];
  });

  function percentOf(delta: number, from: number): number | null {
    if (!(Math.abs(from) > 0) || !Number.isFinite(from) || !Number.isFinite(delta)) return null;
    return (delta / Math.abs(from)) * 100;
  }

  function tone(value: number): string {
    return value > 0 ? "pos" : value < 0 ? "neg" : "muted";
  }

  function rankMove(c: CountryDelta): { text: string; cls: string } {
    if (c.rankFrom === null && c.rankTo !== null)
      return { text: t("history.rank.new"), cls: "pos" };
    if (c.rankFrom !== null && c.rankTo === null)
      return { text: t("history.rank.left"), cls: "neg" };
    if (c.rankFrom === null || c.rankTo === null) return { text: "", cls: "muted" };
    const diff = c.rankFrom - c.rankTo;
    if (diff > 0) return { text: `▲ ${diff}`, cls: "pos" };
    if (diff < 0) return { text: `▼ ${Math.abs(diff)}`, cls: "neg" };
    return { text: "=", cls: "muted" };
  }

  async function loadList() {
    if (!desktop) return;
    loading = true;
    error = "";
    try {
      const list = await invoke<SnapshotSummary[]>("history_list");
      items = list;
      if (!dir) {
        try {
          dir = await invoke<string>("history_dir");
        } catch {
          // optional information
        }
      }
      reconcileSelection(list);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function reconcileSelection(list: SnapshotSummary[]) {
    const ids = new Set(list.map((s) => s.id));
    if (!ids.has(toId)) toId = list[0]?.id ?? "";
    if (!ids.has(fromId) || fromId === toId) {
      fromId = list.find((s) => s.id !== toId)?.id ?? "";
    }
    if (comparison && (!ids.has(comparison.from.id) || !ids.has(comparison.to.id))) {
      comparison = null;
    }
  }

  $effect(() => {
    void refreshKey;
    untrack(() => {
      void loadList();
    });
  });

  const orderedItems = $derived([...items].reverse());

  async function runCompare() {
    if (!fromId || !toId || fromId === toId) return;
    compareLoading = true;
    compareError = "";
    error = "";
    notice = "";
    try {
      comparison = await invoke<SnapshotComparison>("compare_history", { fromId, toId });
    } catch (e) {
      compareError = String(e);
    } finally {
      compareLoading = false;
    }
  }

  function swapSelection() {
    if (!fromId || !toId) return;
    const prev = fromId;
    fromId = toId;
    toId = prev;
  }

  async function removeSnapshot(s: SnapshotSummary) {
    const label = `${s.gameDate} (${s.playerName || s.player})`;
    if (!window.confirm(t("history.deleteConfirm", { label }))) return;
    busyId = s.id;
    error = "";
    notice = "";
    try {
      await invoke<boolean>("history_delete", { id: s.id });
      if (comparison && (comparison.from.id === s.id || comparison.to.id === s.id)) {
        comparison = null;
      }
      await loadList();
    } catch (e) {
      error = String(e);
    } finally {
      busyId = "";
    }
  }

  async function exportSnapshotJson(s: SnapshotSummary) {
    busyId = s.id;
    error = "";
    notice = "";
    try {
      const name = exportFileName(`vic2-snapshot-${s.id}`, s.gameDate, "json");
      const path = await pickExportPath(name, "json", "JSON");
      if (!path) return;
      const result = await exportSnapshot(s.id, path);
      notice = t("export.done", { path: result.path, size: formatBytes(result.bytes) });
    } catch (e) {
      error = String(e);
    } finally {
      busyId = "";
    }
  }

  async function exportCmp(option: ExportOption) {
    const cmp = comparison;
    if (!cmp || cmpBusy) return;
    error = "";
    notice = "";
    cmpBusy = option.kind;
    try {
      const name = exportFileName(
        `vic2-comparativa-${cmp.from.id}-a-${cmp.to.id}-${option.kind}`,
        cmp.to.gameDate,
        option.ext,
      );
      const path = await pickExportPath(name, option.ext, option.filter);
      if (!path) return;
      const result = await exportComparison(cmp.from.id, cmp.to.id, option.kind, path);
      notice = t("export.done", { path: result.path, size: formatBytes(result.bytes) });
    } catch (e) {
      error = String(e);
    } finally {
      cmpBusy = "";
    }
  }

  const namesByTag = $derived.by(() => {
    const map = new Map<string, string>();
    if (!comparison) return map;
    for (const c of comparison.countries) map.set(c.tag, c.name || c.tag);
    return map;
  });

  function nameForTag(tag: string): string {
    if (!tag) return "—";
    return namesByTag.get(tag) ?? tag;
  }

  const filteredCountries = $derived.by((): CountryDelta[] => {
    if (!comparison) return [];
    const q = countryQuery.trim().toLowerCase();
    const rows = comparison.countries.filter((c) => {
      if (!q) return true;
      return `${c.tag} ${c.name} ${c.fromTag ?? ""} ${c.toTag ?? ""} ${c.lineage ?? ""}`
        .toLowerCase()
        .includes(q);
    });
    return showAllCountries ? rows : rows.slice(0, 12);
  });

  const filteredProducts = $derived.by((): ProductDelta[] => {
    if (!comparison) return [];
    const q = productQuery.trim().toLowerCase();
    const rows = comparison.products.filter((p) => {
      if (!q) return true;
      return `${p.name} ${p.displayName} ${categoryLabel(p.category)}`
        .toLowerCase()
        .includes(q);
    });
    return showAllProducts ? rows : rows.slice(0, 12);
  });

  interface WarRow {
    status: string;
    tone: string;
    war: SnapshotWar;
  }

  const warRows = $derived.by((): WarRow[] => {
    if (!comparison) return [];
    return [
      ...comparison.warsStarted.map((war) => ({
        status: t("history.wars.statusStarted"),
        tone: "new",
        war,
      })),
      ...comparison.warsEnded.map((war) => ({
        status: t("history.wars.statusEnded"),
        tone: "ended",
        war,
      })),
      ...comparison.warsOngoing.map((war) => ({
        status: t("history.wars.statusOngoing"),
        tone: "ongoing",
        war,
      })),
    ];
  });
</script>

<div class="history">
  <div class="head-row">
    <div>
      <h2>{t("history.title")}</h2>
      <p class="muted small">{t("history.intro")}</p>
    </div>
    <div class="head-actions">
      <ResetViewButton onreset={resetView} />
      <button class="secondary" onclick={() => void loadList()} disabled={loading || !desktop}>
        {loading ? t("history.loading") : t("history.refresh")}
      </button>
    </div>
  </div>

  {#if !desktop}
    <div class="empty-panel">
      <p class="muted">{t("history.desktopOnly")}</p>
    </div>
  {:else}
    {#if dir}
      <p class="muted dir" title={dir}>
        {t("history.dirLabel")} <code>{dir}</code>
      </p>
    {/if}

    {#if error}
      <div class="banner error">{error}</div>
    {/if}
    {#if notice}
      <div class="banner">{notice}</div>
    {/if}

    {#if items.length > 0}
      <section class="compare-bar">
        <h3>{t("history.compare.title")}</h3>
        <div class="compare-controls">
          <label>
            <span class="muted">{t("history.compare.from")}</span>
            <select bind:value={fromId} aria-label={t("history.compare.fromAria")}>
              <option value="">—</option>
              {#each orderedItems as s (s.id)}
                <option value={s.id}>
                  {s.gameDate} · {s.playerName || s.player} · {formatSaved(s.savedAtMs)}
                </option>
              {/each}
            </select>
          </label>
          <button
            class="secondary icon"
            onclick={swapSelection}
            title={t("history.compare.swapTitle")}
            aria-label={t("history.compare.swapTitle")}
            disabled={!fromId || !toId}
          >
            ⇄
          </button>
          <label>
            <span class="muted">{t("history.compare.to")}</span>
            <select bind:value={toId} aria-label={t("history.compare.toAria")}>
              <option value="">—</option>
              {#each orderedItems as s (s.id)}
                <option value={s.id}>
                  {s.gameDate} · {s.playerName || s.player} · {formatSaved(s.savedAtMs)}
                </option>
              {/each}
            </select>
          </label>
          <button
            class="primary"
            onclick={() => void runCompare()}
            disabled={!fromId || !toId || fromId === toId || compareLoading}
          >
            {compareLoading ? t("history.compare.comparing") : t("history.compare.compare")}
          </button>
        </div>
        {#if items.length === 1}
          <p class="muted small">{t("history.compare.needAnother")}</p>
        {/if}
        {#if compareError}
          <p class="banner error">{compareError}</p>
        {/if}
      </section>
    {/if}

    {#if comparison}
      <section class="cmp-head panel">
        <div class="cmp-title">
          <button class="secondary" onclick={() => (comparison = null)}>
            {t("history.compare.back")}
          </button>
          <div>
            <h2>{comparison.from.gameDate} → {comparison.to.gameDate}</h2>
            <p class="muted small">
              {comparison.from.playerName || comparison.from.player} ({comparison.from.player})
              {#if comparison.to.player !== comparison.from.player}
                · {comparison.to.playerName || comparison.to.player} ({comparison.to.player})
              {/if}
              {#if comparison.daysElapsed !== null}
                · {t("history.compare.days", {
                  n: comparison.daysElapsed.toLocaleString(localeTag()),
                })}
              {/if}
              · {comparison.from.mods.length > 0
                ? comparison.from.mods.join(", ")
                : t("history.compare.noMods")}
            </p>
          </div>
        </div>
        <div class="cmp-exports" role="group" aria-label={t("history.compare.exportAria")}>
          {#each countryExports as option (option.kind)}
            <button
              class="secondary"
              onclick={() => void exportCmp(option)}
              title={option.kind}
              disabled={cmpBusy !== ""}
            >
              {cmpBusy === option.kind
                ? t("history.compare.exporting")
                : option.label}
              <small class="muted">.{option.ext}</small>
            </button>
          {/each}
        </div>
      </section>

      <section class="cards">
        <div class="card">
          <span class="muted">{t("history.kpi.totalGdp")}</span>
          <strong>{formatMoney(comparison.totals.gdpTo)}</strong>
          <small class={tone(comparison.totals.gdpDelta)}>
            {signedMoney(comparison.totals.gdpDelta)}
            ({signedPercent(percentOf(comparison.totals.gdpDelta, comparison.totals.gdpFrom))})
          </small>
        </div>
        <div class="card">
          <span class="muted">{t("history.kpi.totalGdpReal")}</span>
          <strong>{formatMoney(comparison.totals.gdpRealTo)}</strong>
          <small class={tone(comparison.totals.gdpRealDelta)}>
            {signedMoney(comparison.totals.gdpRealDelta)}
            ({signedPercent(
              percentOf(comparison.totals.gdpRealDelta, comparison.totals.gdpRealFrom),
            )})
          </small>
        </div>
        <div class="card">
          <span class="muted">{t("history.kpi.gdpDeflator")}</span>
          <strong>{formatDeflator(comparison.totals.gdpDeflatorTo)}</strong>
          <small class={tone(comparison.totals.gdpDeflatorDelta)}>
            {signedDeflator(comparison.totals.gdpDeflatorDelta)}
            <span class="muted">
              · {t("history.kpi.before", { n: formatDeflator(comparison.totals.gdpDeflatorFrom) })}
            </span>
          </small>
        </div>
        <div class="card">
          <span class="muted">{t("history.kpi.totalPopulation")}</span>
          <strong>{formatCompact(comparison.totals.populationTo)}</strong>
          <small class={tone(comparison.totals.populationDelta)}>
            {signedNumber(comparison.totals.populationDelta)}
            ({signedPercent(
              percentOf(comparison.totals.populationDelta, comparison.totals.populationFrom),
            )})
          </small>
        </div>
        <div class="card">
          <span class="muted">{t("history.kpi.gdpPerCapita")}</span>
          <strong>{formatPerCapita(comparison.totals.gdpPerCapitaTo)}</strong>
          <small class={tone(comparison.totals.gdpPerCapitaDelta)}>
            {signedPerCapita(comparison.totals.gdpPerCapitaDelta)}
          </small>
        </div>
        <div class="card">
          <span class="muted">{t("history.kpi.gdpRealPerCapita")}</span>
          <strong>
            {formatPerCapita(
              perCapitaFrom(comparison.totals.gdpRealTo, comparison.totals.populationTo),
            )}
          </strong>
          <small class={tone(perCapitaFrom(comparison.totals.gdpRealTo, comparison.totals.populationTo) - perCapitaFrom(comparison.totals.gdpRealFrom, comparison.totals.populationFrom))}>
            {signedPerCapita(
              perCapitaFrom(comparison.totals.gdpRealTo, comparison.totals.populationTo) -
                perCapitaFrom(comparison.totals.gdpRealFrom, comparison.totals.populationFrom),
            )}
          </small>
        </div>
        {#each historySectors as sector (sector.key)}
          <div class="card">
            <span class="muted">{sector.label}</span>
            <strong>{formatMoney(sector.to.nominal)}</strong>
            <small class={tone(sector.delta.nominal)}>
              {signedMoney(sector.delta.nominal)}
              <span class="muted">
                · {t("economy.sectors.realLabel", { value: formatMoney(sector.to.real) })}
              </span>
            </small>
          </div>
        {/each}
        <div class="card">
          <span class="muted">{t("history.kpi.worldAvgPrice")}</span>
          <strong>{formatPrice(comparison.totals.worldAvgPriceTo)}</strong>
          <small class={tone(comparison.totals.worldAvgPriceDelta)}>
            {signedPrice(comparison.totals.worldAvgPriceDelta)}
            ({signedPercent(
              percentOf(comparison.totals.worldAvgPriceDelta, comparison.totals.worldAvgPriceFrom),
            )})
          </small>
        </div>
        <div class="card">
          <span class="muted">{t("history.kpi.activeWars")}</span>
          <strong>{comparison.totals.activeWarsTo}</strong>
          <small class={tone(comparison.totals.activeWarsDelta)}>
            {comparison.totals.activeWarsDelta > 0 ? "+" : ""}{comparison.totals.activeWarsDelta}
            <span class="muted">
              {t("history.kpi.before", { n: comparison.totals.activeWarsFrom })}
            </span>
          </small>
        </div>
        <div class="card">
          <span class="muted">{t("history.kpi.battleLosses")}</span>
          <strong>{formatNumber(comparison.totals.battleLossesTo)}</strong>
          <small class={tone(comparison.totals.battleLossesDelta)}>
            {signedInt(comparison.totals.battleLossesDelta)}
            <span class="muted">
              · {t("history.kpi.battles", { n: comparison.totals.battlesTo })}
            </span>
          </small>
        </div>
      </section>

      {#if !comparison.hasEconomy}
        <p class="warn">{t("history.noEconomy")}</p>
      {/if}

      {#if comparison.appliedLineages.length > 0}
        <p class="warn">
          {t("history.lineagesApplied", { list: comparison.appliedLineages.join(", ") })}
        </p>
      {/if}

      <section class="panel">
        <div class="panel-head">
          <h3>{t("history.countries.title")}</h3>
          <div class="panel-tools">
            <ColumnPicker
              columns={countryColumnOptions}
              hidden={countryHiddenColumns}
              ontoggle={(key) => toggleColumn("country", key)}
            />
            <input
              type="search"
              placeholder={t("history.countries.searchPlaceholder")}
              bind:value={countryQuery}
              aria-label={t("history.countries.searchAria")}
            />
          </div>
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th class:col-hidden={countryHiddenColumns.includes("country")}>{t("history.col.country")}</th>
                <th class:col-hidden={countryHiddenColumns.includes("rank")}>{t("history.col.rank")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("currentGdp")}>{t("history.col.currentGdp")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpChange")}>{t("history.col.gdpChange")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("percentChange")}>{t("history.col.percentChange")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("currentGdpReal")}>{t("history.col.currentGdpReal")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpRealChange")}>{t("history.col.gdpRealChange")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpDeflator")}>{t("history.col.gdpDeflator")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpRgo")}>{t("history.col.gdpRgo")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpFactory")}>{t("history.col.gdpFactory")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpArtisan")}>{t("history.col.gdpArtisan")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("population")}>{t("history.col.population")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpPerCapita")}>{t("history.col.gdpPerCapita")}</th>
                <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpRealPerCapita")}>{t("history.col.gdpRealPerCapita")}</th>
              </tr>
            </thead>
            <tbody>
              {#each filteredCountries as c (c.tag)}
                <tr>
                  <td class:col-hidden={countryHiddenColumns.includes("country")}>
                    <span class="tag" title={c.name}>
                      <Flag tag={c.tag} />
                      <span>{c.name}</span>
                      <small class="muted">{c.tag}</small>
                      {#if c.lineage}
                        <span
                          class="badge lineage"
                          title={t("history.lineageTitle", {
                            lineage: c.lineage,
                            from: c.fromTag ?? "—",
                            to: c.toTag ?? "—",
                          })}
                        >
                          {t("history.lineageBadge", {
                            from: c.fromTag ?? "—",
                            to: c.toTag ?? "—",
                          })}
                        </span>
                      {/if}
                      {#if !c.presentFrom}
                        <span class="badge active">{t("history.badge.new")}</span>
                      {:else if !c.presentTo}
                        <span class="badge active">{t("history.badge.disappears")}</span>
                      {/if}
                    </span>
                  </td>
                  <td class:col-hidden={countryHiddenColumns.includes("rank")}>
                    {c.rankFrom ?? "—"} → {c.rankTo ?? "—"}
                    {#if rankMove(c).text}
                      <small class={rankMove(c).cls}>{rankMove(c).text}</small>
                    {/if}
                  </td>
                  <td class="num" class:col-hidden={countryHiddenColumns.includes("currentGdp")} title={`${formatMoney(c.gdpFrom)} → ${formatMoney(c.gdpTo)}`}>
                    {formatMoney(c.gdpTo)}
                  </td>
                  <td class={`num ${tone(c.gdpDelta)}`} class:col-hidden={countryHiddenColumns.includes("gdpChange")}>{signedMoney(c.gdpDelta)}</td>
                  <td class={`num ${tone(c.gdpDelta)}`} class:col-hidden={countryHiddenColumns.includes("percentChange")}>{signedPercent(c.gdpPct)}</td>
                  <td class="num" class:col-hidden={countryHiddenColumns.includes("currentGdpReal")} title={`${formatMoney(c.gdpRealFrom)} → ${formatMoney(c.gdpRealTo)}`}>
                    {formatMoney(c.gdpRealTo)}
                  </td>
                  <td class={`num ${tone(c.gdpRealDelta)}`} class:col-hidden={countryHiddenColumns.includes("gdpRealChange")}>{signedMoney(c.gdpRealDelta)}</td>
                  <td class="num" class:col-hidden={countryHiddenColumns.includes("gdpDeflator")} title={`${formatDeflator(c.gdpDeflatorFrom)} → ${formatDeflator(c.gdpDeflatorTo)}`}>
                    {formatDeflator(c.gdpDeflatorTo)}
                    <small class="muted">
                      ({signedDeflator(c.gdpDeflatorTo - c.gdpDeflatorFrom)})
                    </small>
                  </td>
                  <td class="num" class:col-hidden={countryHiddenColumns.includes("gdpRgo")} title={t("economy.sectors.realLabel", { value: formatMoney(c.gdpSectorsTo.rgo.real) })}>
                    {formatMoney(c.gdpSectorsTo.rgo.nominal)}
                  </td>
                  <td class="num" class:col-hidden={countryHiddenColumns.includes("gdpFactory")} title={t("economy.sectors.realLabel", { value: formatMoney(c.gdpSectorsTo.factory.real) })}>
                    {formatMoney(c.gdpSectorsTo.factory.nominal)}
                  </td>
                  <td class="num" class:col-hidden={countryHiddenColumns.includes("gdpArtisan")} title={t("economy.sectors.realLabel", { value: formatMoney(c.gdpSectorsTo.artisan.real) })}>
                    {formatMoney(c.gdpSectorsTo.artisan.nominal)}
                  </td>
                  <td class={`num ${tone(c.populationDelta)}`} class:col-hidden={countryHiddenColumns.includes("population")}>
                    {signedNumber(c.populationDelta)}
                    <small class="muted"> / {formatCompact(c.populationTo)}</small>
                  </td>
                  <td class={`num ${tone(c.gdpPerCapitaDelta)}`} class:col-hidden={countryHiddenColumns.includes("gdpPerCapita")}>
                    {formatPerCapita(c.gdpPerCapitaTo)}
                    <small class="muted"> ({signedPerCapita(c.gdpPerCapitaDelta)})</small>
                  </td>
                  <td class="num" class:col-hidden={countryHiddenColumns.includes("gdpRealPerCapita")}>
                    {formatPerCapita(perCapitaFrom(c.gdpRealTo, c.populationTo))}
                    <small class="muted">
                      ({signedPerCapita(
                        perCapitaFrom(c.gdpRealTo, c.populationTo) -
                          perCapitaFrom(c.gdpRealFrom, c.populationFrom),
                      )})
                    </small>
                  </td>
                </tr>
              {:else}
                <tr>
                  <td colspan="14" class="muted">{t("history.countries.noMatch")}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if comparison.countries.length > 12}
          <button class="secondary more" onclick={() => (showAllCountries = !showAllCountries)}>
            {showAllCountries
              ? t("history.countries.showFewer")
              : t("history.countries.showAll", { n: comparison.countries.length })}
          </button>
        {/if}
      </section>

      <section class="panel">
        <div class="panel-head">
          <h3>{t("history.products.title")}</h3>
          <div class="panel-tools">
            <ColumnPicker
              columns={productColumnOptions}
              hidden={productHiddenColumns}
              ontoggle={(key) => toggleColumn("product", key)}
            />
            <input
              type="search"
              placeholder={t("history.products.searchPlaceholder")}
              bind:value={productQuery}
              aria-label={t("history.products.searchAria")}
            />
          </div>
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th class:col-hidden={productHiddenColumns.includes("product")}>{t("history.col.product")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("price")}>{t("history.col.price")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("priceChange")}>{t("history.col.priceChange")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("percentChange")}>{t("history.col.percentChange")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("currentInflation")}>{t("history.col.currentInflation")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("supplyDelta")}>{t("history.col.supplyDelta")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("demandDelta")}>{t("history.col.demandDelta")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("consumptionDelta")}>{t("history.col.consumptionDelta")}</th>
              </tr>
            </thead>
            <tbody>
              {#each filteredProducts as p (p.name)}
                <tr>
                  <td class:col-hidden={productHiddenColumns.includes("product")}>
                    <span class="tag" title={p.name}>
                      <ProductIcon name={p.name} color="#8a93a3" />
                      <span>{p.displayName}</span>
                      <small class="muted">{categoryLabel(p.category)}</small>
                    </span>
                  </td>
                  <td class="num" class:col-hidden={productHiddenColumns.includes("price")} title={`${formatPrice(p.priceFrom)} → ${formatPrice(p.priceTo)}`}>
                    {formatPrice(p.priceFrom)} → {formatPrice(p.priceTo)}
                  </td>
                  <td class={`num ${tone(p.priceDelta)}`} class:col-hidden={productHiddenColumns.includes("priceChange")}>{signedPrice(p.priceDelta)}</td>
                  <td class={`num ${tone(p.priceDelta)}`} class:col-hidden={productHiddenColumns.includes("percentChange")}>{signedPercent(p.pricePct)}</td>
                  <td class={`num ${tone(p.inflationDelta)}`} class:col-hidden={productHiddenColumns.includes("currentInflation")}>
                    {formatPercent(p.inflationTo)}
                    <small class="muted"> ({signedPercent(p.inflationDelta)})</small>
                  </td>
                  <td class={`num ${tone(p.supplyDelta)}`} class:col-hidden={productHiddenColumns.includes("supplyDelta")}>{signedNumber(p.supplyDelta)}</td>
                  <td class={`num ${tone(p.demandDelta)}`} class:col-hidden={productHiddenColumns.includes("demandDelta")}>{signedNumber(p.demandDelta)}</td>
                  <td class={`num ${tone(p.consumptionDelta)}`} class:col-hidden={productHiddenColumns.includes("consumptionDelta")}>
                    {signedNumber(p.consumptionDelta)}
                  </td>
                </tr>
              {:else}
                <tr>
                  <td colspan="8" class="muted">{t("history.products.noMatch")}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if comparison.products.length > 12}
          <button class="secondary more" onclick={() => (showAllProducts = !showAllProducts)}>
            {showAllProducts
              ? t("history.products.showFewer")
              : t("history.products.showAll", { n: comparison.products.length })}
          </button>
        {/if}
      </section>

      <section class="panel">
        <div class="panel-head">
          <h3>{t("history.wars.title")}</h3>
          <div class="panel-tools">
            <span class="muted small">
              {t("history.wars.meta", {
                started: comparison.warsStarted.length,
                ended: comparison.warsEnded.length,
                ongoing: comparison.warsOngoing.length,
              })}
            </span>
            <ColumnPicker
              columns={warColumnOptions}
              hidden={warHiddenColumns}
              ontoggle={(key) => toggleColumn("war", key)}
            />
          </div>
        </div>
        {#if warRows.length === 0}
          <p class="muted">{t("history.wars.none")}</p>
        {:else}
          <div class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th class:col-hidden={warHiddenColumns.includes("status")}>{t("history.col.status")}</th>
                  <th class:col-hidden={warHiddenColumns.includes("war")}>{t("history.col.war")}</th>
                  <th class:col-hidden={warHiddenColumns.includes("attacker")}>{t("history.col.attacker")}</th>
                  <th class:col-hidden={warHiddenColumns.includes("defender")}>{t("history.col.defender")}</th>
                  <th class:col-hidden={warHiddenColumns.includes("startEnd")}>{t("history.col.startEnd")}</th>
                  <th class:col-hidden={warHiddenColumns.includes("cb")}>{t("history.col.cb")}</th>
                  <th class="num" class:col-hidden={warHiddenColumns.includes("battles")}>{t("history.col.battles")}</th>
                  <th class="num" class:col-hidden={warHiddenColumns.includes("losses")}>{t("history.col.losses")}</th>
                </tr>
              </thead>
              <tbody>
                {#each warRows as row (`${row.status}-${row.war.name}-${row.war.startDate}`)}
                  <tr>
                    <td class:col-hidden={warHiddenColumns.includes("status")}>
                      <span class={`badge war-${row.tone}`}>{row.status}</span>
                    </td>
                    <td class:col-hidden={warHiddenColumns.includes("war")}>{row.war.name}</td>
                    <td class:col-hidden={warHiddenColumns.includes("attacker")}>
                      <span class="tag">
                        <Flag tag={row.war.originalAttacker} />
                        <span>{nameForTag(row.war.originalAttacker)}</span>
                      </span>
                    </td>
                    <td class:col-hidden={warHiddenColumns.includes("defender")}>
                      <span class="tag">
                        <Flag tag={row.war.originalDefender} />
                        <span>{nameForTag(row.war.originalDefender)}</span>
                      </span>
                    </td>
                    <td class:col-hidden={warHiddenColumns.includes("startEnd")}>
                      {row.war.startDate || "—"}
                      {#if row.war.endDate}
                        <small class="muted"> → {row.war.endDate}</small>
                      {/if}
                    </td>
                    <td class:col-hidden={warHiddenColumns.includes("cb")}>{prettyId(row.war.casusBelli)}</td>
                    <td class="num" class:col-hidden={warHiddenColumns.includes("battles")}>{formatNumber(row.war.battles)}</td>
                    <td class="num" class:col-hidden={warHiddenColumns.includes("losses")}>{formatNumber(row.war.losses)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </section>
    {:else if loading && items.length === 0}
      <div class="empty-panel"><p class="muted">{t("history.loadingList")}</p></div>
    {:else if items.length === 0}
      <div class="empty-panel">
        <h2>{t("history.empty.title")}</h2>
        <p class="muted">{t("history.empty.body")}</p>
      </div>
    {:else}
      <section class="panel">
        <div class="panel-head">
          <h3>{t("history.list.title")}</h3>
          <ColumnPicker
            columns={listColumnOptions}
            hidden={listHiddenColumns}
            ontoggle={(key) => toggleColumn("list", key)}
          />
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th class:col-hidden={listHiddenColumns.includes("gameDate")}>{t("history.list.gameDate")}</th>
                <th class:col-hidden={listHiddenColumns.includes("player")}>{t("history.list.player")}</th>
                <th class:col-hidden={listHiddenColumns.includes("saved")}>{t("history.list.saved")}</th>
                <th class="num" class:col-hidden={listHiddenColumns.includes("gdp")}>{t("history.list.gdp")}</th>
                <th class="num" class:col-hidden={listHiddenColumns.includes("gdpReal")}>{t("history.list.gdpReal")}</th>
                <th class="num" class:col-hidden={listHiddenColumns.includes("gdpDeflator")}>{t("history.list.gdpDeflator")}</th>
                <th class="num" class:col-hidden={listHiddenColumns.includes("population")}>{t("history.list.population")}</th>
                <th class:col-hidden={listHiddenColumns.includes("wars")}>{t("history.list.wars")}</th>
                <th class="num" class:col-hidden={listHiddenColumns.includes("countriesGoods")}>{t("history.list.countriesGoods")}</th>
                <th class:col-hidden={listHiddenColumns.includes("mods")}>{t("history.list.mods")}</th>
                <th class:col-hidden={listHiddenColumns.includes("actions")}>{t("history.list.actions")}</th>
              </tr>
            </thead>
            <tbody>
              {#each items as s (s.id)}
                <tr class:selected={s.id === toId || s.id === fromId}>
                  <td class:col-hidden={listHiddenColumns.includes("gameDate")}>
                    <strong>{s.gameDate || "—"}</strong>
                    <br />
                    <small class="muted">
                      {t("history.list.start", { date: s.startDate || "—" })}
                    </small>
                  </td>
                  <td class:col-hidden={listHiddenColumns.includes("player")}>
                    <span class="tag" title={s.playerName || s.player}>
                      <Flag tag={s.player} />
                      <span>{s.playerName || s.player}</span>
                      <small class="muted">{s.player}</small>
                    </span>
                  </td>
                  <td class:col-hidden={listHiddenColumns.includes("saved")}>
                    {formatSaved(s.savedAtMs)}
                    <br />
                    <small class="muted" title={s.sourcePath}>{baseName(s.sourcePath)}</small>
                  </td>
                  <td class="num" class:col-hidden={listHiddenColumns.includes("gdp")}>
                    {#if s.hasEconomy}
                      {formatMoney(s.totalGdp)}
                    {:else}
                      <span class="muted">{t("history.list.noEconomy")}</span>
                    {/if}
                  </td>
                  <td class="num" class:col-hidden={listHiddenColumns.includes("gdpReal")}>
                    {#if s.hasEconomy}
                      {formatMoney(s.totalGdpReal)}
                    {:else}
                      <span class="muted">—</span>
                    {/if}
                  </td>
                  <td class="num" class:col-hidden={listHiddenColumns.includes("gdpDeflator")}>
                    {#if s.hasEconomy}
                      {formatDeflator(s.gdpDeflator)}
                    {:else}
                      <span class="muted">—</span>
                    {/if}
                  </td>
                  <td class="num" class:col-hidden={listHiddenColumns.includes("population")}>
                    {#if s.hasEconomy}
                      {formatCompact(s.totalPopulation)}
                    {:else}
                      <span class="muted">—</span>
                    {/if}
                  </td>
                  <td class:col-hidden={listHiddenColumns.includes("wars")}>
                    {t("history.list.activeWars", { active: s.activeWars })}
                    <small class="muted">/ {s.wars}</small>
                    <br />
                    <small class="muted">
                      {t("history.list.battlesLosses", {
                        battles: formatNumber(s.battles),
                        losses: formatNumber(s.battleLosses),
                      })}
                    </small>
                  </td>
                  <td class="num" class:col-hidden={listHiddenColumns.includes("countriesGoods")}>
                    {s.countries}
                    <small class="muted"> / {s.products}</small>
                  </td>
                  <td class:col-hidden={listHiddenColumns.includes("mods")}>
                    {#if s.mods.length > 0}
                      {s.mods.join(", ")}
                    {:else if s.saveMod}
                      {s.saveMod} <small class="muted">{t("history.list.noFolder")}</small>
                    {:else}
                      <span class="muted">{t("history.list.base")}</span>
                    {/if}
                  </td>
                  <td class:col-hidden={listHiddenColumns.includes("actions")}>
                    <div class="row-actions">
                      <button
                        class="secondary"
                        onclick={() => void exportSnapshotJson(s)}
                        disabled={busyId === s.id}
                        title={t("history.list.exportTitle")}
                      >
                        JSON
                      </button>
                      <button
                        class="secondary danger"
                        onclick={() => void removeSnapshot(s)}
                        disabled={busyId === s.id}
                        title={t("history.list.deleteTitle")}
                      >
                        {t("history.list.delete")}
                      </button>
                    </div>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        <p class="muted small table-note">
          {t("history.list.note", {
            from: formatSaved(items.find((s) => s.id === fromId)?.savedAtMs ?? 0),
            to: formatSaved(items.find((s) => s.id === toId)?.savedAtMs ?? 0),
          })}
        </p>
      </section>
    {/if}
  {/if}
</div>

<style>
  .history {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
  .head-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
  .head-row h2 {
    margin: 0 0 0.15rem;
  }
  .small {
    font-size: 0.8rem;
    margin: 0;
  }
  .head-actions {
    display: flex;
    gap: 0.4rem;
  }
  .dir {
    font-size: 0.75rem;
    margin: 0;
    overflow-wrap: anywhere;
  }
  code {
    background: var(--panel-2);
    border-radius: 3px;
    padding: 0.05rem 0.25rem;
  }
  .banner {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.45rem 0.7rem;
    font-size: 0.82rem;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .banner.error {
    border-color: var(--danger);
    color: #ffb4a8;
  }
  .compare-bar {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.65rem 0.85rem;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  .compare-bar h3 {
    margin: 0;
    font-size: 0.9rem;
    color: var(--accent-2);
  }
  .compare-controls {
    display: flex;
    align-items: flex-end;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .compare-controls label {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    font-size: 0.75rem;
    flex: 1 1 230px;
    min-width: 190px;
  }
  .compare-controls select {
    width: 100%;
    font-size: 0.8rem;
  }
  .compare-controls button.icon {
    padding: 0.45rem 0.55rem;
    line-height: 1;
  }
  .panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.75rem 0.85rem;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
  }
  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    flex-wrap: wrap;
  }
  .panel-head h3 {
    margin: 0;
    font-size: 0.95rem;
  }
  .panel-head input[type="search"] {
    min-width: 190px;
    max-width: 300px;
    font-size: 0.8rem;
  }
  .cmp-head {
    flex-direction: row;
    align-items: flex-start;
    justify-content: space-between;
    flex-wrap: wrap;
  }
  .cmp-title {
    display: flex;
    align-items: flex-start;
    gap: 0.65rem;
    flex-wrap: wrap;
  }
  .cmp-title h2 {
    margin: 0 0 0.15rem;
    font-size: 1.15rem;
  }
  .cmp-exports {
    display: flex;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .cmp-exports button {
    font-size: 0.76rem;
    padding: 0.35rem 0.5rem;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(175px, 1fr));
    gap: 0.55rem;
  }
  .card {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.65rem 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    min-width: 0;
  }
  .card > span {
    font-size: 0.76rem;
  }
  .card strong {
    font-size: 1.02rem;
    font-variant-numeric: tabular-nums;
  }
  .card small {
    font-size: 0.76rem;
    font-variant-numeric: tabular-nums;
  }
  .pos {
    color: #7ec48a;
  }
  .neg {
    color: #e68578;
  }
  .warn {
    background: rgba(201, 162, 39, 0.12);
    border: 1px solid rgba(201, 162, 39, 0.4);
    border-radius: 6px;
    padding: 0.5rem 0.65rem;
    font-size: 0.82rem;
    margin: 0;
  }
  .badge.lineage {
    background: rgba(201, 162, 39, 0.18);
    color: #f0d780;
  }
  .table-wrap {
    overflow: auto;
    max-height: 430px;
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  .table-wrap table {
    font-size: 0.82rem;
  }
  .table-wrap th,
  .table-wrap td {
    padding: 0.35rem 0.5rem;
    vertical-align: top;
  }
  .table-wrap td small {
    font-size: 0.72rem;
  }
  .war-new {
    background: rgba(210, 106, 92, 0.25);
    color: #ffb4a8;
  }
  .war-ended {
    background: rgba(126, 196, 138, 0.18);
    color: #9dd6a6;
  }
  .war-ongoing {
    background: rgba(127, 179, 213, 0.18);
    color: #a8cfe8;
  }
  .more {
    align-self: flex-start;
  }
  .row-actions {
    display: flex;
    gap: 0.3rem;
  }
  .row-actions button {
    font-size: 0.76rem;
    padding: 0.3rem 0.45rem;
  }
  .table-note {
    margin: 0;
  }
  .empty-panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 1.4rem 1rem;
    text-align: center;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    align-items: center;
  }
  .empty-panel h2 {
    margin: 0;
  }
  .empty-panel p {
    margin: 0;
    max-width: 620px;
    font-size: 0.85rem;
  }
</style>

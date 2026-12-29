<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { invoke, isTauri } from "../lib/brief";
  import {
    formatCompact,
    formatMoney,
    formatPerCapita,
    formatPercent,
  } from "../lib/economy";
  import {
    exportEvolutionFile,
    exportFileName,
    formatBytes,
    pickExportPath,
    savePngDataUrl,
  } from "../lib/export";
  import { formatNumber } from "../lib/format";
  import { localeTag, popTypeLabel, t } from "../lib/i18n.svelte";
  import {
    persistViewPrefs,
    prefs,
    type RankMode,
  } from "../lib/prefs.svelte";
  import { settings } from "../lib/settings.svelte";
  import type {
    BreakdownSeries,
    EvolutionContext,
    ExportOption,
    FolderSaveCandidate,
    FolderSaveListing,
    FolderSaveOutcome,
    FolderScanReport,
    GameConfig,
    GdpSectorSeries,
    LineageCountryOption,
    LineageSetResult,
    LineageSnapshotView,
    LineageView,
    NumSeries,
  } from "../lib/types";
  import BreakdownSection from "./BreakdownSection.svelte";
  import EvolutionLineChart from "./EvolutionLineChart.svelte";
  import EcoBarChart from "./EcoBarChart.svelte";
  import Flag from "./Flag.svelte";
  import PieChart from "./PieChart.svelte";
  import ResetViewButton from "./ResetViewButton.svelte";

  let {
    refreshKey = 0,
    initialTag = "",
    initialTagKey = 0,
    onHistoryChanged,
  }: {
    refreshKey?: number;
    initialTag?: string;
    initialTagKey?: number;
    onHistoryChanged?: () => void;
  } = $props();

  const desktop = isTauri();

  const PALETTE = [
    "#c9a227",
    "#7fb3d5",
    "#e07a5f",
    "#81b29a",
    "#b084cc",
    "#f2cc8f",
    "#4cc9f0",
    "#f28482",
    "#90be6d",
    "#f8961e",
  ];

  type ChartHandle = { pngDataUrl: (title?: string) => string | null };
  type Tone = "pos" | "neg" | "muted";

  const formatMetric = (n: number) =>
    n.toLocaleString(localeTag(), { maximumFractionDigits: 2 });
  const formatRate = (n: number) => formatPercent(n * 100);
  const formatInt = (n: number) => Math.round(n).toLocaleString(localeTag());

  function finite(v: number | null | undefined): v is number {
    return v !== null && v !== undefined && Number.isFinite(v);
  }

  function nonNullStats(values: NumSeries): {
    first: number | null;
    last: number | null;
    count: number;
  } {
    let first: number | null = null;
    let last: number | null = null;
    let count = 0;
    for (const v of values) {
      if (finite(v)) {
        if (first === null) first = v;
        last = v;
        count++;
      }
    }
    return { first, last, count };
  }

  function cardDelta(
    values: NumSeries,
    deltaFormatter: (n: number) => string,
    withPct = true,
  ): { text: string; tone: Tone } {
    const { first, last, count } = nonNullStats(values);
    if (last === null) return { text: t("evolution.card.noData"), tone: "muted" };
    if (first === null || count < 2)
      return { text: t("evolution.card.firstData"), tone: "muted" };
    const delta = last - first;
    if (Math.abs(delta) < 1e-12) {
      return { text: t("evolution.card.noChange"), tone: "muted" };
    }
    const pct =
      withPct && first !== 0 ? (delta / Math.abs(first)) * 100 : null;
    const sign = delta > 0 ? "+" : "−";
    const pctText =
      pct !== null
        ? ` (${pct > 0 ? "+" : "−"}${formatPercent(Math.abs(pct))})`
        : "";
    return {
      text: t("evolution.card.sinceStart", {
        change: `${sign}${deltaFormatter(Math.abs(delta))}${pctText}`,
      }),
      tone: delta > 0 ? "pos" : "neg",
    };
  }

  let ctx = $state<EvolutionContext | null>(null);
  let loading = $state(false);
  let error = $state("");
  let notice = $state("");
  let evolutionRequest = 0;

  let selectedTag = $state(prefs.evolution.selectedTag);
  let appliedInitialTag = "";
  let appliedInitialTagKey = -1;
  let breakdown = $state<BreakdownSeries | null>(null);
  let breakdownLoading = $state(false);
  let breakdownError = $state("");
  let breakdownRequest = 0;

  let lineage = $state<LineageView | null>(null);
  let lineageLoading = $state(false);
  let lineageError = $state("");
  let lineageRequest = 0;
  let lineageBusy = $state("");
  let lineageNotice = $state("");
  let lineageOpen = $state(prefs.evolution.lineageOpen);
  let lineagePickOpen = $state<Record<string, boolean>>({});
  let lineagePickQuery = $state<Record<string, string>>({});
  let lineagePickTag = $state<Record<string, string>>({});

  let scanFolder = $state(prefs.evolution.scanFolder);
  let scanning = $state(false);
  let listing = $state(false);
  let scanError = $state("");
  let folderListing = $state<FolderSaveListing | null>(null);
  let selectedPaths = $state<Record<string, boolean>>({
    ...prefs.evolution.selectedPaths,
  });
  let saveQuery = $state(prefs.evolution.saveQuery);
  let scanReport = $state<FolderScanReport | null>(null);
  let scanLive = $state<FolderSaveOutcome[]>([]);

  interface CandidateDragState {
    pointerId: number;
    base: Record<string, boolean>;
    startIndex: number;
    startX: number;
    startY: number;
    moved: boolean;
  }
  let candidateAnchorPath = "";
  let candidateListEl: HTMLUListElement | undefined = $state();
  let candidateDrag: CandidateDragState | null = null;
  let suppressCandidateClick = false;

  let rankModes = $state<Record<string, RankMode>>({
    ...prefs.evolution.rankModes,
  });
  let rankCharts = $state<Record<string, ChartHandle | null>>({});
  let rankPngBusy = $state("");
  let rankPngMsg = $state("");
  let rankPngError = $state("");

  let exportOpen = $state(false);
  let exportBusy = $state("");
  let exportMessage = $state("");
  let exportError = $state("");

  let gdpChart = $state<ChartHandle | null>(null);
  let gdpRealChart = $state<ChartHandle | null>(null);
  let populationChart = $state<ChartHandle | null>(null);
  let armyChart = $state<ChartHandle | null>(null);
  let navyChart = $state<ChartHandle | null>(null);
  let pngBusy = $state("");
  let pngMessage = $state("");
  let pngError = $state("");

  const dates = $derived(ctx?.points.map((p) => p.gameDate) ?? []);
  const popTypeNames = $derived.by(() => {
    const out: Record<string, string> = {};
    for (const [key, value] of Object.entries(ctx?.popTypeNames ?? {})) {
      out[key] = popTypeLabel(key, value);
    }
    return out;
  });
  const latestDate = $derived(
    ctx && ctx.points.length > 0 ? ctx.points[ctx.points.length - 1].gameDate : "",
  );
  const latestPoint = $derived(
    ctx && ctx.points.length > 0 ? ctx.points[ctx.points.length - 1] : null,
  );
  const playerRawTag = $derived(latestPoint?.player ?? "");
  const playerTag = $derived(latestPoint?.playerEffective || latestPoint?.player || "");
  const playerCountry = $derived(
    ctx && playerTag
      ? (ctx.countries.find((c) => c.tag === playerTag) ??
          ctx.countries.find((c) => c.tag === playerRawTag) ??
          null)
      : null,
  );
  const lineageAnchor = $derived(selectedTag || playerTag || "");
  const activeLineageAnchor = $derived(lineage?.anchorTag ?? lineageAnchor);
  let countryQuery = $state(prefs.evolution.countryQuery);
  const filteredCountries = $derived.by(() => {
    const all = ctx?.countries ?? [];
    const q = countryQuery.trim().toLowerCase();
    return all.filter((c) => {
      if (playerTag && c.tag === playerTag) return false;
      if (selectedTag && c.tag === selectedTag) return true;
      if (!q) return true;
      const historical = [
        ...(c.aliases ?? []),
        ...(c.originalTags ?? []).filter((t): t is string => !!t && t !== c.tag),
      ].join(" ");
      return `${c.name} ${c.tag} ${historical}`.toLowerCase().includes(q);
    });
  });

  function previousTagsFor(country: { tag: string; originalTags?: Array<string | null> } | null): string[] {
    if (!country) return [];
    const seen = new Set<string>();
    for (const tag of country.originalTags ?? []) {
      if (tag && tag !== country.tag) seen.add(tag);
    }
    return [...seen];
  }

  function lineageCountryName(snapshot: LineageSnapshotView, tag: string): string {
    const found = snapshot.countries.find((c) => c.tag === tag);
    return found?.name?.trim() ? found.name : tag;
  }

  function lineagePickerCountries(snapshot: LineageSnapshotView): LineageCountryOption[] {
    const q = (lineagePickQuery[snapshot.snapshotId] ?? "").trim().toLowerCase();
    const anchor = lineage?.anchorTag ?? "";
    const aliases = lineage?.aliases ?? {};
    return snapshot.countries.filter((c) => {
      if (anchor && c.tag === anchor) return false;
      if (!q) return true;
      const historical = (aliases[c.tag] ?? []).join(" ");
      return `${c.tag} ${c.name} ${historical}`.toLowerCase().includes(q);
    });
  }

  function setLineagePickQuery(snapshotId: string, value: string) {
    lineagePickQuery = { ...lineagePickQuery, [snapshotId]: value };
  }

  function setLineagePickTag(snapshotId: string, value: string) {
    lineagePickTag = { ...lineagePickTag, [snapshotId]: value };
  }

  function toggleLineagePicker(snapshotId: string) {
    lineagePickOpen = {
      ...lineagePickOpen,
      [snapshotId]: !lineagePickOpen[snapshotId],
    };
  }
  const countrySearchEmpty = $derived(
    countryQuery.trim().length > 0 && filteredCountries.length === 0,
  );
  const legacyCount = $derived(
    ctx ? ctx.points.filter((p) => !p.hasEvolution).length : 0,
  );
  const selectedCountry = $derived(
    ctx && selectedTag
      ? (ctx.countries.find((c) => c.tag === selectedTag) ?? null)
      : null,
  );
  const scopeName = $derived(
    selectedCountry?.name || selectedTag || t("evolution.world"),
  );
  const scopeTitle = $derived(
    selectedTag ? `${scopeName} (${selectedTag})` : t("evolution.world"),
  );

  interface ScopeSeries {
    isWorld: boolean;
    gdp: NumSeries;
    gdpReal: NumSeries;
    gdpPerCapita: NumSeries;
    gdpRealPerCapita: NumSeries;
    gdpDeflator: NumSeries;
    gdpSectors: GdpSectorSeries;
    gdpShare: NumSeries | null;
    exports: NumSeries;
    imports: NumSeries;
    goldIncome: NumSeries;
    population: NumSeries;
    literacy: NumSeries;
    militancy: NumSeries;
    consciousness: NumSeries;
    armyBrigades: NumSeries;
    armyStrength: NumSeries;
    navyShips: NumSeries;
    navyStrength: NumSeries;
  }

  const scope = $derived.by((): ScopeSeries | null => {
    const c = ctx;
    if (!c) return null;
    if (!selectedTag) {
      const w = c.world;
      return {
        isWorld: true,
        gdp: w.gdp,
        gdpReal: w.gdpReal,
        gdpPerCapita: w.gdpPerCapita,
        gdpRealPerCapita: w.gdpRealPerCapita,
        gdpDeflator: w.gdpDeflator,
        gdpSectors: w.gdpSectors,
        gdpShare: null,
        exports: w.exports,
        imports: w.imports,
        goldIncome: w.goldIncome,
        population: w.population,
        literacy: w.literacy,
        militancy: w.militancy,
        consciousness: w.consciousness,
        armyBrigades: w.armyBrigades,
        armyStrength: w.armyStrength,
        navyShips: w.navyShips,
        navyStrength: w.navyStrength,
      };
    }
    const country = selectedCountry;
    if (!country) return null;
    return {
      isWorld: false,
      gdp: country.gdp,
      gdpReal: country.gdpReal,
      gdpPerCapita: country.gdpPerCapita,
      gdpRealPerCapita: country.gdpRealPerCapita,
      gdpDeflator: country.gdpDeflator,
      gdpSectors: country.gdpSectors,
      gdpShare: country.gdpShare,
      exports: country.exports,
      imports: country.imports,
      goldIncome: country.goldIncome,
      population: country.population,
      literacy: country.literacy,
      militancy: country.militancy,
      consciousness: country.consciousness,
      armyBrigades: country.armyBrigades,
      armyStrength: country.armyStrength,
      navyShips: country.navyShips,
      navyStrength: country.navyStrength,
    };
  });

  const cards = $derived.by(() => {
    const s = scope;
    if (!s) return [];
    const out: Array<{ label: string; value: string; sub: string; tone: Tone }> = [];
    const add = (
      label: string,
      values: NumSeries,
      valueFormatter: (n: number) => string,
      deltaFormatter: (n: number) => string,
      withPct = true,
    ) => {
      const stats = nonNullStats(values);
      const delta = cardDelta(values, deltaFormatter, withPct);
      out.push({
        label,
        value: stats.last === null ? "—" : valueFormatter(stats.last),
        sub: delta.text,
        tone: delta.tone,
      });
    };
    add(t("evolution.metric.gdpTotal"), s.gdp, formatMoney, formatCompact);
    add(
      t("evolution.metric.gdpTotalReal"),
      s.gdpReal,
      formatMoney,
      formatCompact,
    );
    add(
      t("evolution.metric.gdpDeflator"),
      s.gdpDeflator,
      formatMetric,
      formatMetric,
      false,
    );
    add(
      t("evolution.metric.gdpPerCapita"),
      s.gdpPerCapita,
      formatPerCapita,
      formatCompact,
    );
    add(
      t("evolution.metric.gdpRealPerCapita"),
      s.gdpRealPerCapita,
      formatPerCapita,
      formatCompact,
    );
    if (s.gdpShare) {
      add(
        t("evolution.metric.worldGdpShare"),
        s.gdpShare,
        formatPercent,
        formatPercent,
        false,
      );
    }
    add(
      t("evolution.metric.population"),
      s.population,
      formatCompact,
      formatCompact,
    );
    add(t("evolution.metric.exports"), s.exports, formatMoney, formatCompact);
    add(t("evolution.metric.imports"), s.imports, formatMoney, formatCompact);
    add(
      t("evolution.metric.goldIncome"),
      s.goldIncome,
      formatMoney,
      formatCompact,
    );
    add(t("evolution.metric.literacy"), s.literacy, formatRate, formatRate, false);
    add(t("evolution.metric.militancy"), s.militancy, formatMetric, formatMetric);
    add(
      t("evolution.metric.consciousness"),
      s.consciousness,
      formatMetric,
      formatMetric,
    );
    add(
      t("evolution.metric.armyBrigades"),
      s.armyBrigades,
      formatInt,
      formatInt,
    );
    add(
      t("evolution.metric.armyStrength"),
      s.armyStrength,
      formatCompact,
      formatCompact,
    );
    add(t("evolution.metric.warships"), s.navyShips, formatInt, formatInt);
    add(
      t("evolution.metric.navalStrength"),
      s.navyStrength,
      formatMetric,
      formatMetric,
    );
    return out;
  });

  const populationGrowth = $derived.by((): NumSeries => {
    const pop = scope?.population ?? [];
    return pop.map((value, index) => {
      if (!finite(value)) return null;
      for (let j = index - 1; j >= 0; j--) {
        const prev = pop[j];
        if (finite(prev)) {
          if (prev <= 0) return null;
          return ((value - prev) / prev) * 100;
        }
      }
      return null;
    });
  });

  const literacyPercent = $derived(
    (scope?.literacy ?? []).map((v) => (finite(v) ? v * 100 : null)),
  );

  const noEvolutionText = $derived(t("evolution.noEvolutionText"));

  const gdpSeries = $derived(
    scope
      ? [{ label: scopeName, color: PALETTE[0], values: scope.gdp }]
      : [],
  );
  const gdpRealSeries = $derived(
    scope
      ? [{ label: scopeName, color: PALETTE[3], values: scope.gdpReal }]
      : [],
  );
  const gdpDeflatorSeries = $derived(
    scope
      ? [{ label: t("evolution.metric.gdpDeflator"), color: PALETTE[4], values: scope.gdpDeflator }]
      : [],
  );
  const gdpSectorSeries = $derived(
    scope
      ? [
          {
            label: t("economy.sector.rgo"),
            color: PALETTE[0],
            values: scope.gdpSectors.rgo.nominal,
          },
          {
            label: t("economy.sector.factory"),
            color: PALETTE[2],
            values: scope.gdpSectors.factory.nominal,
          },
          {
            label: t("economy.sector.artisan"),
            color: PALETTE[1],
            values: scope.gdpSectors.artisan.nominal,
          },
        ]
      : [],
  );
  const gdpPerCapitaSeries = $derived(
    scope
      ? [{ label: scopeName, color: PALETTE[1], values: scope.gdpPerCapita }]
      : [],
  );
  const shareSeries = $derived(
    scope?.gdpShare
      ? [
          {
            label: t("evolution.metric.worldShareShort"),
            color: PALETTE[3],
            values: scope.gdpShare,
          },
        ]
      : [],
  );
  const tradeSeries = $derived(
    scope
      ? [
          {
            label: t("evolution.metric.exports"),
            color: PALETTE[1],
            values: scope.exports,
          },
          {
            label: t("evolution.metric.imports"),
            color: PALETTE[2],
            values: scope.imports,
          },
        ]
      : [],
  );
  const goldSeries = $derived(
    scope
      ? [
          {
            label: t("evolution.metric.goldIncome"),
            color: PALETTE[0],
            values: scope.goldIncome,
          },
        ]
      : [],
  );
  const populationSeries = $derived(
    scope
      ? [
          {
            label: t("evolution.metric.population"),
            color: PALETTE[0],
            values: scope.population,
          },
        ]
      : [],
  );
  const growthSeries = $derived([
    {
      label: t("evolution.metric.growth"),
      color: PALETTE[4],
      values: populationGrowth,
    },
  ]);
  const literacySeries = $derived([
    {
      label: t("evolution.metric.literacy"),
      color: PALETTE[3],
      values: literacyPercent,
    },
  ]);
  const societySeries = $derived(
    scope
      ? [
          {
            label: t("evolution.metric.militancy"),
            color: PALETTE[2],
            values: scope.militancy,
          },
          {
            label: t("evolution.metric.consciousness"),
            color: PALETTE[1],
            values: scope.consciousness,
          },
        ]
      : [],
  );
  const armyBrigadesSeries = $derived(
    scope
      ? [
          {
            label: t("evolution.metric.brigades"),
            color: PALETTE[0],
            values: scope.armyBrigades,
          },
        ]
      : [],
  );
  const armyStrengthSeries = $derived(
    scope
      ? [
          {
            label: t("evolution.metric.armyStrength"),
            color: PALETTE[2],
            values: scope.armyStrength,
          },
        ]
      : [],
  );
  const navyShipsSeries = $derived(
    scope
      ? [
          {
            label: t("evolution.metric.ships"),
            color: PALETTE[1],
            values: scope.navyShips,
          },
        ]
      : [],
  );
  const navyStrengthSeries = $derived(
    scope
      ? [
          {
            label: t("evolution.metric.navalStrength"),
            color: PALETTE[3],
            values: scope.navyStrength,
          },
        ]
      : [],
  );

  const breakdownPopTypes = $derived(breakdown?.popTypes ?? {});
  const breakdownCultures = $derived(breakdown?.cultures ?? {});
  const breakdownReligions = $derived(breakdown?.religions ?? {});
  const breakdownPopulation = $derived(breakdown?.population ?? []);

  interface RankRow {
    tag: string;
    name: string;
    value: number;
    valueText: string;
    secondary: string;
  }

  type RankMetric = "gdp" | "population" | "army" | "navy";

  function buildRanking(metric: RankMetric): RankRow[] {
    const c = ctx;
    if (!c || c.points.length === 0) return [];
    const index = c.points.length - 1;
    const rows: RankRow[] = [];
    const worldValue =
      metric === "gdp"
        ? (c.world.gdp[index] ?? 0)
        : metric === "population"
          ? (c.world.population[index] ?? 0)
          : 0;
    for (const country of c.countries) {
      const name = country.name || country.tag;
      if (metric === "gdp") {
        const value = country.gdp[index];
        if (!finite(value) || value <= 0) continue;
        const share = worldValue > 0 ? (value / worldValue) * 100 : null;
        rows.push({
          tag: country.tag,
          name,
          value,
          valueText: formatMoney(value),
          secondary:
            share !== null
              ? t("evolution.shareWorld", { share: formatPercent(share) })
              : "",
        });
      } else if (metric === "population") {
        const value = country.population[index];
        if (!finite(value) || value <= 0) continue;
        const share = worldValue > 0 ? (value / worldValue) * 100 : null;
        rows.push({
          tag: country.tag,
          name,
          value,
          valueText: t("evolution.peopleValue", { value: formatCompact(value) }),
          secondary:
            share !== null
              ? t("evolution.shareWorld", { share: formatPercent(share) })
              : "",
        });
      } else if (metric === "army") {
        const value = country.armyStrength[index];
        if (!finite(value) || value <= 0) continue;
        const brigades = country.armyBrigades[index];
        rows.push({
          tag: country.tag,
          name,
          value,
          valueText: t("evolution.menValue", { value: formatCompact(value) }),
          secondary: finite(brigades)
            ? t("evolution.brigadesValue", { n: formatInt(brigades) })
            : "",
        });
      } else {
        const value = country.navyStrength[index];
        if (!finite(value) || value <= 0) continue;
        const ships = country.navyShips[index];
        rows.push({
          tag: country.tag,
          name,
          value,
          valueText: t("evolution.strengthValue", {
            value: formatMetric(value),
          }),
          secondary: finite(ships)
            ? t("evolution.shipsValue", { n: formatInt(ships) })
            : "",
        });
      }
    }
    rows.sort(
      (a, b) => b.value - a.value || a.name.localeCompare(b.name, localeTag()),
    );
    return rows.slice(0, 12);
  }

  const gdpRanking = $derived(buildRanking("gdp"));
  const populationRanking = $derived(buildRanking("population"));
  const armyRanking = $derived(buildRanking("army"));
  const navyRanking = $derived(buildRanking("navy"));

  const rankings = $derived<RankingDef[]>([
    {
      key: "gdp",
      title: t("evolution.metric.gdp"),
      rows: gdpRanking,
      formatter: formatMoney,
    },
    {
      key: "population",
      title: t("evolution.metric.population"),
      rows: populationRanking,
      formatter: formatCompact,
    },
    {
      key: "army",
      title: t("evolution.metric.armyStrength"),
      rows: armyRanking,
      formatter: formatCompact,
    },
    {
      key: "navy",
      title: t("evolution.metric.navalStrength"),
      rows: navyRanking,
      formatter: formatCompact,
    },
  ]);

  interface RankingDef {
    key: RankMetric;
    title: string;
    rows: RankRow[];
    formatter: (n: number) => string;
  }

  function rankMode(key: RankMetric): "bars" | "pie" {
    return rankModes[key] ?? "bars";
  }

  function setRankMode(key: RankMetric, mode: "bars" | "pie") {
    rankModes = { ...rankModes, [key]: mode };
  }

  function resetView() {
    selectedTag = "";
    countryQuery = "";
    scanFolder = settings.watchFolder || "";
    saveQuery = "";
    selectedPaths = {};
    candidateAnchorPath = "";
    candidateDrag = null;
    lineageOpen = false;
    rankModes = {};
  }

  $effect(() => {
    prefs.evolution.selectedTag = selectedTag;
    prefs.evolution.countryQuery = countryQuery;
    prefs.evolution.scanFolder = scanFolder;
    prefs.evolution.saveQuery = saveQuery;
    const selected: Record<string, boolean> = {};
    for (const [path, enabled] of Object.entries(selectedPaths)) {
      if (enabled) selected[path] = true;
    }
    prefs.evolution.selectedPaths = selected;
    prefs.evolution.lineageOpen = lineageOpen;
    prefs.evolution.rankModes = { ...rankModes };
    persistViewPrefs();
  });

  function rankPieItems(
    metric: RankMetric,
    rows: RankRow[],
  ): Array<{ label: string; value: number; detail?: string; color?: string }> {
    const c = ctx;
    if (!c || c.points.length === 0) return [];
    const index = c.points.length - 1;
    let total = 0;
    let count = 0;
    for (const country of c.countries) {
      const value =
        metric === "gdp"
          ? country.gdp[index]
          : metric === "population"
            ? country.population[index]
            : metric === "army"
              ? country.armyStrength[index]
              : country.navyStrength[index];
      if (finite(value) && value > 0) {
        total += value;
        count++;
      }
    }
    const items = rows.map((row, i) => ({
      label: row.name,
      value: row.value,
      detail: row.tag,
      color: PALETTE[i % PALETTE.length],
    }));
    const shown = rows.reduce((sum, row) => sum + row.value, 0);
    const restCount = Math.max(0, count - rows.length);
    const restValue = total - shown;
    if (restCount > 0 && restValue > 0) {
      items.push({
        label: t("evolution.ranking.restOfWorld", { n: restCount }),
        value: restValue,
        detail: t("evolution.ranking.otherCountries"),
        color: "#6b7280",
      });
    }
    return items;
  }

  async function exportRankingPng(rank: RankingDef) {
    rankPngMsg = "";
    rankPngError = "";
    const handle = rankCharts[rank.key];
    const dataUrl = handle?.pngDataUrl(
      `${rank.title} · ${latestDate}`,
    );
    if (!dataUrl) {
      rankPngError = t("evolution.png.notReady");
      return;
    }
    rankPngBusy = rank.key;
    try {
      const path = await pickExportPath(
        exportFileName(`vic2-evolucion-ranking-${rank.key}`, latestDate || "timeline", "png"),
        "png",
        t("evolution.png.filter"),
      );
      if (!path) return;
      const result = await savePngDataUrl(dataUrl, path);
      rankPngMsg = t("evolution.png.done", { path: result.path });
    } catch (e) {
      rankPngError = String(e);
    } finally {
      rankPngBusy = "";
    }
  }

  function rankWidth(value: number, rows: RankRow[]): string {
    const max = rows[0]?.value ?? 0;
    if (!(value > 0) || !(max > 0)) return "0%";
    return `${Math.max(3, Math.min(100, (value / max) * 100))}%`;
  }

  const exportOptions = $derived.by((): ExportOption[] => {
    const scopeLabel = selectedTag
      ? ` (${selectedTag})`
      : t("evolution.export.scopeWorld");
    return [
      {
        kind: "evolution-json",
        label: t("evolution.export.fullJson"),
        ext: "json",
        filter: "JSON",
      },
      {
        kind: "evolution-world-csv",
        label: t("evolution.export.worldCsv"),
        ext: "csv",
        filter: "CSV",
      },
      {
        kind: "evolution-countries-csv",
        label: t("evolution.export.countriesCsv"),
        ext: "csv",
        filter: "CSV",
      },
      {
        kind: "evolution-cultures-csv",
        label: t("evolution.export.culturesCsv", { scope: scopeLabel }),
        ext: "csv",
        filter: "CSV",
      },
      {
        kind: "evolution-religions-csv",
        label: t("evolution.export.religionsCsv", { scope: scopeLabel }),
        ext: "csv",
        filter: "CSV",
      },
      {
        kind: "evolution-pop-types-csv",
        label: t("evolution.export.popTypesCsv", { scope: scopeLabel }),
        ext: "csv",
        filter: "CSV",
      },
    ];
  });

  const scanOutcomes = $derived(scanReport ? scanReport.snapshots : scanLive);

  const candidates = $derived(folderListing?.saves ?? []);
  const eligibleCandidates = $derived(candidates.filter((c) => !c.error));
  const recordedCount = $derived(candidates.filter((c) => c.recorded).length);
  const selectedCandidates = $derived(
    candidates.filter((c) => !c.error && selectedPaths[c.path] === true),
  );
  const selectedCount = $derived(selectedCandidates.length);
  const filteredCandidates = $derived.by(() => {
    const q = saveQuery.trim().toLowerCase();
    if (!q) return candidates;
    return candidates.filter((c) =>
      [
        c.fileName,
        c.gameDate,
        c.player,
        c.playerName,
        c.saveMod ?? "",
        c.mods.join(" "),
        c.error ?? "",
      ]
        .join(" ")
        .toLowerCase()
        .includes(q),
    );
  });

  const selectionWarning = $derived.by(() => {
    if (selectedCandidates.length < 2) return "";
    const players = [...new Set(selectedCandidates.map((c) => c.player || "?"))];
    const campaigns = [...new Set(selectedCandidates.map((c) => c.saveMod ?? ""))];
    const parts: string[] = [];
    if (players.length > 1) {
      parts.push(
        t("evolution.select.differentPlayers", { list: players.join(", ") }),
      );
    }
    if (campaigns.length > 1) {
      parts.push(
        t("evolution.select.differentMods", {
          list: campaigns.map((m) => m || "vanilla").join(", "),
        }),
      );
    }
    return parts.length > 0
      ? t("evolution.select.warning", {
          parts: parts.join(t("evolution.select.and")),
        })
      : "";
  });

  function toggleCandidate(path: string) {
    selectedPaths = { ...selectedPaths, [path]: !selectedPaths[path] };
  }

  function selectCandidates(filter: (c: FolderSaveCandidate) => boolean) {
    const next: Record<string, boolean> = {};
    for (const c of eligibleCandidates) {
      if (filter(c)) next[c.path] = true;
    }
    selectedPaths = next;
    candidateAnchorPath = "";
    candidateDrag = null;
  }

  function applyCandidateRange(fromIndex: number, toIndex: number, base: Record<string, boolean>) {
    const from = Math.min(fromIndex, toIndex);
    const to = Math.max(fromIndex, toIndex);
    const next = { ...base };
    for (let i = from; i <= to; i++) {
      const candidate = filteredCandidates[i];
      if (candidate && !candidate.error) next[candidate.path] = true;
    }
    selectedPaths = next;
  }

  function selectCandidate(candidate: FolderSaveCandidate, index: number, shiftKey: boolean) {
    if (shiftKey && candidateAnchorPath) {
      const anchorIndex = filteredCandidates.findIndex((c) => c.path === candidateAnchorPath);
      if (anchorIndex >= 0) {
        applyCandidateRange(anchorIndex, index, selectedPaths);
        return;
      }
    }
    toggleCandidate(candidate.path);
    candidateAnchorPath = candidate.path;
  }

  function handleCandidateClick(
    event: MouseEvent,
    candidate: FolderSaveCandidate,
    index: number,
  ) {
    if (suppressCandidateClick) {
      suppressCandidateClick = false;
      event.preventDefault();
      return;
    }
    if (scanning || candidate.error) return;
    // Se gestiona aquí para que el checkbox solo refleje selectedPaths y no
    // alterne dos veces al hacer Shift+clic o arrastrar.
    event.preventDefault();
    selectCandidate(candidate, index, event.shiftKey);
  }

  function handleCandidateKeyDown(
    event: KeyboardEvent,
    candidate: FolderSaveCandidate,
    index: number,
  ) {
    if (event.target !== event.currentTarget) return;
    if (event.key !== " " && event.key !== "Enter") return;
    if (scanning || candidate.error) return;
    event.preventDefault();
    selectCandidate(candidate, index, event.shiftKey);
  }

  function handleCandidatePointerDown(
    event: PointerEvent,
    candidate: FolderSaveCandidate,
    index: number,
  ) {
    if (event.button !== 0 || event.pointerType === "touch") return;
    if (scanning || candidate.error) return;
    candidateDrag = {
      pointerId: event.pointerId,
      base: { ...selectedPaths },
      startIndex: index,
      startX: event.clientX,
      startY: event.clientY,
      moved: false,
    };
  }

  function handleCandidatePointerMove(event: PointerEvent) {
    const drag = candidateDrag;
    if (!drag || event.pointerId !== drag.pointerId) return;
    if (!drag.moved) {
      if (Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY) < 4) return;
      drag.moved = true;
    }
    event.preventDefault();
    const list = candidateListEl;
    if (list) {
      const rect = list.getBoundingClientRect();
      if (event.clientY < rect.top + 22) list.scrollTop -= 16;
      else if (event.clientY > rect.bottom - 22) list.scrollTop += 16;
    }
    const hit = document.elementFromPoint(event.clientX, event.clientY);
    const row = hit?.closest<HTMLElement>("[data-candidate-index]");
    if (!row) return;
    const index = Number(row.dataset.candidateIndex);
    if (!Number.isInteger(index) || index < 0 || index >= filteredCandidates.length) return;
    applyCandidateRange(drag.startIndex, index, drag.base);
  }

  function handleCandidatePointerUp(event: PointerEvent) {
    const drag = candidateDrag;
    if (!drag || event.pointerId !== drag.pointerId) return;
    candidateDrag = null;
    if (!drag.moved) return;
    suppressCandidateClick = true;
    const startPath = filteredCandidates[drag.startIndex]?.path;
    if (startPath) candidateAnchorPath = startPath;
    window.setTimeout(() => {
      suppressCandidateClick = false;
    }, 0);
  }

  const configSummary = $derived.by(() => {
    const game = settings.gameDir.trim();
    const mods = settings.modPaths
      .map((p) => p.trim())
      .filter(Boolean)
      .map((p) => p.split(/[\\/]/).pop() || p);
    const gameText = game
      ? game.split(/[\\/]/).pop() || game
      : t("evolution.config.automatic");
    const modText = mods.length > 0 ? mods.join(", ") : t("evolution.config.none");
    return t("evolution.config.summary", { game: gameText, mods: modText });
  });

  function statusLabel(status: string): string {
    switch (status) {
      case "created":
        return t("evolution.status.created");
      case "updated":
        return t("evolution.status.updated");
      case "unchanged":
        return t("evolution.status.unchanged");
      case "error":
        return t("evolution.status.error");
      default:
        return status;
    }
  }

  async function loadEvolution() {
    if (!desktop) return;
    const req = ++evolutionRequest;
    loading = true;
    error = "";
    try {
      const result = await invoke<EvolutionContext>("evolution_get");
      if (req !== evolutionRequest) return;
      ctx = result;
      if (
        selectedTag &&
        !result.countries.some((c) => c.tag === selectedTag)
      ) {
        selectedTag = "";
      }
    } catch (e) {
      if (req === evolutionRequest) error = String(e);
    } finally {
      if (req === evolutionRequest) loading = false;
    }
  }

  async function loadBreakdown(tag: string, context: EvolutionContext | null) {
    const req = ++breakdownRequest;
    breakdownError = "";
    if (!context) {
      breakdown = null;
      breakdownLoading = false;
      return;
    }
    if (!tag) {
      breakdown = {
        tag: "WORLD",
        name: t("evolution.world"),
        population: context.world.population,
        popTypes: context.world.populationByType,
        cultures: context.world.cultures,
        religions: context.world.religions,
      };
      breakdownLoading = false;
      return;
    }
    breakdown = null;
    breakdownLoading = true;
    try {
      const result = await invoke<BreakdownSeries>("evolution_breakdown", { tag });
      if (req === breakdownRequest) breakdown = result;
    } catch (e) {
      if (req === breakdownRequest) {
        breakdownError = String(e);
        breakdown = null;
      }
    } finally {
      if (req === breakdownRequest) breakdownLoading = false;
    }
  }

  async function loadLineage(anchorOverride?: string) {
    if (!desktop) return;
    const anchor = (anchorOverride ?? (selectedTag || playerTag || "")).trim();
    const req = ++lineageRequest;
    lineageLoading = true;
    lineageError = "";
    try {
      const result = await invoke<LineageView>("lineage_get", {
        anchorTag: anchor || null,
      });
      if (req !== lineageRequest) return;
      lineage = result;
    } catch (e) {
      if (req === lineageRequest) {
        lineageError = String(e);
        lineage = null;
      }
    } finally {
      if (req === lineageRequest) lineageLoading = false;
    }
  }

  async function setLineagePredecessor(
    anchorTag: string,
    snapshotId: string,
    predecessorTag: string | null,
  ) {
    if (!desktop || lineageBusy) return;
    lineageBusy = snapshotId;
    lineageError = "";
    lineageNotice = "";
    try {
      const result = await invoke<LineageSetResult>("lineage_set", {
        anchorTag,
        snapshotId,
        predecessorTag,
      });
      lineage = result.view;
      lineagePickOpen = { ...lineagePickOpen, [snapshotId]: false };
      lineagePickQuery = { ...lineagePickQuery, [snapshotId]: "" };
      lineagePickTag = { ...lineagePickTag, [snapshotId]: "" };
      const snap = result.view.snapshots.find((s) => s.snapshotId === snapshotId);
      const date = snap?.gameDate ?? t("evolution.lineage.theSave");
      lineageNotice = predecessorTag
        ? `${t("evolution.lineage.assigned", { tag: predecessorTag, date })}${
            result.applied > 0
              ? t("evolution.lineage.appliedMore", { n: result.applied })
              : ""
          }`
        : t("evolution.lineage.removed", { date });
      if (onHistoryChanged) onHistoryChanged();
      else await loadEvolution();
    } catch (e) {
      lineageError = String(e);
    } finally {
      lineageBusy = "";
    }
  }

  async function clearLineage(anchorTag: string) {
    if (!desktop || lineageBusy) return;
    if (!window.confirm(t("evolution.lineage.clearConfirm", { tag: anchorTag })))
      return;
    lineageBusy = "all";
    lineageError = "";
    lineageNotice = "";
    try {
      const result = await invoke<LineageView>("lineage_clear", { anchorTag });
      lineage = result;
      lineageNotice = t("evolution.lineage.cleared", { tag: anchorTag });
      if (onHistoryChanged) onHistoryChanged();
      else await loadEvolution();
    } catch (e) {
      lineageError = String(e);
    } finally {
      lineageBusy = "";
    }
  }

  function currentConfig(): GameConfig {
    return {
      gameDir: settings.gameDir.trim(),
      modPaths: settings.modPaths.map((p) => p.trim()).filter(Boolean),
    };
  }

  async function pickScanFolder() {
    if (!isTauri()) return;
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({
        directory: true,
        multiple: false,
        title: t("evolution.scan.pickFolderTitle"),
      });
      if (typeof picked === "string" && picked.trim()) {
        scanFolder = picked;
        await loadFolderSaves();
      }
    } catch {
      // Dialog cancelled or unavailable.
    }
  }

  async function loadFolderSaves() {
    if (!isTauri()) {
      scanError = t("evolution.scan.desktopOnly");
      return;
    }
    const folder = scanFolder.trim();
    if (!folder) {
      scanError = t("evolution.scan.chooseFolder");
      return;
    }
    scanError = "";
    notice = "";
    scanReport = null;
    scanLive = [];
    listing = true;
    try {
      const result = await invoke<FolderSaveListing>("list_folder_saves", {
        folder,
        config: currentConfig(),
      });
      folderListing = result;
      scanFolder = result.folder || folder;
      const available = new Set(
        result.saves.filter((c) => !c.error).map((c) => c.path),
      );
      const nextSelection: Record<string, boolean> = {};
      for (const [path, enabled] of Object.entries(selectedPaths)) {
        if (enabled && available.has(path)) nextSelection[path] = true;
      }
      selectedPaths = nextSelection;
      candidateAnchorPath = "";
      candidateDrag = null;
      suppressCandidateClick = false;
    } catch (e) {
      folderListing = null;
      selectedPaths = {};
      candidateAnchorPath = "";
      candidateDrag = null;
      suppressCandidateClick = false;
      scanError = String(e);
    } finally {
      listing = false;
    }
  }

  async function analyzeSelectedSaves() {
    if (!isTauri()) {
      scanError = t("evolution.scan.desktopOnly");
      return;
    }
    const paths = selectedCandidates.map((c) => c.path);
    if (paths.length === 0) {
      scanError = t("evolution.scan.selectAtLeastOne");
      return;
    }
    scanError = "";
    notice = "";
    scanReport = null;
    scanLive = [];
    scanning = true;
    try {
      const config = currentConfig();
      const report = await invoke<FolderScanReport>("scan_save_files", {
        paths,
        config,
      });
      scanReport = report;
      notice = t("evolution.scan.completed", {
        files: report.files,
        created: report.created,
        updated: report.updated,
        unchanged: report.unchanged,
        failed: report.failed,
      });
      // Refresh the listing so "en historial" badges reflect the new snapshots,
      // keeping the user's selection and the per-file result visible.
      try {
        const refreshed = await invoke<FolderSaveListing>("list_folder_saves", {
          folder: scanFolder.trim(),
          config,
        });
        folderListing = refreshed;
      } catch {
        // The scan result is still valid even if the refresh fails.
      }
      if (onHistoryChanged) onHistoryChanged();
      else await loadEvolution();
    } catch (e) {
      scanError = String(e);
    } finally {
      scanning = false;
    }
  }

  async function runExport(option: ExportOption) {
    exportOpen = false;
    exportMessage = "";
    exportError = "";
    if (!isTauri() || !ctx) return;
    exportBusy = option.kind;
    try {
      const tag = selectedTag || null;
      const breakdownKind =
        option.kind === "evolution-cultures-csv" ||
        option.kind === "evolution-religions-csv" ||
        option.kind === "evolution-pop-types-csv";
      const suffix = breakdownKind && tag ? `-${tag}` : "";
      const name = exportFileName(
        `vic2-evolucion-${option.kind}${suffix}`,
        latestDate || "timeline",
        option.ext,
      );
      const path = await pickExportPath(name, option.ext, option.filter);
      if (!path) return;
      const result = await exportEvolutionFile(option.kind, tag, path);
      exportMessage = t("export.done", {
        path: result.path,
        size: formatBytes(result.bytes),
      });
    } catch (e) {
      exportError = String(e);
    } finally {
      exportBusy = "";
    }
  }

  async function exportChartPng(
    key: string,
    chart: ChartHandle | null,
    title: string,
    prefix: string,
  ) {
    pngMessage = "";
    pngError = "";
    const dataUrl = chart?.pngDataUrl(title);
    if (!dataUrl) {
      pngError = t("evolution.png.notReady");
      return;
    }
    pngBusy = key;
    try {
      const path = await pickExportPath(
        exportFileName(prefix, latestDate || "timeline", "png"),
        "png",
        t("evolution.png.filter"),
      );
      if (!path) return;
      const result = await savePngDataUrl(dataUrl, path);
      pngMessage = t("evolution.png.done", { path: result.path });
    } catch (e) {
      pngError = String(e);
    } finally {
      pngBusy = "";
    }
  }

  onMount(() => {
    if (!scanFolder && settings.watchFolder) scanFolder = settings.watchFolder;
    let active = true;
    let unlisten: UnlistenFn | null = null;
    if (isTauri()) {
      void (async () => {
        try {
          const off = await listen<FolderSaveOutcome>(
            "evolution-scan-progress",
            (event) => {
              if (!scanning) return;
              scanLive = [...scanLive, event.payload];
            },
          );
          if (active) unlisten = off;
          else off();
        } catch {
          // Progress events are only available in the Tauri shell.
        }
      })();
    }
    return () => {
      active = false;
      unlisten?.();
      unlisten = null;
    };
  });

  $effect(() => {
    void refreshKey;
    untrack(() => {
      void loadEvolution();
      void loadLineage();
    });
  });

  // Country opened from the country profile: select it once the evolution
  // context is ready. `initialTagKey` allows re-requesting the same tag (for
  // example after changing it inside the Evolution tab).
  $effect(() => {
    const requested = initialTag.trim();
    const key = initialTagKey;
    const c = ctx;
    if (!c || !requested) return;
    if (requested === appliedInitialTag && key === appliedInitialTagKey) return;
    appliedInitialTag = requested;
    appliedInitialTagKey = key;
    if (c.countries.some((country) => country.tag === requested)) {
      selectedTag = requested;
      countryQuery = "";
    }
  });

  $effect(() => {
    const anchor = lineageAnchor;
    untrack(() => {
      void loadLineage(anchor);
    });
  });

  $effect(() => {
    const c = ctx;
    const tag = selectedTag;
    untrack(() => {
      void loadBreakdown(tag, c);
    });
  });
</script>

<svelte:window
  onpointermove={handleCandidatePointerMove}
  onpointerup={handleCandidatePointerUp}
  onpointercancel={handleCandidatePointerUp}
/>

<div class="evolution">
  <div class="head-row">
    <div>
      <h2>{t("evolution.title")}</h2>
      <p class="muted small">{t("evolution.intro")}</p>
    </div>
    <div class="head-actions">
      <ResetViewButton onreset={resetView} />
      <button
        class="secondary"
        onclick={() => void loadEvolution()}
        disabled={loading || !desktop}
      >
        {loading ? t("evolution.loading") : t("evolution.refresh")}
      </button>
    </div>
  </div>

  {#if !desktop}
    <div class="empty-panel panel">
      <p class="muted">{t("evolution.desktopOnly")}</p>
    </div>
  {:else}
    <section class="panel scan-panel">
      <div class="panel-head">
        <h3>{t("evolution.scan.title")}</h3>
        <span class="muted small">{t("evolution.scan.subtitle")}</span>
      </div>
      <p class="muted small">
        {t("evolution.scan.descriptionBefore")}<code>.v2</code>{t("evolution.scan.descriptionMiddle")}<strong>{t("evolution.scan.shiftClick")}</strong>{t("evolution.scan.descriptionAfter")}
      </p>
      <div class="scan-row">
        <input
          type="search"
          placeholder="C:\...\Documents\Paradox Interactive\Victoria II\save games"
          bind:value={scanFolder}
          disabled={scanning || listing}
          aria-label={t("evolution.scan.folderAria")}
          onkeydown={(e) => {
            if (e.key === "Enter") void loadFolderSaves();
          }}
        />
        <button
          class="secondary"
          onclick={() => void pickScanFolder()}
          disabled={scanning || listing}
          title={t("evolution.scan.pickFolder")}
        >
          …
        </button>
        <button
          class="secondary"
          onclick={() => void loadFolderSaves()}
          disabled={scanning || listing || !scanFolder.trim()}
        >
          {listing ? t("evolution.scan.listing") : t("evolution.scan.listSaves")}
        </button>
        <button
          class="primary"
          onclick={() => void analyzeSelectedSaves()}
          disabled={scanning || listing || selectedCount === 0}
        >
          {scanning
            ? t("evolution.scan.analysing")
            : t("evolution.scan.analyseSelected", { n: selectedCount })}
        </button>
      </div>
      <p class="muted small config-note">{configSummary}</p>
      {#if scanError}
        <p class="banner error">{scanError}</p>
      {/if}
      {#if listing}
        <p class="scan-progress">
          <span class="dot"></span> {t("evolution.scan.readingHeaders")}
        </p>
      {/if}
      {#if folderListing}
        <div class="candidate-box">
          <div class="candidate-summary">
            <span class="muted small">
              {t("evolution.scan.candidatesSummary", {
                files: folderListing.files,
                readable: eligibleCandidates.length,
                recorded: recordedCount,
                selected: selectedCount,
              })}
            </span>
            <div class="candidate-actions">
              <button
                class="secondary tiny"
                onclick={() => selectCandidates(() => true)}
                disabled={scanning || eligibleCandidates.length === 0}
              >
                {t("evolution.scan.selectAll")}
              </button>
              <button
                class="secondary tiny"
                onclick={() => selectCandidates((c) => !c.recorded)}
                disabled={scanning || eligibleCandidates.length === 0}
                title={t("evolution.scan.onlyPendingTitle")}
              >
                {t("evolution.scan.onlyPending")}
              </button>
              <button
                class="secondary tiny"
                onclick={() => selectCandidates(() => false)}
                disabled={scanning || selectedCount === 0}
              >
                {t("evolution.scan.selectNone")}
              </button>
              <input
                type="search"
                class="candidate-filter"
                placeholder={t("evolution.scan.filterPlaceholder")}
                bind:value={saveQuery}
                aria-label={t("evolution.scan.filterAria")}
              />
            </div>
          </div>
          {#if selectionWarning}
            <p class="banner warn small-banner">{selectionWarning}</p>
          {/if}
          <ul
            class="candidate-list"
            bind:this={candidateListEl}
            role="listbox"
            aria-multiselectable="true"
            aria-label={t("evolution.scan.listAria")}
          >
            {#each filteredCandidates as c, index (c.path)}
              <li
                class="candidate"
                class:selected={selectedPaths[c.path] === true}
                class:error={!!c.error}
                class:recorded={c.recorded}
                role="option"
                aria-selected={selectedPaths[c.path] === true}
                tabindex={scanning || c.error ? -1 : 0}
                data-candidate-index={index}
                onclick={(event) => handleCandidateClick(event, c, index)}
                onkeydown={(event) => handleCandidateKeyDown(event, c, index)}
                onpointerdown={(event) => handleCandidatePointerDown(event, c, index)}
              >
                <span
                  class="candidate-check"
                  title={c.error ?? c.path}
                >
                  <input
                    type="checkbox"
                    checked={selectedPaths[c.path] === true}
                    disabled={scanning || !!c.error}
                    aria-label={t("evolution.scan.includeFile", { file: c.fileName })}
                  />
                  <span class="file">{c.fileName}</span>
                </span>
                <span class="cand-date">{c.gameDate || t("evolution.noDate")}</span>
                {#if c.player || c.playerName}
                  <span
                    class="cand-player"
                    title={t("evolution.scan.playedCountry", { tag: c.player })}
                  >
                    {#if c.player}
                      <Flag tag={c.player} width={16} />
                    {/if}
                    <span>{c.playerName || c.player}</span>
                    {#if c.player && c.playerName}
                      <span class="muted">({c.player})</span>
                    {/if}
                  </span>
                {/if}
                {#if c.recorded}
                  <span class="badge recorded">{t("evolution.scan.inHistory")}</span>
                {:else if !c.error}
                  <span class="badge pending">{t("evolution.scan.pending")}</span>
                {/if}
                {#if c.mods.length > 0}
                  <span class="cand-meta muted" title={c.mods.join(", ")}>
                    {t("evolution.scan.modsInline", { list: c.mods.join(", ") })}
                  </span>
                {/if}
                {#if c.saveMod}
                  <span class="cand-meta muted">
                    {t("evolution.scan.campaignInline", { mod: c.saveMod })}
                  </span>
                {/if}
                {#if c.startDate}
                  <span class="cand-meta muted">
                    {t("evolution.scan.startInline", { date: c.startDate })}
                  </span>
                {/if}
                {#if c.error}
                  <span class="candidate-error">{c.error}</span>
                {/if}
              </li>
            {:else}
              <li class="candidate muted small">
                {saveQuery.trim()
                  ? t("evolution.scan.noMatch")
                  : t("evolution.scan.noFiles")}
              </li>
            {/each}
          </ul>
        </div>
      {/if}
      {#if scanning && scanOutcomes.length === 0}
        <p class="scan-progress">
          <span class="dot"></span> {t("evolution.scan.analysingSelected")}
        </p>
      {/if}
      {#if scanOutcomes.length > 0}
        <div class="scan-results">
          {#if scanning}
            <p class="scan-progress">
              <span class="dot"></span>
              {t("evolution.scan.processedFiles", { n: scanOutcomes.length })}
            </p>
          {:else if scanReport}
            <p class="muted small">
              {t("evolution.scan.summary", {
                files: scanReport.files,
                created: scanReport.created,
                updated: scanReport.updated,
                unchanged: scanReport.unchanged,
                failed: scanReport.failed,
              })}
            </p>
          {/if}
          <ul class="outcome-list">
            {#each scanOutcomes as outcome (outcome.path)}
              <li class="outcome" class:error={outcome.status === "error"}>
                <span class={`status ${outcome.status}`}>{statusLabel(outcome.status)}</span>
                <span class="file" title={outcome.path}>{outcome.fileName}</span>
                {#if outcome.gameDate}
                  <span class="muted">{outcome.gameDate}</span>
                {/if}
                {#if outcome.playerName}
                  <span class="muted">{outcome.playerName}</span>
                {/if}
                {#if outcome.error}
                  <span class="outcome-error">{outcome.error}</span>
                {/if}
              </li>
            {/each}
          </ul>
        </div>
      {/if}
    </section>

    {#if notice}
      <p class="banner">{notice}</p>
    {/if}
    {#if error}
      <p class="banner error">{error}</p>
    {/if}

    {#if loading && !ctx}
      <div class="empty-panel panel">
        <p class="muted">{t("evolution.loadingEvolution")}</p>
      </div>
    {:else if ctx && ctx.points.length === 0}
      <div class="empty-panel panel">
        <h3>{t("evolution.empty.title")}</h3>
        <p class="muted small">{t("evolution.empty.body")}</p>
        {#if ctx.skippedSnapshots > 0}
          <p class="muted small">
            {t("evolution.empty.skipped", { n: ctx.skippedSnapshots })}
          </p>
        {/if}
      </div>
    {:else if ctx}
      <section class="panel selector-panel">
        <div class="selector-row">
          <div class="scope-select">
            <span class="muted small">{t("evolution.scope.label")}</span>
            <div class="scope-inputs">
              <input
                type="search"
                class="country-search"
                placeholder={t("evolution.scope.searchPlaceholder")}
                bind:value={countryQuery}
                aria-label={t("evolution.scope.searchAria")}
              />
              <select bind:value={selectedTag} aria-label={t("evolution.scope.selectAria")}>
                <option value="">{t("evolution.scope.worldOption")}</option>
                {#if playerCountry}
                  <option value={playerCountry.tag}>
                    {playerCountry.name || playerCountry.tag} ({playerCountry.tag}){previousTagsFor(
                      playerCountry,
                    ).length
                      ? ` · ${t("evolution.scope.beforeBadge", {
                          tags: previousTagsFor(playerCountry).join(", "),
                        })}`
                      : ""}{t("evolution.scope.playerCountrySuffix")}
                  </option>
                {/if}
                {#each filteredCountries as c (c.tag)}
                  <option value={c.tag}>
                    {c.name || c.tag} ({c.tag}){previousTagsFor(c).length
                      ? ` · ${t("evolution.scope.beforeBadge", {
                          tags: previousTagsFor(c).join(", "),
                        })}`
                      : ""}
                  </option>
                {/each}
              </select>
            </div>
            {#if countrySearchEmpty}
              <span class="muted small search-hint">
                {t("evolution.scope.searchEmpty")}
              </span>
            {/if}
          </div>
          {#if selectedTag}
            <span class="selected-country">
              <Flag tag={selectedTag} width={26} />
              <strong>{scopeName}</strong>
              <span class="muted small">{selectedTag}</span>
              {#if previousTagsFor(selectedCountry).length > 0}
                <span class="badge lineage-badge">
                  {t("evolution.scope.beforeBadge", {
                    tags: previousTagsFor(selectedCountry).join(", "),
                  })}
                </span>
              {/if}
            </span>
          {:else}
            <span class="selected-country">
              <strong>{t("evolution.world")}</strong>
              <span class="muted small">{t("evolution.scope.allCountries")}</span>
            </span>
          {/if}
          <div class="export-menu">
            <button
              class="secondary"
              onclick={() => (exportOpen = !exportOpen)}
              disabled={exportBusy !== ""}
              aria-haspopup="menu"
              aria-expanded={exportOpen}
              title={t("evolution.export.title")}
            >
              {exportBusy ? t("export.exporting") : t("export.button")}
            </button>
            {#if exportOpen}
              <div class="menu" role="menu">
                {#each exportOptions as option (option.kind)}
                  <button role="menuitem" onclick={() => void runExport(option)}>
                    {option.label}
                    <small class="muted">.{option.ext}</small>
                  </button>
                {/each}
              </div>
            {/if}
          </div>
        </div>
        <p class="muted small meta">
          {t("evolution.meta.dates", {
            n: ctx.points.length,
            from: ctx.points[0].gameDate,
            to: ctx.points[ctx.points.length - 1].gameDate,
          })} · {t("evolution.meta.countriesWithData", { n: ctx.countries.length })}
          {#if latestPoint}
            · {t("evolution.meta.lastSnapshot", {
              name: latestPoint.playerName || latestPoint.player,
              tag: latestPoint.playerEffective || latestPoint.player,
            })}{latestPoint.mods.length > 0
              ? ` · ${t("evolution.meta.mods", { mods: latestPoint.mods.join(", ") })}`
              : ""}
          {/if}
        </p>
        {#if exportError}
          <p class="banner error">{exportError}</p>
        {:else if exportMessage}
          <p class="banner small-banner">{exportMessage}</p>
        {/if}
        {#if ctx.skippedSnapshots > 0 || ctx.mergedDuplicates > 0}
          <p class="muted small">
            {#if ctx.skippedSnapshots > 0}
              {t("evolution.meta.skipped", { n: ctx.skippedSnapshots })}
            {/if}
            {#if ctx.mergedDuplicates > 0}
              {t("evolution.meta.merged", { n: ctx.mergedDuplicates })}
            {/if}
          </p>
        {/if}
      </section>

      {#if lineage || lineageError || lineageLoading}
        <section class="panel lineage-panel">
          <div class="panel-head lineage-head">
            <button
              type="button"
              class="lineage-toggle"
              onclick={() => (lineageOpen = !lineageOpen)}
              aria-expanded={lineageOpen}
              aria-controls="lineage-panel-body"
              title={lineageOpen
                ? t("evolution.lineage.collapse")
                : t("evolution.lineage.expand")}
            >
              <span class="caret" aria-hidden="true">{lineageOpen ? "▾" : "▸"}</span>
              <span>{t("evolution.lineage.title")}</span>
            </button>
            <div class="lineage-head-actions">
              <button
                class="secondary tiny"
                onclick={() => void loadLineage(lineage?.anchorTag || lineageAnchor)}
                disabled={lineageLoading || lineageBusy !== ""}
              >
                {lineageLoading
                  ? t("evolution.loading")
                  : t("evolution.lineage.refresh")}
              </button>
              {#if lineage?.hasLinks}
                <button
                  class="secondary tiny danger"
                  onclick={() => void clearLineage(activeLineageAnchor)}
                  disabled={lineageBusy !== ""}
                  title={t("evolution.lineage.clearTitle")}
                >
                  {t("evolution.lineage.clearAll")}
                </button>
              {/if}
            </div>
          </div>
          <p class="muted small lineage-summary">
            {#if lineage}
              {t("evolution.lineage.anchorCountry")}
              <strong>{lineage.anchorName}</strong>
              (<code>{lineage.anchorTag}</code>)
              {#if lineage.previousTags.length > 0}
                {t("evolution.lineage.usedPredecessors", {
                  tags: lineage.previousTags.join(", "),
                })}
              {/if}
              {#if lineage.anchorAliases.length > 0}
                {t("evolution.lineage.historicalNames", {
                  names: lineage.anchorAliases.join(", "),
                })}
              {/if}
            {:else}
              {t("evolution.lineage.anchorFallback", { anchor: lineageAnchor || "—" })}
            {/if}
          </p>
          {#if lineageError}
            <p class="banner error">{lineageError}</p>
          {/if}
          {#if lineageNotice}
            <p class="banner small-banner">{lineageNotice}</p>
          {/if}
          {#if lineageOpen}
            <div id="lineage-panel-body" class="lineage-body">
              <p class="muted small">
                {t("evolution.lineage.description")}
              </p>
              {#if lineage && lineage.warnings.length > 0}
                <div class="lineage-warnings">
                  {#each lineage.warnings as warning}
                    <p class="banner warn small-banner">{warning}</p>
                  {/each}
                </div>
              {/if}
              {#if lineageLoading && !lineage}
                <p class="muted small">{t("evolution.lineage.loading")}</p>
              {:else if lineage}
                <ul class="lineage-list">
                  {#each lineage.snapshots as snap (snap.snapshotId)}
                    <li class="lineage-item" class:has-link={!!snap.assignedPredecessor}>
                      <div class="lineage-line">
                        <strong>{snap.gameDate || t("evolution.noDate")}</strong>
                        <span class="muted small">
                          {t("evolution.lineage.playerLine", {
                            name: snap.playerName || snap.player,
                            tag: snap.player,
                          })}
                        </span>
                        {#if snap.assignedPredecessor}
                          <span class="badge lineage-badge">
                            {t("evolution.lineage.predecessorBadge", {
                              name: lineageCountryName(snap, snap.assignedPredecessor),
                              tag: snap.assignedPredecessor,
                            })}
                          </span>
                          <span class="muted small">
                            {t("evolution.lineage.countsAs", { tag: lineage.anchorTag })}
                            {#if snap.effectiveTag && snap.effectiveTag !== lineage.anchorTag}
                              {t("evolution.lineage.effectiveTag", { tag: snap.effectiveTag })}
                            {/if}
                          </span>
                        {:else if snap.anchorPresent}
                          <span class="badge neutral">
                            {t("evolution.lineage.countsCurrent", {
                              tag: snap.effectiveTag ?? lineage.anchorTag,
                            })}
                          </span>
                        {:else}
                          <span class="badge neutral">
                            {t("evolution.lineage.noRepresentative")}
                          </span>
                        {/if}
                        {#if snap.ignoredPredecessor}
                          <span class="badge warn-badge">
                            {t("evolution.lineage.ignoredLink", {
                              tag: snap.ignoredPredecessor,
                            })}
                          </span>
                        {/if}
                        {#if snap.assignedPredecessor}
                          <button
                            class="secondary tiny"
                            onclick={() =>
                              void setLineagePredecessor(
                                activeLineageAnchor,
                                snap.snapshotId,
                                null,
                              )}
                            disabled={lineageBusy === snap.snapshotId}
                          >
                            {t("evolution.lineage.removePredecessor")}
                          </button>
                        {/if}
                      </div>
                      <div class="lineage-meta muted small">
                        {#if !snap.canAssign}
                          {t("evolution.lineage.alreadyExistsSentence", {
                            tag: lineage.anchorTag,
                            extra: snap.anchorName
                              ? t("evolution.lineage.alreadyExistsAs", {
                                  name: snap.anchorName,
                                })
                              : "",
                            effective: snap.effectiveTag ?? lineage.anchorTag,
                          })}
                        {:else}
                          {t("evolution.lineage.notExistsSentence", {
                            tag: lineage.anchorTag,
                          })}
                        {/if}
                        {#if snap.countries.length > 0}
                          {t("evolution.lineage.availableCountries", {
                            n: snap.countries.length,
                          })}
                        {/if}
                      </div>
                      {#if snap.canAssign}
                        {#if snap.suggestions.length > 0}
                          <div class="suggestion-row">
                            <span class="muted small">
                              {t("evolution.lineage.suggestions")}
                            </span>
                            {#each snap.suggestions as suggestion (suggestion.tag)}
                              <button
                                class="suggestion"
                                onclick={() =>
                                  void setLineagePredecessor(
                                    activeLineageAnchor,
                                    snap.snapshotId,
                                    suggestion.tag,
                                  )}
                                disabled={lineageBusy === snap.snapshotId ||
                                  snap.assignedPredecessor === suggestion.tag}
                                title={suggestion.reasons.join(" · ")}
                              >
                                <span class="suggestion-head">
                                  <Flag tag={suggestion.tag} width={16} />
                                  <span>{suggestion.name}</span>
                                  <small class="muted">({suggestion.tag})</small>
                                </span>
                                <small class="suggestion-reason">
                                  {suggestion.reasons.join(" · ")}
                                </small>
                              </button>
                            {/each}
                          </div>
                        {:else if !snap.assignedPredecessor}
                          <p class="muted small">
                            {t("evolution.lineage.noSuggestions")}
                          </p>
                        {/if}
                        <div class="lineage-pick">
                          <button
                            class="secondary tiny"
                            onclick={() => toggleLineagePicker(snap.snapshotId)}
                            aria-expanded={!!lineagePickOpen[snap.snapshotId]}
                          >
                            {lineagePickOpen[snap.snapshotId]
                              ? t("evolution.lineage.hidePicker")
                              : t("evolution.lineage.showPicker")}
                          </button>
                          {#if lineagePickOpen[snap.snapshotId]}
                            <div class="picker-row">
                              <input
                                type="search"
                                placeholder={t("evolution.lineage.pickerSearchPlaceholder")}
                                value={lineagePickQuery[snap.snapshotId] ?? ""}
                                oninput={(event) =>
                                  setLineagePickQuery(snap.snapshotId, event.currentTarget.value)}
                                aria-label={t("evolution.lineage.pickerSearchAria", {
                                  date: snap.gameDate,
                                })}
                              />
                              <select
                                value={lineagePickTag[snap.snapshotId] ?? ""}
                                onchange={(event) =>
                                  setLineagePickTag(snap.snapshotId, event.currentTarget.value)}
                                aria-label={t("evolution.lineage.pickerSelectAria", {
                                  date: snap.gameDate,
                                })}
                              >
                                <option value="">{t("evolution.lineage.pickCountry")}</option>
                                {#each lineagePickerCountries(snap) as option (option.tag)}
                                  <option value={option.tag}>
                                    {option.name || option.tag} ({option.tag})
                                    {option.tag === snap.assignedPredecessor
                                      ? t("evolution.lineage.assignedSuffix")
                                      : ""}
                                  </option>
                                {/each}
                              </select>
                              <button
                                class="primary tiny"
                                disabled={!lineagePickTag[snap.snapshotId] ||
                                  lineageBusy === snap.snapshotId}
                                onclick={() => {
                                  const tag = lineagePickTag[snap.snapshotId];
                                  if (tag) {
                                    void setLineagePredecessor(
                                      activeLineageAnchor,
                                      snap.snapshotId,
                                      tag,
                                    );
                                  }
                                }}
                              >
                                {t("evolution.lineage.assign")}
                              </button>
                            </div>
                            {#if lineagePickerCountries(snap).length === 0}
                              <p class="muted small">
                                {t("evolution.lineage.noPickerMatches")}
                              </p>
                            {/if}
                          {/if}
                        </div>
                      {:else}
                        <p class="muted small">
                          {t("evolution.lineage.alreadyContains", {
                            tag: lineage.anchorTag,
                          })}
                        </p>
                      {/if}
                    </li>
                  {/each}
                </ul>
              {/if}
            </div>
          {/if}
        </section>
      {/if}

      {#if legacyCount > 0}
        <p class="banner warn">
          {t("evolution.legacyWarning", {
            legacy: legacyCount,
            total: ctx.points.length,
          })}
        </p>
      {/if}

      <div class="cards">
        {#each cards as card (card.label)}
          <div class="card">
            <span class="muted">{card.label}</span>
            <strong>{card.value}</strong>
            <small class={card.tone}>{card.sub}</small>
          </div>
        {/each}
      </div>

      {#if pngError}
        <p class="banner error">{pngError}</p>
      {:else if pngMessage}
        <p class="banner small-banner">{pngMessage}</p>
      {/if}

      {#if scope}
        <section class="group">
          <div class="group-head">
            <h3>{t("evolution.group.economy")}</h3>
            <span class="muted small">
              {t("evolution.group.currencyNote", { scope: scopeTitle })}
            </span>
          </div>
          <div class="chart-grid">
            <div class="chart-block">
              <div class="chart-head">
                <h4>{t("evolution.chart.gdpTotalPounds")}</h4>
                <button
                  class="secondary"
                  onclick={() =>
                    void exportChartPng(
                      "gdp",
                      gdpChart,
                      t("evolution.chart.pngTitle", {
                        title: t("evolution.metric.gdpTotal"),
                        scope: scopeTitle,
                        date: latestDate,
                      }),
                      "vic2-evolucion-pib",
                    )}
                  disabled={pngBusy !== ""}
                  title={t("evolution.png.exportTitle")}
                >
                  {pngBusy === "gdp" ? t("export.exporting") : "PNG"}
                </button>
              </div>
              <EvolutionLineChart
                bind:this={gdpChart}
                dates={dates}
                series={gdpSeries}
                formatter={formatCompact}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.gdpTotal"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.gdpTotalAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <div class="chart-head">
                <h4>{t("evolution.chart.gdpRealPounds")}</h4>
                <button
                  class="secondary"
                  onclick={() =>
                    void exportChartPng(
                      "gdpReal",
                      gdpRealChart,
                      t("evolution.chart.pngTitle", {
                        title: t("evolution.metric.gdpTotalReal"),
                        scope: scopeTitle,
                        date: latestDate,
                      }),
                      "vic2-evolucion-pib-real",
                    )}
                  disabled={pngBusy !== ""}
                  title={t("evolution.png.exportTitle")}
                >
                  {pngBusy === "gdpReal" ? t("export.exporting") : "PNG"}
                </button>
              </div>
              <EvolutionLineChart
                bind:this={gdpRealChart}
                dates={dates}
                series={gdpRealSeries}
                formatter={formatCompact}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.gdpTotalReal"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.gdpRealAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>{t("evolution.chart.gdpDeflator")}</h4>
              <EvolutionLineChart
                dates={dates}
                series={gdpDeflatorSeries}
                formatter={formatMetric}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.gdpDeflator"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.gdpDeflatorAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>{t("evolution.chart.gdpSectors")}</h4>
              <EvolutionLineChart
                dates={dates}
                series={gdpSectorSeries}
                formatter={formatCompact}
                title={t("evolution.chart.titled", {
                  title: t("evolution.chart.gdpSectorsTitle"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.gdpSectorsAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>{t("evolution.chart.gdpPerCapitaPounds")}</h4>
              <EvolutionLineChart
                dates={dates}
                series={gdpPerCapitaSeries}
                formatter={formatCompact}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.gdpPerCapita"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.gdpPerCapitaAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>{t("evolution.chart.tradePounds")}</h4>
              <EvolutionLineChart
                dates={dates}
                series={tradeSeries}
                formatter={formatCompact}
                title={t("evolution.chart.titled", {
                  title: t("evolution.chart.tradeTitle"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.tradeAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>{t("evolution.chart.goldPounds")}</h4>
              <EvolutionLineChart
                dates={dates}
                series={goldSeries}
                formatter={formatCompact}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.goldIncome"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.goldAria")}
                emptyText={noEvolutionText}
              />
            </div>
            {#if scope.gdpShare}
              <div class="chart-block">
                <h4>{t("evolution.chart.worldSharePct")}</h4>
                <EvolutionLineChart
                  dates={dates}
                  series={shareSeries}
                  formatter={formatPercent}
                  title={t("evolution.chart.titled", {
                    title: t("evolution.metric.worldGdpShare"),
                    scope: scopeTitle,
                  })}
                  ariaLabel={t("evolution.chart.worldShareAria")}
                  emptyText={noEvolutionText}
                />
              </div>
            {/if}
          </div>
        </section>

        <section class="group">
          <div class="group-head">
            <h3>{t("evolution.group.populationSociety")}</h3>
            <span class="muted small">{scopeTitle}</span>
          </div>
          <div class="chart-grid">
            <div class="chart-block">
              <div class="chart-head">
                <h4>{t("evolution.chart.populationTotal")}</h4>
                <button
                  class="secondary"
                  onclick={() =>
                    void exportChartPng(
                      "population",
                      populationChart,
                      t("evolution.chart.pngTitle", {
                        title: t("evolution.metric.population"),
                        scope: scopeTitle,
                        date: latestDate,
                      }),
                      "vic2-evolucion-poblacion",
                    )}
                  disabled={pngBusy !== ""}
                  title={t("evolution.png.exportTitle")}
                >
                  {pngBusy === "population" ? t("export.exporting") : "PNG"}
                </button>
              </div>
              <EvolutionLineChart
                bind:this={populationChart}
                dates={dates}
                series={populationSeries}
                formatter={formatCompact}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.population"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.populationAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>{t("evolution.chart.populationGrowthPct")}</h4>
              <EvolutionLineChart
                dates={dates}
                series={growthSeries}
                formatter={formatPercent}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.populationGrowth"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.populationGrowthAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>{t("evolution.chart.literacyPct")}</h4>
              <EvolutionLineChart
                dates={dates}
                series={literacySeries}
                formatter={formatPercent}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.literacy"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.literacyAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>{t("evolution.chart.societyRange")}</h4>
              <EvolutionLineChart
                dates={dates}
                series={societySeries}
                formatter={formatMetric}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.society"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.societyAria")}
                emptyText={noEvolutionText}
              />
            </div>
          </div>
        </section>

        <section class="group">
          <div class="group-head">
            <h3>{t("evolution.group.military")}</h3>
            <span class="muted small">{scopeTitle}</span>
          </div>
          <div class="chart-grid">
            <div class="chart-block">
              <h4>{t("evolution.metric.armyBrigades")}</h4>
              <EvolutionLineChart
                dates={dates}
                series={armyBrigadesSeries}
                formatter={formatInt}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.armyBrigades"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.armyBrigadesAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <div class="chart-head">
                <h4>{t("evolution.chart.armyStrengthMen")}</h4>
                <button
                  class="secondary"
                  onclick={() =>
                    void exportChartPng(
                      "army",
                      armyChart,
                      t("evolution.chart.pngTitle", {
                        title: t("evolution.metric.armyStrength"),
                        scope: scopeTitle,
                        date: latestDate,
                      }),
                      "vic2-evolucion-ejercito",
                    )}
                  disabled={pngBusy !== ""}
                  title={t("evolution.png.exportTitle")}
                >
                  {pngBusy === "army" ? t("export.exporting") : "PNG"}
                </button>
              </div>
              <EvolutionLineChart
                bind:this={armyChart}
                dates={dates}
                series={armyStrengthSeries}
                formatter={formatCompact}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.armyStrength"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.armyStrengthAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>{t("evolution.metric.warships")}</h4>
              <EvolutionLineChart
                dates={dates}
                series={navyShipsSeries}
                formatter={formatInt}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.warships"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.warshipsAria")}
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <div class="chart-head">
                <h4>{t("evolution.metric.navalStrength")}</h4>
                <button
                  class="secondary"
                  onclick={() =>
                    void exportChartPng(
                      "navy",
                      navyChart,
                      t("evolution.chart.pngTitle", {
                        title: t("evolution.metric.navalStrength"),
                        scope: scopeTitle,
                        date: latestDate,
                      }),
                      "vic2-evolucion-marina",
                    )}
                  disabled={pngBusy !== ""}
                  title={t("evolution.png.exportTitle")}
                >
                  {pngBusy === "navy" ? t("export.exporting") : "PNG"}
                </button>
              </div>
              <EvolutionLineChart
                bind:this={navyChart}
                dates={dates}
                series={navyStrengthSeries}
                formatter={formatMetric}
                title={t("evolution.chart.titled", {
                  title: t("evolution.metric.navalStrength"),
                  scope: scopeTitle,
                })}
                ariaLabel={t("evolution.chart.navalStrengthAria")}
                emptyText={noEvolutionText}
              />
            </div>
          </div>
          <p class="muted small formula-note">
            {t("evolution.formula.beforeCount")}<code>count</code>{t(
              "evolution.formula.betweenCountAndStrength",
            )}<code>strength × count × 1000</code>{t(
              "evolution.formula.betweenStrengthAndShips",
            )}<code>strength × count / 100</code>{t("evolution.formula.end")}
          </p>
        </section>
      {/if}

      {#if breakdownError}
        <p class="banner error">{breakdownError}</p>
      {/if}
      {#if breakdownLoading}
        <div class="panel loading-panel">
          <p class="muted small">
            {t("evolution.breakdown.loading", { scope: scopeTitle })}
          </p>
        </div>
      {:else if breakdown}
        <BreakdownSection
          title={t("evolution.breakdown.popTypes")}
          dates={dates}
          values={breakdownPopTypes}
          population={breakdownPopulation}
          names={popTypeNames}
          scopeLabel={scopeTitle}
          gameDate={latestDate}
          prefix="vic2-evolucion-pop-types"
        />
        <BreakdownSection
          title={t("evolution.breakdown.cultures")}
          dates={dates}
          values={breakdownCultures}
          population={breakdownPopulation}
          names={ctx.cultureNames}
          scopeLabel={scopeTitle}
          gameDate={latestDate}
          prefix="vic2-evolucion-culturas"
        />
        <BreakdownSection
          title={t("evolution.breakdown.religions")}
          dates={dates}
          values={breakdownReligions}
          population={breakdownPopulation}
          names={ctx.religionNames}
          scopeLabel={scopeTitle}
          gameDate={latestDate}
          prefix="vic2-evolucion-religiones"
        />
      {/if}

      <section class="group">
        <div class="group-head">
          <h3>{t("evolution.ranking.title")}</h3>
          <span class="muted small">
            {t("evolution.ranking.latestDate", { date: latestDate })}
          </span>
        </div>
        <p class="muted small">{t("evolution.ranking.description")}</p>
        {#if rankPngError}
          <p class="banner error">{rankPngError}</p>
        {:else if rankPngMsg}
          <p class="banner small-banner">{rankPngMsg}</p>
        {/if}
        <div class="rank-grid">
          {#each rankings as rank (rank.key)}
            <div class="rank-panel">
              <div class="panel-head">
                <div class="rank-title">
                  <h4>{rank.title}</h4>
                  <span class="muted small">Top {rank.rows.length}</span>
                </div>
                <div class="rank-actions">
                  <div
                    class="mode-switch"
                    role="group"
                    aria-label={t("evolution.chart.typeAria", { title: rank.title })}
                  >
                    <button
                      type="button"
                      class:active={rankMode(rank.key) === "bars"}
                      aria-pressed={rankMode(rank.key) === "bars"}
                      onclick={() => setRankMode(rank.key, "bars")}
                    >
                      {t("evolution.chart.bars")}
                    </button>
                    <button
                      type="button"
                      class:active={rankMode(rank.key) === "pie"}
                      aria-pressed={rankMode(rank.key) === "pie"}
                      onclick={() => setRankMode(rank.key, "pie")}
                    >
                      {t("evolution.chart.pie")}
                    </button>
                  </div>
                  <button
                    class="secondary rank-png"
                    onclick={() => void exportRankingPng(rank)}
                    disabled={rankPngBusy !== "" || rank.rows.length === 0}
                    title={t("evolution.png.exportTitle")}
                  >
                    {rankPngBusy === rank.key ? "…" : "PNG"}
                  </button>
                </div>
              </div>
              {#if rank.rows.length === 0}
                <p class="muted small empty-rank">{t("evolution.ranking.empty")}</p>
              {:else if rankMode(rank.key) === "pie"}
                <PieChart
                  bind:this={rankCharts[rank.key]}
                  items={rankPieItems(rank.key, rank.rows)}
                  height={250}
                  valueFormatter={rank.formatter}
                  ariaLabel={t("evolution.ranking.pieAria", { title: rank.title })}
                  emptyText={t("evolution.ranking.empty")}
                  onselect={(index) => {
                    const row = rank.rows[index];
                    if (row) selectedTag = row.tag;
                  }}
                />
              {:else}
                <div class="rank-list">
                  {#each rank.rows as row, index (row.tag)}
                    <button
                      class="rank-row"
                      class:selected={row.tag === selectedTag}
                      onclick={() => (selectedTag = row.tag)}
                      title={t("evolution.ranking.viewEvolution", { country: row.name })}
                    >
                      <span class="rank-pos">{index + 1}</span>
                      <span class="rank-body">
                        <span class="rank-line">
                          <span class="tag">
                            <Flag tag={row.tag} width={19} />
                            <span class="rank-name">{row.name}</span>
                          </span>
                          <span class="rank-value">{row.valueText}</span>
                        </span>
                        <span class="rank-bar">
                          <span style={`width:${rankWidth(row.value, rank.rows)}`}></span>
                        </span>
                        <span class="rank-sub muted">
                          {row.tag}{row.secondary ? ` · ${row.secondary}` : ""}
                        </span>
                      </span>
                    </button>
                  {/each}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      </section>
    {/if}
  {/if}
</div>

<style>
  .evolution {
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
  .head-actions {
    display: flex;
    gap: 0.4rem;
  }
  .small {
    font-size: 0.79rem;
    margin: 0;
  }
  .panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.7rem 0.85rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    min-width: 0;
  }
  .empty-panel {
    padding: 0.9rem 1rem;
  }
  .empty-panel h3 {
    margin: 0 0 0.3rem;
    font-size: 1rem;
  }
  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  h3 {
    margin: 0;
    font-size: 1rem;
  }
  h4 {
    margin: 0;
    font-size: 0.84rem;
    color: var(--accent-2);
  }
  code {
    background: var(--panel-2);
    border-radius: 3px;
    padding: 0.05rem 0.25rem;
    font-size: 0.74rem;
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
  .banner.warn {
    background: rgba(201, 162, 39, 0.12);
    border-color: rgba(201, 162, 39, 0.4);
  }
  .small-banner {
    font-size: 0.78rem;
  }
  .scan-row {
    display: flex;
    gap: 0.4rem;
    align-items: center;
    flex-wrap: wrap;
  }
  .scan-row input {
    flex: 1;
    min-width: 220px;
    font-size: 0.82rem;
  }
  .config-note {
    overflow-wrap: anywhere;
  }
  .scan-progress {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    margin: 0;
    font-size: 0.8rem;
    color: var(--accent-2);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
    display: inline-block;
    flex: none;
  }
  .scan-results {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .outcome-list {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 210px;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg);
  }
  .outcome {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
    padding: 0.28rem 0.45rem;
    border-bottom: 1px solid var(--border);
    font-size: 0.78rem;
  }
  .outcome:last-child {
    border-bottom: none;
  }
  .outcome .file {
    font-weight: 600;
  }
  .status {
    font-size: 0.68rem;
    text-transform: uppercase;
    letter-spacing: 0.02em;
    border-radius: 4px;
    padding: 0.05rem 0.35rem;
    background: var(--panel-2);
    color: var(--muted);
    white-space: nowrap;
  }
  .status.created {
    background: rgba(127, 179, 138, 0.2);
    color: #9fd3aa;
  }
  .status.updated {
    background: rgba(127, 179, 213, 0.2);
    color: #a9d4ee;
  }
  .status.error {
    background: rgba(210, 106, 92, 0.22);
    color: #ffb4a8;
  }
  .outcome-error {
    color: #ffb4a8;
    overflow-wrap: anywhere;
    flex-basis: 100%;
  }
  .selector-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex-wrap: wrap;
  }
  .scope-select {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
  }
  .scope-inputs {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .scope-inputs select {
    min-width: 220px;
    max-width: 360px;
  }
  .country-search {
    width: 165px;
    font-size: 0.8rem;
    padding: 0.26rem 0.45rem;
  }
  .search-hint {
    flex-basis: 100%;
  }
  .selected-country {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }
  .meta {
    line-height: 1.4;
  }
  .export-menu {
    position: relative;
    margin-left: auto;
  }
  .menu {
    position: absolute;
    right: 0;
    top: calc(100% + 0.25rem);
    z-index: 30;
    min-width: 250px;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    padding: 0.3rem;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 10px 26px rgba(0, 0, 0, 0.45);
  }
  .menu button {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.6rem;
    border: none;
    background: transparent;
    text-align: left;
    font-size: 0.8rem;
    padding: 0.4rem 0.5rem;
    border-radius: 5px;
    white-space: nowrap;
  }
  .menu button:hover {
    background: var(--panel-2);
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(155px, 1fr));
    gap: 0.5rem;
  }
  .card {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 7px;
    padding: 0.5rem 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    min-width: 0;
  }
  .card span {
    font-size: 0.72rem;
  }
  .card strong {
    font-size: 1.02rem;
    overflow-wrap: anywhere;
  }
  .card small {
    font-size: 0.7rem;
    overflow-wrap: anywhere;
  }
  .pos {
    color: #7fb38a;
  }
  .neg {
    color: #e78a7f;
  }
  .group {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.7rem 0.85rem;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    min-width: 0;
  }
  .group-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .chart-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 0.6rem;
  }
  .chart-block {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.55rem 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    min-width: 0;
  }
  .chart-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
  }
  .formula-note {
    line-height: 1.4;
  }
  .loading-panel {
    align-items: flex-start;
  }
  .rank-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));
    gap: 0.6rem;
  }
  .rank-panel {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.55rem 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    min-width: 0;
  }
  .rank-list {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }
  .rank-row {
    display: flex;
    align-items: stretch;
    gap: 0.4rem;
    text-align: left;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 5px;
    padding: 0.25rem 0.3rem;
    cursor: pointer;
    width: 100%;
    color: inherit;
    font: inherit;
  }
  .rank-row:hover {
    background: var(--panel);
    border-color: var(--border);
  }
  .rank-row.selected {
    background: rgba(201, 162, 39, 0.14);
    border-color: rgba(201, 162, 39, 0.5);
  }
  .rank-pos {
    width: 1.35rem;
    text-align: right;
    color: var(--muted);
    font-size: 0.76rem;
    font-variant-numeric: tabular-nums;
    flex: none;
    padding-top: 0.15rem;
  }
  .rank-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }
  .rank-line {
    display: flex;
    justify-content: space-between;
    gap: 0.4rem;
    align-items: center;
    font-size: 0.78rem;
  }
  .rank-line .tag {
    min-width: 0;
  }
  .rank-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 150px;
  }
  .rank-value {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .rank-bar {
    display: block;
    height: 4px;
    border-radius: 2px;
    background: rgba(154, 162, 177, 0.18);
    overflow: hidden;
  }
  .rank-bar span {
    display: block;
    height: 100%;
    background: var(--accent);
    border-radius: 2px;
  }
  .rank-sub {
    font-size: 0.7rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .empty-rank {
    margin: 0;
  }
  .candidate-box {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    min-width: 0;
  }
  .candidate-summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.4rem;
    flex-wrap: wrap;
  }
  .candidate-actions {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    flex-wrap: wrap;
  }
  .candidate-filter {
    min-width: 190px;
    font-size: 0.76rem;
    padding: 0.24rem 0.45rem;
  }
  .tiny {
    padding: 0.22rem 0.45rem;
    font-size: 0.72rem;
  }
  .candidate-list {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 300px;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg);
  }
  .candidate {
    display: flex;
    align-items: center;
    gap: 0.4rem 0.55rem;
    flex-wrap: wrap;
    padding: 0.3rem 0.45rem;
    border-bottom: 1px solid var(--border);
    font-size: 0.76rem;
    border-left: 3px solid transparent;
    cursor: pointer;
    user-select: none;
  }
  .candidate:last-child {
    border-bottom: none;
  }
  .candidate:not(.error):hover {
    background: rgba(255, 255, 255, 0.03);
  }
  .candidate.selected {
    background: rgba(201, 162, 39, 0.1);
    border-left-color: var(--accent);
  }
  .candidate.error {
    border-left-color: var(--danger);
    cursor: default;
  }
  .candidate-check {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    flex: 1 1 220px;
    cursor: pointer;
    min-width: 0;
  }
  .candidate-check input:disabled + .file {
    color: var(--muted);
    text-decoration: line-through;
  }
  .candidate .file {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .cand-date {
    font-variant-numeric: tabular-nums;
    min-width: 74px;
  }
  .cand-player {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
  }
  .cand-meta {
    font-size: 0.7rem;
    max-width: 260px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .badge {
    font-size: 0.65rem;
    text-transform: uppercase;
    letter-spacing: 0.02em;
    border-radius: 4px;
    padding: 0.04rem 0.32rem;
    white-space: nowrap;
  }
  .badge.recorded {
    background: rgba(127, 179, 138, 0.18);
    color: #9fd3aa;
  }
  .badge.pending {
    background: rgba(127, 179, 213, 0.16);
    color: #a9d4ee;
  }
  .candidate-error {
    color: #ffb4a8;
    flex-basis: 100%;
    overflow-wrap: anywhere;
  }
  .rank-title {
    display: inline-flex;
    align-items: baseline;
    gap: 0.4rem;
  }
  .rank-actions {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    flex-wrap: wrap;
  }
  .mode-switch {
    display: inline-flex;
    border: 1px solid var(--border);
    border-radius: 5px;
    overflow: hidden;
    background: var(--bg);
  }
  .mode-switch button {
    border: none;
    background: transparent;
    color: var(--muted);
    font-size: 0.7rem;
    padding: 0.16rem 0.45rem;
    border-radius: 0;
  }
  .mode-switch button.active {
    background: rgba(201, 162, 39, 0.22);
    color: #f0d780;
  }
  .rank-png {
    padding: 0.16rem 0.45rem;
    font-size: 0.7rem;
  }
  .lineage-panel {
    border-color: rgba(201, 162, 39, 0.35);
  }
  .lineage-head {
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .lineage-toggle {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    border: none;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-weight: 600;
    padding: 0;
    cursor: pointer;
    text-align: left;
  }
  .lineage-toggle:hover {
    color: var(--accent);
  }
  .lineage-toggle .caret {
    color: var(--accent);
    font-size: 0.8rem;
    line-height: 1;
  }
  .lineage-head-actions {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .lineage-summary {
    margin: 0.15rem 0 0.35rem;
  }
  .lineage-body {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    min-width: 0;
  }
  .lineage-warnings {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .lineage-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .lineage-item {
    border: 1px solid var(--border);
    border-left: 3px solid transparent;
    border-radius: 6px;
    background: var(--bg);
    padding: 0.45rem 0.55rem;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    min-width: 0;
  }
  .lineage-item.has-link {
    border-left-color: var(--accent);
    background: rgba(201, 162, 39, 0.06);
  }
  .lineage-line {
    display: flex;
    align-items: center;
    gap: 0.4rem 0.55rem;
    flex-wrap: wrap;
    font-size: 0.8rem;
  }
  .lineage-meta {
    overflow-wrap: anywhere;
  }
  .lineage-badge {
    background: rgba(201, 162, 39, 0.18);
    color: #f0d780;
    text-transform: none;
    letter-spacing: 0;
    white-space: normal;
  }
  .badge.neutral {
    background: rgba(138, 147, 163, 0.16);
    color: #c3cad6;
  }
  .badge.warn-badge {
    background: rgba(201, 162, 39, 0.22);
    color: #f0d780;
    text-transform: none;
    letter-spacing: 0;
    white-space: normal;
  }
  .suggestion-row {
    display: flex;
    align-items: stretch;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .suggestion-row > .muted {
    align-self: center;
  }
  .suggestion {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.1rem;
    text-align: left;
    padding: 0.26rem 0.45rem;
    font-size: 0.74rem;
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 5px;
    color: var(--text);
    max-width: 320px;
  }
  .suggestion:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .suggestion-head {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    flex-wrap: wrap;
  }
  .suggestion-reason {
    font-size: 0.66rem;
    color: var(--muted);
    line-height: 1.25;
  }
  .lineage-pick {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .lineage-pick > button {
    align-self: flex-start;
  }
  .picker-row {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .picker-row input {
    flex: 1 1 180px;
    min-width: 150px;
    font-size: 0.76rem;
    padding: 0.24rem 0.45rem;
  }
  .picker-row select {
    flex: 1 1 220px;
    min-width: 180px;
    font-size: 0.76rem;
    padding: 0.24rem 0.4rem;
  }
  .country-search {
    min-width: 150px;
  }
  .search-hint {
    display: block;
    margin-top: 0.25rem;
  }
</style>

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
    exportCompareFile,
    exportFileName,
    formatBytes,
    pickExportPath,
  } from "../lib/export";
  import { formatNumber } from "../lib/format";
  import {
    localeTag,
    popTypeLabel,
    t,
    type MessageKey,
  } from "../lib/i18n.svelte";
  import {
    COMPARE_METRIC_COLUMN_KEYS,
    COMPARE_PRODUCT_COLUMN_KEYS,
    COMPARE_SOCIETY_COLUMN_KEYS,
    persistViewPrefs,
    prefs,
    toggleHiddenColumn,
    type CompareMode,
  } from "../lib/prefs.svelte";
  import type {
    CompareBreakdownRow,
    CompareCountryOption,
    CompareMetric,
    CompareProductRow,
    CompareSide,
    EvolutionContext,
    EvolutionCountrySeries,
    EvolutionWorldSeries,
    ExportOption,
    FreeComparison,
    NumSeries,
    SnapshotComparison,
    SnapshotSummary,
    SnapshotWar,
  } from "../lib/types";
  import ColumnPicker from "./ColumnPicker.svelte";
  import CompareBars from "./CompareBars.svelte";
  import EvolutionLineChart from "./EvolutionLineChart.svelte";
  import Flag from "./Flag.svelte";
  import ProductIcon from "./ProductIcon.svelte";
  import ResetViewButton from "./ResetViewButton.svelte";

  let {
    refreshKey = 0,
    initialCountryTag = "",
    initialCountryKey = 0,
  }: {
    refreshKey?: number;
    initialCountryTag?: string;
    initialCountryKey?: number;
  } = $props();

  const desktop = isTauri();
  const COLOR_A = "#7fb3d5";
  const COLOR_B = "#c9a227";

  type Mode = "countries" | "dates";
  type SideKey = "A" | "B";

  let items = $state<SnapshotSummary[]>([]);
  let loading = $state(false);
  let error = $state("");
  let notice = $state("");

  let mode = $state<Mode>(prefs.compare.mode as CompareMode);
  let snapshotAId = $state(prefs.compare.snapshotAId);
  let snapshotBId = $state(prefs.compare.snapshotBId);

  let optionsA = $state<CompareCountryOption[]>([]);
  let optionsB = $state<CompareCountryOption[]>([]);
  let optionsLoadedA = $state("");
  let optionsLoadedB = $state("");
  let optionsLoadingA = $state(false);
  let optionsLoadingB = $state(false);
  let optionsErrorA = $state("");
  let optionsErrorB = $state("");
  let requestA = 0;
  let requestB = 0;

  let queryA = $state(prefs.compare.queryA);
  let queryB = $state(prefs.compare.queryB);
  let tagA = $state(prefs.compare.tagA);
  let tagB = $state(prefs.compare.tagB);

  let comparison = $state<FreeComparison | null>(null);
  let compareLoading = $state(false);
  let compareError = $state("");
  let compareRequest = 0;
  let compareNonce = $state(0);

  let exportBusy = $state("");
  let evo = $state<EvolutionContext | null>(null);
  let evoLoading = $state(false);
  let evoError = $state("");
  let evoRequest = 0;
  let trajectoryKey = $state(prefs.compare.trajectoryKey);

  let productQuery = $state(prefs.compare.productQuery);
  let showAllProducts = $state(prefs.compare.showAllProducts);
  let societyCategory = $state(prefs.compare.societyCategory);
  let showAllSociety = $state(prefs.compare.showAllSociety);
  let metricHiddenColumns = $state<string[]>([
    ...prefs.compare.metricHiddenColumns,
  ]);
  let societyHiddenColumns = $state<string[]>([
    ...prefs.compare.societyHiddenColumns,
  ]);
  let productHiddenColumns = $state<string[]>([
    ...prefs.compare.productHiddenColumns,
  ]);

  let appliedInitialKey = -1;

  const metricColumnOptions = $derived([
    { key: "metric", label: t("compare.col.metric") },
    { key: "a", label: t("compare.col.a") },
    { key: "b", label: t("compare.col.b") },
    { key: "delta", label: t("compare.col.delta") },
    { key: "pct", label: t("compare.col.pct") },
    { key: "better", label: t("compare.col.better") },
  ]);

  const societyColumnOptions = $derived([
    { key: "name", label: t("compare.society.col.name") },
    { key: "a", label: t("compare.col.a") },
    { key: "b", label: t("compare.col.b") },
    { key: "delta", label: t("compare.society.col.delta") },
    { key: "shareA", label: "% A" },
    { key: "shareB", label: "% B" },
  ]);

  const productColumnOptions = $derived([
    { key: "product", label: t("compare.products.col.product") },
    { key: "category", label: t("compare.products.col.category") },
    { key: "priceA", label: t("compare.products.col.priceA") },
    { key: "priceB", label: t("compare.products.col.priceB") },
    { key: "delta", label: t("compare.products.col.delta") },
    { key: "pct", label: t("compare.products.col.pct") },
  ]);

  $effect(() => {
    prefs.compare.mode = mode;
    prefs.compare.snapshotAId = snapshotAId;
    prefs.compare.snapshotBId = snapshotBId;
    prefs.compare.queryA = queryA;
    prefs.compare.queryB = queryB;
    prefs.compare.tagA = tagA;
    prefs.compare.tagB = tagB;
    prefs.compare.trajectoryKey = trajectoryKey;
    prefs.compare.productQuery = productQuery;
    prefs.compare.showAllProducts = showAllProducts;
    prefs.compare.societyCategory = societyCategory;
    prefs.compare.showAllSociety = showAllSociety;
    prefs.compare.metricHiddenColumns = [...metricHiddenColumns];
    prefs.compare.societyHiddenColumns = [...societyHiddenColumns];
    prefs.compare.productHiddenColumns = [...productHiddenColumns];
    persistViewPrefs();
  });

  function toggleColumn(
    target: "metric" | "society" | "product",
    key: string,
  ) {
    if (target === "metric") {
      metricHiddenColumns = toggleHiddenColumn(
        metricHiddenColumns,
        key,
        COMPARE_METRIC_COLUMN_KEYS,
      );
    } else if (target === "society") {
      societyHiddenColumns = toggleHiddenColumn(
        societyHiddenColumns,
        key,
        COMPARE_SOCIETY_COLUMN_KEYS,
      );
    } else {
      productHiddenColumns = toggleHiddenColumn(
        productHiddenColumns,
        key,
        COMPARE_PRODUCT_COLUMN_KEYS,
      );
    }
  }

  function resetView() {
    mode = "countries";
    const newest = items[0]?.id ?? "";
    snapshotAId = newest;
    snapshotBId = newest;
    queryA = "";
    queryB = "";
    tagA =
      optionsLoadedA === newest
        ? defaultTagFor(newest, optionsA)
        : "";
    tagB =
      optionsLoadedA === newest && tagA
        ? (optionsA.find((option) => option.tag !== tagA)?.tag ?? "")
        : "";
    trajectoryKey = "gdp";
    productQuery = "";
    showAllProducts = false;
    societyCategory = "popTypes";
    showAllSociety = false;
    metricHiddenColumns = [];
    societyHiddenColumns = [];
    productHiddenColumns = [];
    compareError = "";
    notice = "";
    triggerCompare();
  }

  const exportOptions = $derived.by((): ExportOption[] => [
    {
      kind: "compare-json",
      label: t("compare.export.json"),
      ext: "json",
      filter: "JSON",
    },
    {
      kind: "compare-metrics-csv",
      label: t("compare.export.metrics"),
      ext: "csv",
      filter: "CSV",
    },
    {
      kind: "compare-products-csv",
      label: t("compare.export.products"),
      ext: "csv",
      filter: "CSV",
    },
    {
      kind: "compare-society-csv",
      label: t("compare.export.society"),
      ext: "csv",
      filter: "CSV",
    },
  ]);

  const METRIC_LABEL_KEYS: Record<string, MessageKey> = {
    gdp: "compare.metric.gdp",
    gdpReal: "compare.metric.gdpReal",
    gdpPerCapita: "compare.metric.gdpPerCapita",
    gdpRealPerCapita: "compare.metric.gdpRealPerCapita",
    gdpShare: "compare.metric.gdpShare",
    gdpDeflator: "compare.metric.gdpDeflator",
    gdpRgo: "compare.metric.gdpRgo",
    gdpFactory: "compare.metric.gdpFactory",
    gdpArtisan: "compare.metric.gdpArtisan",
    gdpRealRgo: "compare.metric.gdpRealRgo",
    gdpRealFactory: "compare.metric.gdpRealFactory",
    gdpRealArtisan: "compare.metric.gdpRealArtisan",
    population: "compare.metric.population",
    goldIncome: "compare.metric.goldIncome",
    exports: "compare.metric.exports",
    imports: "compare.metric.imports",
    literacy: "compare.metric.literacy",
    militancy: "compare.metric.militancy",
    consciousness: "compare.metric.consciousness",
    armyBrigades: "compare.metric.armyBrigades",
    armyStrength: "compare.metric.armyStrength",
    navyShips: "compare.metric.navyShips",
    navyStrength: "compare.metric.navyStrength",
  };

  const GROUP_LABEL_KEYS: Record<string, MessageKey> = {
    economy: "compare.group.economy",
    society: "compare.group.society",
    military: "compare.group.military",
  };

  const TRAJECTORY_OPTIONS: { key: string; labelKey: MessageKey }[] = [
    { key: "gdp", labelKey: "compare.metric.gdp" },
    { key: "gdpReal", labelKey: "compare.metric.gdpReal" },
    { key: "gdpPerCapita", labelKey: "compare.metric.gdpPerCapita" },
    { key: "gdpRealPerCapita", labelKey: "compare.metric.gdpRealPerCapita" },
    { key: "gdpDeflator", labelKey: "compare.metric.gdpDeflator" },
    { key: "gdpShare", labelKey: "compare.metric.gdpShare" },
    { key: "population", labelKey: "compare.metric.population" },
    { key: "exports", labelKey: "compare.metric.exports" },
    { key: "imports", labelKey: "compare.metric.imports" },
    { key: "goldIncome", labelKey: "compare.metric.goldIncome" },
    { key: "literacy", labelKey: "compare.metric.literacy" },
    { key: "militancy", labelKey: "compare.metric.militancy" },
    { key: "consciousness", labelKey: "compare.metric.consciousness" },
    { key: "armyBrigades", labelKey: "compare.metric.armyBrigades" },
    { key: "armyStrength", labelKey: "compare.metric.armyStrength" },
    { key: "navyShips", labelKey: "compare.metric.navyShips" },
    { key: "navyStrength", labelKey: "compare.metric.navyStrength" },
  ];

  const SOCIETY_TABS: { key: string; labelKey: MessageKey }[] = [
    { key: "popTypes", labelKey: "compare.society.popTypes" },
    { key: "cultures", labelKey: "compare.society.cultures" },
    { key: "religions", labelKey: "compare.society.religions" },
  ];

  function metricLabel(key: string): string {
    const messageKey = METRIC_LABEL_KEYS[key];
    return messageKey ? t(messageKey) : key;
  }

  function groupLabel(group: string): string {
    const messageKey = GROUP_LABEL_KEYS[group];
    return messageKey ? t(messageKey) : group;
  }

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

  function playerFor(snapshotId: string): string {
    const item = items.find((s) => s.id === snapshotId);
    return (item?.player ?? "").trim().toUpperCase();
  }

  function findOption(list: CompareCountryOption[], tag: string): CompareCountryOption | null {
    const upper = tag.trim().toUpperCase();
    return list.find((option) => option.tag.toUpperCase() === upper) ?? null;
  }

  function defaultTagFor(snapshotId: string, list: CompareCountryOption[]): string {
    const preferred = initialCountryTag.trim().toUpperCase();
    const preferredOption = preferred ? findOption(list, preferred) : null;
    if (preferredOption) return preferredOption.tag;
    const player = findOption(list, playerFor(snapshotId));
    if (player) return player.tag;
    return list[0]?.tag ?? "";
  }

  function reconcileTags() {
    if (mode === "countries") {
      if (optionsLoadedA !== snapshotAId) return;
      if (!tagA || !findOption(optionsA, tagA)) {
        tagA = defaultTagFor(snapshotAId, optionsA);
      }
      if (!tagB || tagB === tagA || !findOption(optionsA, tagB)) {
        tagB = optionsA.find((option) => option.tag !== tagA)?.tag ?? "";
      }
    } else {
      if (tagA && optionsLoadedA === snapshotAId && !findOption(optionsA, tagA)) {
        tagA = "";
      }
      if (tagB && optionsLoadedB === snapshotBId && !findOption(optionsB, tagB)) {
        tagB = "";
      }
    }
  }

  async function loadList() {
    if (!desktop) return;
    loading = true;
    error = "";
    try {
      const list = await invoke<SnapshotSummary[]>("history_list");
      items = list;
      if (list.length === 0) {
        snapshotAId = "";
        snapshotBId = "";
        optionsA = [];
        optionsB = [];
        optionsLoadedA = "";
        optionsLoadedB = "";
        tagA = "";
        tagB = "";
        comparison = null;
        return;
      }
      const ids = new Set(list.map((s) => s.id));
      const newest = list[0].id;
      if (!snapshotBId || !ids.has(snapshotBId)) snapshotBId = newest;
      if (!snapshotAId || !ids.has(snapshotAId)) {
        if (mode === "countries") {
          snapshotAId = snapshotBId;
        } else {
          snapshotAId = list.find((s) => s.id !== snapshotBId)?.id ?? snapshotBId;
        }
      }
      if (mode === "countries" && snapshotAId !== snapshotBId) {
        snapshotBId = snapshotAId;
      }
      if (mode === "dates" && snapshotAId === snapshotBId && list.length > 1) {
        snapshotBId = newest === snapshotAId ? list[1].id : newest;
      }
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  async function loadOptions(side: SideKey, snapshotId: string) {
    const req = side === "A" ? ++requestA : ++requestB;
    if (side === "A") {
      optionsErrorA = "";
      if (!snapshotId) {
        optionsA = [];
        optionsLoadedA = "";
        optionsLoadingA = false;
        return;
      }
      optionsLoadingA = true;
    } else {
      optionsErrorB = "";
      if (!snapshotId) {
        optionsB = [];
        optionsLoadedB = "";
        optionsLoadingB = false;
        return;
      }
      optionsLoadingB = true;
    }
    try {
      const result = await invoke<CompareCountryOption[]>("compare_options", {
        snapshotId,
      });
      if (side === "A") {
        if (req !== requestA) return;
        optionsA = result;
        optionsLoadedA = snapshotId;
        optionsLoadingA = false;
        reconcileTags();
      } else {
        if (req !== requestB) return;
        optionsB = result;
        optionsLoadedB = snapshotId;
        optionsLoadingB = false;
        reconcileTags();
      }
    } catch (e) {
      if (side === "A") {
        if (req !== requestA) return;
        optionsErrorA = String(e);
        optionsA = [];
        optionsLoadedA = "";
        optionsLoadingA = false;
      } else {
        if (req !== requestB) return;
        optionsErrorB = String(e);
        optionsB = [];
        optionsLoadedB = "";
        optionsLoadingB = false;
      }
    }
  }

  async function loadEvolution() {
    if (!desktop) return;
    const req = ++evoRequest;
    evoLoading = true;
    evoError = "";
    try {
      const result = await invoke<EvolutionContext>("evolution_get");
      if (req !== evoRequest) return;
      evo = result;
    } catch (e) {
      if (req === evoRequest) {
        evoError = String(e);
        evo = null;
      }
    } finally {
      if (req === evoRequest) evoLoading = false;
    }
  }

  $effect(() => {
    void refreshKey;
    untrack(() => {
      void loadList();
      void loadEvolution();
    });
  });

  $effect(() => {
    const id = snapshotAId;
    untrack(() => {
      void loadOptions("A", id);
    });
  });

  $effect(() => {
    const id = snapshotBId;
    untrack(() => {
      void loadOptions("B", id);
    });
  });

  $effect(() => {
    const key = initialCountryKey;
    const preferred = initialCountryTag.trim().toUpperCase();
    if (!preferred || key === appliedInitialKey) return;
    if (optionsLoadedA !== snapshotAId || optionsA.length === 0) return;
    appliedInitialKey = key;
    const found = findOption(optionsA, preferred);
    if (!found) return;
    tagA = found.tag;
    if (mode === "countries") {
      if (tagB === found.tag || !findOption(optionsA, tagB)) {
        tagB = optionsA.find((option) => option.tag !== found.tag)?.tag ?? "";
      }
    } else if (optionsLoadedB === snapshotBId && findOption(optionsB, found.tag)) {
      tagB = found.tag;
    }
  });

  $effect(() => {
    void snapshotAId;
    void snapshotBId;
    void tagA;
    void tagB;
    void mode;
    void optionsLoadedA;
    void optionsLoadedB;
    void compareNonce;
    untrack(() => {
      void runCompare();
    });
  });

  function changeSnapshotA(id: string) {
    snapshotAId = id;
    if (mode === "countries") snapshotBId = id;
    notice = "";
  }

  function changeSnapshotB(id: string) {
    snapshotBId = id;
    if (mode === "countries") snapshotAId = id;
    notice = "";
  }

  function setMode(next: Mode) {
    if (next === mode) return;
    mode = next;
    compareError = "";
    notice = "";
    if (next === "countries") {
      snapshotBId = snapshotAId;
    } else if (items.length > 1 && snapshotAId === snapshotBId) {
      const newest = snapshotBId;
      const other = items.find((s) => s.id !== newest);
      if (other) {
        snapshotAId = other.id;
        snapshotBId = newest;
      }
    }
  }

  function swapSides() {
    if (mode === "countries") {
      const previous = tagA;
      tagA = tagB;
      tagB = previous;
    } else {
      const previousSnapshot = snapshotAId;
      snapshotAId = snapshotBId;
      snapshotBId = previousSnapshot;
      const previousTag = tagA;
      tagA = tagB;
      tagB = previousTag;
    }
    const previousQuery = queryA;
    queryA = queryB;
    queryB = previousQuery;
  }

  async function runCompare() {
    if (!desktop || items.length === 0) {
      comparison = null;
      compareLoading = false;
      return;
    }
    if (mode === "countries" && optionsLoadedA !== snapshotAId) {
      compareLoading = false;
      return;
    }
    if (
      mode === "dates" &&
      (optionsLoadedA !== snapshotAId || optionsLoadedB !== snapshotBId)
    ) {
      compareLoading = false;
      return;
    }
    const valid =
      mode === "countries"
        ? !!snapshotAId &&
          snapshotAId === snapshotBId &&
          !!tagA &&
          !!tagB &&
          tagA !== tagB
        : !!snapshotAId &&
          !!snapshotBId &&
          snapshotAId !== snapshotBId;
    if (!valid) {
      comparison = null;
      compareError = "";
      compareLoading = false;
      return;
    }
    const req = ++compareRequest;
    compareLoading = true;
    compareError = "";
    try {
      const result = await invoke<FreeComparison>("compare_free", {
        snapshotA: snapshotAId,
        snapshotB: snapshotBId,
        tagA: tagA || null,
        tagB: tagB || null,
      });
      if (req !== compareRequest) return;
      comparison = result;
    } catch (e) {
      if (req === compareRequest) {
        compareError = String(e);
        comparison = null;
      }
    } finally {
      if (req === compareRequest) compareLoading = false;
    }
  }

  function triggerCompare() {
    compareNonce += 1;
  }

  const validationHint = $derived.by(() => {
    if (!desktop || items.length === 0) return "";
    if (mode === "countries") {
      if (optionsLoadingA || optionsLoadedA !== snapshotAId) {
        return t("compare.loadingOptions");
      }
      if (!tagA || !tagB || tagA === tagB) return t("compare.needCountries");
    } else {
      if (snapshotAId === snapshotBId) return t("compare.needSnapshots");
      if (optionsLoadingA || optionsLoadingB || optionsLoadedA !== snapshotAId || optionsLoadedB !== snapshotBId) {
        return t("compare.loadingOptions");
      }
    }
    return "";
  });

  const filteredOptionsA = $derived.by(() =>
    filterOptions(optionsA, queryA),
  );
  const filteredOptionsB = $derived.by(() =>
    filterOptions(optionsB, queryB),
  );

  function filterOptions(
    options: CompareCountryOption[],
    query: string,
  ): CompareCountryOption[] {
    const q = query.trim().toLowerCase();
    if (!q) return options;
    return options.filter((option) =>
      `${option.tag} ${option.name} ${option.rawTag ?? ""} ${option.lineage ?? ""}`
        .toLowerCase()
        .includes(q),
    );
  }

  async function exportCmp(option: ExportOption) {
    const cmp = comparison;
    if (!cmp || exportBusy) return;
    error = "";
    notice = "";
    exportBusy = option.kind;
    try {
      const date = mode === "countries" ? cmp.a.gameDate : `${cmp.a.gameDate}-a-${cmp.b.gameDate}`;
      const name = exportFileName(
        `vic2-comparador-${cmp.a.snapshotId}-${cmp.a.tag}-vs-${cmp.b.snapshotId}-${cmp.b.tag}-${option.kind}`,
        date,
        option.ext,
      );
      const path = await pickExportPath(name, option.ext, option.filter);
      if (!path) return;
      const result = await exportCompareFile(
        cmp.a.snapshotId,
        cmp.b.snapshotId,
        cmp.a.scope === "country" ? cmp.a.tag : null,
        cmp.b.scope === "country" ? cmp.b.tag : null,
        option.kind,
        path,
      );
      notice = t("export.done", { path: result.path, size: formatBytes(result.bytes) });
    } catch (e) {
      error = String(e);
    } finally {
      exportBusy = "";
    }
  }

  function sideName(side: CompareSide): string {
    if (side.scope === "world") return t("compare.world");
    return side.name.trim() || side.tag;
  }

  function sideFlag(side: CompareSide): string {
    return side.scope === "world" ? "" : side.tag;
  }

  function sideRank(side: CompareSide): string {
    if (side.rank == null) return "-";
    return t("compare.side.rankValue", {
      rank: side.rank,
      total: side.countries,
    });
  }

  function formatSideLiteracy(value: number): string {
    return value > 0 ? formatPercent(value * 100, 1) : "-";
  }

  function formatSideMilitancy(value: number): string {
    if (!Number.isFinite(value) || value <= 0) return "-";
    return `${value.toLocaleString(localeTag(), { maximumFractionDigits: 2 })} / 10`;
  }

  function formatMetricValue(metric: CompareMetric, value: number): string {
    if (!Number.isFinite(value)) return "-";
    switch (metric.key) {
      case "gdp":
      case "gdpReal":
      case "gdpRgo":
      case "gdpFactory":
      case "gdpArtisan":
      case "gdpRealRgo":
      case "gdpRealFactory":
      case "gdpRealArtisan":
      case "goldIncome":
      case "exports":
      case "imports":
        return formatMoney(value);
      case "gdpPerCapita":
      case "gdpRealPerCapita":
        return formatPerCapita(value);
      case "gdpDeflator":
        return value.toLocaleString(localeTag(), { maximumFractionDigits: 1 });
      case "gdpShare":
        return formatPercent(value, 2);
      case "population":
        return formatCompact(value);
      case "literacy":
        return formatPercent(value * 100, 1);
      case "militancy":
      case "consciousness":
        return value.toLocaleString(localeTag(), {
          minimumFractionDigits: 2,
          maximumFractionDigits: 2,
        });
      case "armyBrigades":
      case "navyShips":
        return formatNumber(Math.round(value));
      default:
        return formatCompact(value);
    }
  }

  function signedText(value: number, digits = 2): string {
    if (!Number.isFinite(value) || Math.abs(value) < 1e-12) return "0";
    const text = Math.abs(value).toLocaleString(localeTag(), {
      maximumFractionDigits: digits,
    });
    return `${value > 0 ? "+" : "-"}${text}`;
  }

  function formatMetricDelta(metric: CompareMetric, delta: number): string {
    if (!Number.isFinite(delta)) return "-";
    if (Math.abs(delta) < 1e-12) {
      return formatMetricValue(metric, 0);
    }
    const sign = delta > 0 ? "+" : "-";
    const abs = Math.abs(delta);
    switch (metric.key) {
      case "gdp":
      case "gdpReal":
      case "gdpRgo":
      case "gdpFactory":
      case "gdpArtisan":
      case "gdpRealRgo":
      case "gdpRealFactory":
      case "gdpRealArtisan":
      case "goldIncome":
      case "exports":
      case "imports":
        return `${sign}${formatMoney(abs)}`;
      case "gdpPerCapita":
      case "gdpRealPerCapita":
        return `${sign}${formatPerCapita(abs)}`;
      case "gdpDeflator":
        return signedText(delta, 1);
      case "gdpShare":
        return `${sign}${formatPercent(abs, 2)}`;
      case "population":
        return `${sign}${formatCompact(abs)}`;
      case "literacy":
        return `${sign}${formatPercent(abs * 100, 1)}`;
      case "militancy":
      case "consciousness":
        return signedText(delta, 2);
      case "armyBrigades":
      case "navyShips":
        return `${sign}${formatNumber(Math.round(abs))}`;
      default:
        return signedText(delta, 2);
    }
  }

  function signedPercent(p: number | null, digits = 1): string {
    if (p === null || !Number.isFinite(p)) return "-";
    return `${p > 0 ? "+" : p < 0 ? "-" : ""}${formatPercent(Math.abs(p), digits)}`;
  }

  function betterLabel(better: string): string {
    switch (better) {
      case "a":
        return t("compare.col.a");
      case "b":
        return t("compare.col.b");
      case "equal":
        return "=";
      default:
        return "-";
    }
  }

  const metricGroups = $derived.by(() => {
    if (!comparison) return [];
    const groups: Array<{ group: string; label: string; rows: CompareMetric[] }> = [];
    for (const group of ["economy", "society", "military"]) {
      const rows = comparison.metrics.filter((metric) => metric.group === group);
      if (rows.length > 0) {
        groups.push({ group, label: groupLabel(group), rows });
      }
    }
    return groups;
  });

  interface TrajectoryFields {
    gdp: NumSeries;
    gdpReal: NumSeries;
    gdpPerCapita: NumSeries;
    gdpRealPerCapita: NumSeries;
    gdpDeflator: NumSeries;
    gdpShare?: NumSeries;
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

  function trajectorySource(
    side: CompareSide,
  ): TrajectoryFields | EvolutionCountrySeries | EvolutionWorldSeries | null {
    if (!evo) return null;
    if (side.scope === "world") return evo.world;
    return evo.countries.find((country) => country.tag === side.tag) ?? null;
  }

  function nullSeries(): NumSeries {
    return (evo?.points ?? []).map(() => null);
  }

  function trajectoryValues(side: CompareSide, key: string): NumSeries {
    const source = trajectorySource(side);
    if (!source) return nullSeries();
    const length = evo?.points.length ?? 0;
    if (key === "gdpShare" && side.scope === "world") {
      return Array.from({ length }, () => 100);
    }
    const values = (source as unknown as Record<string, NumSeries | undefined>)[key];
    if (!values) return nullSeries();
    if (values.length === length) return values;
    const out: NumSeries = Array.from({ length }, () => null);
    for (let i = 0; i < Math.min(length, values.length); i++) {
      out[i] = values[i] ?? null;
    }
    return out;
  }

  const trajectoryDates = $derived(evo?.points.map((point) => point.gameDate) ?? []);

  const trajectorySeries = $derived.by(() => {
    if (!evo || !comparison) return [];
    return [
      {
        label: t("compare.trajectory.seriesA", { name: sideName(comparison.a) }),
        color: COLOR_A,
        values: trajectoryValues(comparison.a, trajectoryKey),
      },
      {
        label: t("compare.trajectory.seriesB", { name: sideName(comparison.b) }),
        color: COLOR_B,
        values: trajectoryValues(comparison.b, trajectoryKey),
      },
    ];
  });

  function formatTrajectoryValue(value: number): string {
    switch (trajectoryKey) {
      case "gdp":
      case "gdpReal":
      case "exports":
      case "imports":
      case "goldIncome":
        return formatMoney(value);
      case "gdpPerCapita":
      case "gdpRealPerCapita":
        return formatPerCapita(value);
      case "gdpDeflator":
        return value.toLocaleString(localeTag(), { maximumFractionDigits: 1 });
      case "gdpShare":
        return formatPercent(value, 1);
      case "population":
        return formatCompact(value);
      case "literacy":
        return formatPercent(value * 100, 1);
      case "militancy":
      case "consciousness":
        return value.toLocaleString(localeTag(), { maximumFractionDigits: 2 });
      case "armyBrigades":
      case "navyShips":
        return formatNumber(Math.round(value));
      default:
        return formatCompact(value);
    }
  }

  const trajectoryTitle = $derived.by(() => {
    if (!comparison) return "";
    const metric = trajectoryLabel(trajectoryKey);
    return `${metric} · ${sideName(comparison.a)} vs ${sideName(comparison.b)}`;
  });

  function trajectoryLabel(key: string): string {
    const option = TRAJECTORY_OPTIONS.find((entry) => entry.key === key);
    return option ? t(option.labelKey) : key;
  }

  function breakdownName(row: CompareBreakdownRow): string {
    if (row.category === "popTypes") {
      return comparison?.popTypeNames?.[row.key] || popTypeLabel(row.key, row.name) || row.name;
    }
    if (row.category === "cultures") {
      return comparison?.cultureNames?.[row.key] || row.name || row.key;
    }
    if (row.category === "religions") {
      return comparison?.religionNames?.[row.key] || row.name || row.key;
    }
    return row.name || row.key;
  }

  const societyRows = $derived(
    comparison
      ? comparison.breakdowns.filter((row) => row.category === societyCategory)
      : [],
  );

  const shownSocietyRows = $derived(
    showAllSociety ? societyRows : societyRows.slice(0, 12),
  );

  const filteredProducts = $derived.by((): CompareProductRow[] => {
    if (!comparison) return [];
    const q = productQuery.trim().toLowerCase();
    const rows = comparison.products.filter((product) => {
      if (!q) return true;
      return `${product.name} ${product.displayName} ${categoryLabel(product.category)}`
        .toLowerCase()
        .includes(q);
    });
    return showAllProducts ? rows : rows.slice(0, 12);
  });

  function setSocietyCategory(category: string) {
    societyCategory = category;
  }

  interface WarGroup {
    key: string;
    label: string;
    wars: SnapshotWar[];
  }

  const warGroups = $derived.by((): WarGroup[] => {
    const diff: SnapshotComparison | null = comparison?.snapshotDiff ?? null;
    if (!diff) return [];
    return [
      { key: "started", label: t("compare.wars.started"), wars: diff.warsStarted },
      { key: "ended", label: t("compare.wars.ended"), wars: diff.warsEnded },
      { key: "ongoing", label: t("compare.wars.ongoing"), wars: diff.warsOngoing },
    ].filter((group) => group.wars.length > 0);
  });

  function warCountryName(tag: string): string {
    const diff = comparison?.snapshotDiff;
    if (!diff) return tag;
    for (const country of diff.countries) {
      if (country.tag === tag && country.name) return country.name;
    }
    return tag;
  }
</script>

<div class="compare">
  <div class="head-row">
    <div>
      <h2>{t("compare.title")}</h2>
      <p class="muted small">{t("compare.intro")}</p>
    </div>
    <div class="head-actions">
      <ResetViewButton onreset={resetView} />
      <button
        class="secondary"
        onclick={() => void loadList()}
        disabled={loading || !desktop}
      >
        {loading ? t("app.reading") : t("history.refresh")}
      </button>
    </div>
  </div>

  {#if !desktop}
    <div class="empty-panel">
      <p class="muted">{t("compare.desktopOnly")}</p>
    </div>
  {:else if loading && items.length === 0}
    <div class="empty-panel">
      <p class="muted">{t("compare.loadingList")}</p>
    </div>
  {:else if items.length === 0}
    <div class="empty-panel">
      <h2>{t("compare.empty.title")}</h2>
      <p class="muted">{t("compare.empty.body")}</p>
    </div>
  {:else}
    {#if error}
      <div class="banner error">{error}</div>
    {/if}
    {#if notice}
      <div class="banner">{notice}</div>
    {/if}

    <section class="panel controls-panel">
      <div class="controls-head">
        <div class="mode-switch" role="group" aria-label={t("compare.modeAria")}>
          <button
            type="button"
            class:active={mode === "countries"}
            aria-pressed={mode === "countries"}
            onclick={() => setMode("countries")}
          >
            {t("compare.mode.countries")}
          </button>
          <button
            type="button"
            class:active={mode === "dates"}
            aria-pressed={mode === "dates"}
            onclick={() => setMode("dates")}
          >
            {t("compare.mode.dates")}
          </button>
        </div>
        <div class="controls-actions">
          {#if compareLoading}
            <span class="muted small">{t("compare.comparing")}</span>
          {/if}
          <button class="secondary" onclick={swapSides} title={t("compare.swap")}>
            A ⇄ B
          </button>
          <button class="primary" onclick={triggerCompare} disabled={compareLoading}>
            {compareLoading ? t("compare.comparing") : t("compare.compare")}
          </button>
        </div>
      </div>

      {#if mode === "countries"}
        <div class="control-grid single">
          <label class="field snapshot-field">
            <span class="muted small">{t("compare.snapshot")}</span>
            <select
              value={snapshotAId}
              onchange={(e) => changeSnapshotA((e.currentTarget as HTMLSelectElement).value)}
              aria-label={t("compare.snapshot")}
            >
              {#each items as item (item.id)}
                <option value={item.id}>
                  {item.gameDate} · {item.playerName || item.player} · {formatSaved(item.savedAtMs)}
                </option>
              {/each}
            </select>
          </label>
        </div>
      {:else}
        <div class="control-grid two">
          <div class="side-picker">
            <h4>{t("compare.sideA")}</h4>
            <label class="field">
              <span class="muted small">{t("compare.snapshotA")}</span>
              <select
                value={snapshotAId}
                onchange={(e) => changeSnapshotA((e.currentTarget as HTMLSelectElement).value)}
                aria-label={t("compare.snapshotA")}
              >
                {#each items as item (item.id)}
                  <option value={item.id}>
                    {item.gameDate} · {item.playerName || item.player} · {formatSaved(item.savedAtMs)}
                  </option>
                {/each}
              </select>
            </label>
            <label class="field">
              <span class="muted small">{t("compare.countrySearch")}</span>
              <input
                type="search"
                placeholder={t("compare.countrySearchPlaceholder")}
                bind:value={queryA}
                aria-label={t("compare.countrySearch")}
              />
            </label>
            <label class="field">
              <span class="muted small">{t("compare.countrySelect")}</span>
              <select bind:value={tagA} aria-label={t("compare.countrySelect")}>
                <option value="">{t("compare.world")}</option>
                {#each filteredOptionsA as option (option.tag)}
                  <option value={option.tag}>{option.name} ({option.tag})</option>
                {/each}
              </select>
            </label>
          </div>
          <div class="side-picker">
            <h4>{t("compare.sideB")}</h4>
            <label class="field">
              <span class="muted small">{t("compare.snapshotB")}</span>
              <select
                value={snapshotBId}
                onchange={(e) => changeSnapshotB((e.currentTarget as HTMLSelectElement).value)}
                aria-label={t("compare.snapshotB")}
              >
                {#each items as item (item.id)}
                  <option value={item.id}>
                    {item.gameDate} · {item.playerName || item.player} · {formatSaved(item.savedAtMs)}
                  </option>
                {/each}
              </select>
            </label>
            <label class="field">
              <span class="muted small">{t("compare.countrySearch")}</span>
              <input
                type="search"
                placeholder={t("compare.countrySearchPlaceholder")}
                bind:value={queryB}
                aria-label={t("compare.countrySearch")}
              />
            </label>
            <label class="field">
              <span class="muted small">{t("compare.countrySelect")}</span>
              <select bind:value={tagB} aria-label={t("compare.countrySelect")}>
                <option value="">{t("compare.world")}</option>
                {#each filteredOptionsB as option (option.tag)}
                  <option value={option.tag}>{option.name} ({option.tag})</option>
                {/each}
              </select>
            </label>
          </div>
        </div>
      {/if}

      {#if mode === "countries"}
        <div class="control-grid two">
          <div class="side-picker">
            <h4>{t("compare.sideA")}</h4>
            <label class="field">
              <span class="muted small">{t("compare.countrySearch")}</span>
              <input
                type="search"
                placeholder={t("compare.countrySearchPlaceholder")}
                bind:value={queryA}
                aria-label={t("compare.countrySearch")}
              />
            </label>
            <label class="field">
              <span class="muted small">{t("compare.countrySelect")}</span>
              <select bind:value={tagA} aria-label={t("compare.countrySelect")}>
                {#each filteredOptionsA as option (option.tag)}
                  <option value={option.tag}>{option.name} ({option.tag})</option>
                {:else}
                  <option value="">{t("compare.noMatch")}</option>
                {/each}
              </select>
            </label>
          </div>
          <div class="side-picker">
            <h4>{t("compare.sideB")}</h4>
            <label class="field">
              <span class="muted small">{t("compare.countrySearch")}</span>
              <input
                type="search"
                placeholder={t("compare.countrySearchPlaceholder")}
                bind:value={queryB}
                aria-label={t("compare.countrySearch")}
              />
            </label>
            <label class="field">
              <span class="muted small">{t("compare.countrySelect")}</span>
              <select bind:value={tagB} aria-label={t("compare.countrySelect")}>
                {#each filteredOptionsB as option (option.tag)}
                  <option value={option.tag}>{option.name} ({option.tag})</option>
                {:else}
                  <option value="">{t("compare.noMatch")}</option>
                {/each}
              </select>
            </label>
          </div>
        </div>
      {/if}

      {#if optionsErrorA}
        <p class="banner error">{optionsErrorA}</p>
      {/if}
      {#if mode === "dates" && optionsErrorB}
        <p class="banner error">{optionsErrorB}</p>
      {/if}
      {#if validationHint}
        <p class="muted small hint">{validationHint}</p>
      {/if}
      {#if compareError}
        <p class="banner error">{compareError}</p>
      {/if}
    </section>

    {#if comparison}
      <section class="panel cmp-head">
        <div class="cmp-title">
          <div>
            <h2>{sideName(comparison.a)} ⇄ {sideName(comparison.b)}</h2>
            <p class="muted small">
              {comparison.a.gameDate} → {comparison.b.gameDate}
              {#if comparison.daysElapsed !== null}
                · {t("compare.daysElapsed", {
                  n: comparison.daysElapsed.toLocaleString(localeTag()),
                })}
              {/if}
              {#if comparison.sameSnapshot}
                · {t("compare.sameSnapshot")}
              {/if}
              {#if comparison.sameCountry}
                · {t("compare.sameCountry")}
              {/if}
            </p>
          </div>
        </div>
        <div class="cmp-exports" role="group" aria-label={t("compare.exportAria")}>
          {#each exportOptions as option (option.kind)}
            <button
              class="secondary"
              onclick={() => void exportCmp(option)}
              title={option.kind}
              disabled={exportBusy !== ""}
            >
              {exportBusy === option.kind ? t("compare.exporting") : option.label}
              <small class="muted">.{option.ext}</small>
            </button>
          {/each}
        </div>
      </section>

      {#if !comparison.hasEconomy}
        <p class="warn">{t("compare.noEconomy")}</p>
      {/if}
      {#if comparison.appliedLineages.length > 0}
        <p class="warn">
          {t("compare.lineagesApplied", { list: comparison.appliedLineages.join(", ") })}
        </p>
      {/if}

      <section class="side-cards">
        {#each [comparison.a, comparison.b] as side, index (side.scope + "-" + side.tag + "-" + side.snapshotId + "-" + index)}
          <article class={`side-card ${index === 0 ? "side-a" : "side-b"}`}>
            <div class="side-head">
              <span class="side-letter">{index === 0 ? "A" : "B"}</span>
              {#if sideFlag(side)}
                <Flag tag={sideFlag(side)} width={30} />
              {/if}
              <div class="side-title">
                <strong>{sideName(side)}</strong>
                <span class="muted small">
                  {side.tag} · {side.gameDate} · {side.playerName || side.player}
                </span>
                {#if side.lineage && side.rawTag && side.rawTag !== side.tag}
                  <span class="badge lineage" title={t("compare.side.lineage", {
                    lineage: side.lineage,
                    raw: side.rawTag,
                  })}>
                    {t("compare.side.lineage", { lineage: side.lineage, raw: side.rawTag })}
                  </span>
                {/if}
              </div>
            </div>
            {#if !side.present}
              <p class="muted small">{t("compare.side.notPresent")}</p>
            {:else}
              <div class="side-figures">
                <div>
                  <span class="muted">{t("compare.side.rank")}</span>
                  <strong>{sideRank(side)}</strong>
                </div>
                <div>
                  <span class="muted">{t("compare.side.figure.gdp")}</span>
                  <strong>{formatMoney(side.gdp)}</strong>
                </div>
                <div>
                  <span class="muted">{t("compare.side.figure.gdpReal")}</span>
                  <strong>{formatMoney(side.gdpReal)}</strong>
                </div>
                <div>
                  <span class="muted">{t("compare.side.figure.gdpDeflator")}</span>
                  <strong>{side.gdpDeflator.toLocaleString(localeTag(), { maximumFractionDigits: 1 })}</strong>
                </div>
                <div>
                  <span class="muted">{t("compare.side.figure.population")}</span>
                  <strong>{formatCompact(side.population)}</strong>
                </div>
                <div>
                  <span class="muted">{t("compare.side.figure.gdpPerCapita")}</span>
                  <strong>{formatPerCapita(side.gdpPerCapita)}</strong>
                </div>
                <div>
                  <span class="muted">{t("compare.side.figure.gdpRealPerCapita")}</span>
                  <strong>{formatPerCapita(side.gdpRealPerCapita)}</strong>
                </div>
                <div title={t("economy.sectors.realLabel", { value: formatMoney(side.gdpSectors.rgo.real) })}>
                  <span class="muted">{t("economy.sector.rgo")}</span>
                  <strong>{formatMoney(side.gdpSectors.rgo.nominal)}</strong>
                </div>
                <div title={t("economy.sectors.realLabel", { value: formatMoney(side.gdpSectors.factory.real) })}>
                  <span class="muted">{t("economy.sector.factory")}</span>
                  <strong>{formatMoney(side.gdpSectors.factory.nominal)}</strong>
                </div>
                <div title={t("economy.sectors.realLabel", { value: formatMoney(side.gdpSectors.artisan.real) })}>
                  <span class="muted">{t("economy.sector.artisan")}</span>
                  <strong>{formatMoney(side.gdpSectors.artisan.nominal)}</strong>
                </div>
                <div>
                  <span class="muted">{t("compare.side.figure.literacy")}</span>
                  <strong>{formatSideLiteracy(side.literacy)}</strong>
                </div>
                <div>
                  <span class="muted">{t("compare.side.figure.militancy")}</span>
                  <strong>{formatSideMilitancy(side.militancy)}</strong>
                </div>
                <div>
                  <span class="muted">{t("compare.side.figure.army")}</span>
                  <strong>{formatNumber(side.armyBrigades)}</strong>
                </div>
                <div>
                  <span class="muted">{t("compare.side.figure.navy")}</span>
                  <strong>{formatNumber(side.navyShips)}</strong>
                </div>
              </div>
            {/if}
          </article>
        {/each}
      </section>

      <div class="charts-grid">
        <section class="panel">
          <div class="panel-head">
            <h3>{t("compare.bars.title")}</h3>
          </div>
          <CompareBars
            metrics={comparison.metrics}
            labeler={metricLabel}
            formatter={(metric, value) => formatMetricValue(metric, value)}
            emptyText={t("compare.bars.empty")}
          />
        </section>

        <section class="panel">
          <div class="panel-head">
            <h3>{t("compare.trajectory.title")}</h3>
            <label class="inline-field">
              <span class="muted small">{t("compare.trajectory.metric")}</span>
              <select bind:value={trajectoryKey} aria-label={t("compare.trajectory.metric")}>
                {#each TRAJECTORY_OPTIONS as option (option.key)}
                  <option value={option.key}>{t(option.labelKey)}</option>
                {/each}
              </select>
            </label>
          </div>
          <p class="muted small">{t("compare.trajectory.hint")}</p>
          {#if evoError}
            <p class="banner error">{evoError}</p>
          {:else if evoLoading && !evo}
            <p class="muted small">{t("compare.loadingList")}</p>
          {:else if evo}
            <EvolutionLineChart
              dates={trajectoryDates}
              series={trajectorySeries}
              formatter={formatTrajectoryValue}
              title={trajectoryTitle}
              ariaLabel={t("compare.trajectory.aria")}
              emptyText={t("compare.trajectory.empty")}
              zeroBaseline={trajectoryKey !== "militancy" && trajectoryKey !== "consciousness" && trajectoryKey !== "gdpShare"}
            />
          {:else}
            <p class="muted small">{t("compare.trajectory.empty")}</p>
          {/if}
        </section>
      </div>

      <section class="panel">
        <div class="panel-head">
          <h3>{t("compare.metrics.title")}</h3>
          <ColumnPicker
            columns={metricColumnOptions}
            hidden={metricHiddenColumns}
            ontoggle={(key) => toggleColumn("metric", key)}
          />
        </div>
        <p class="muted small">{t("compare.metrics.note")}</p>
        {#each metricGroups as group (group.group)}
          <div class="metric-group">
            <h4>{group.label}</h4>
            <div class="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th class:col-hidden={metricHiddenColumns.includes("metric")}>{t("compare.col.metric")}</th>
                    <th class="num" class:col-hidden={metricHiddenColumns.includes("a")}>{t("compare.col.a")}</th>
                    <th class="num" class:col-hidden={metricHiddenColumns.includes("b")}>{t("compare.col.b")}</th>
                    <th class="num" class:col-hidden={metricHiddenColumns.includes("delta")}>{t("compare.col.delta")}</th>
                    <th class="num" class:col-hidden={metricHiddenColumns.includes("pct")}>{t("compare.col.pct")}</th>
                    <th class:col-hidden={metricHiddenColumns.includes("better")}>{t("compare.col.better")}</th>
                  </tr>
                </thead>
                <tbody>
                  {#each group.rows as metric (metric.key)}
                    <tr class:better-a={metric.better === "a"} class:better-b={metric.better === "b"}>
                      <td class:col-hidden={metricHiddenColumns.includes("metric")}>{metricLabel(metric.key)}</td>
                      <td class={`num ${metric.better === "a" ? "best" : ""}`} class:col-hidden={metricHiddenColumns.includes("a")}>
                        {formatMetricValue(metric, metric.a)}
                      </td>
                      <td class={`num ${metric.better === "b" ? "best" : ""}`} class:col-hidden={metricHiddenColumns.includes("b")}>
                        {formatMetricValue(metric, metric.b)}
                      </td>
                      <td class={`num ${metric.better === "b" ? "pos" : metric.better === "a" ? "neg" : "muted"}`} class:col-hidden={metricHiddenColumns.includes("delta")}>
                        {formatMetricDelta(metric, metric.delta)}
                      </td>
                      <td class="num muted" class:col-hidden={metricHiddenColumns.includes("pct")}>{signedPercent(metric.pct)}</td>
                      <td class:col-hidden={metricHiddenColumns.includes("better")}>
                        <span class={`better-pill ${metric.better}`}>{betterLabel(metric.better)}</span>
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          </div>
        {/each}
      </section>

      <section class="panel">
        <div class="panel-head">
          <h3>{t("compare.society.title")}</h3>
          <div class="panel-tools">
            <div class="mode-switch" role="group" aria-label={t("compare.society.title")}>
              {#each SOCIETY_TABS as tab (tab.key)}
                <button
                  type="button"
                  class:active={societyCategory === tab.key}
                  aria-pressed={societyCategory === tab.key}
                  onclick={() => setSocietyCategory(tab.key)}
                >
                  {t(tab.labelKey)}
                </button>
              {/each}
            </div>
            <ColumnPicker
              columns={societyColumnOptions}
              hidden={societyHiddenColumns}
              ontoggle={(key) => toggleColumn("society", key)}
            />
          </div>
        </div>
        {#if societyRows.length === 0}
          <p class="muted small">{t("compare.society.empty")}</p>
        {:else}
          <div class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th class:col-hidden={societyHiddenColumns.includes("name")}>{t("compare.society.col.name")}</th>
                  <th class="num" class:col-hidden={societyHiddenColumns.includes("a")}>{t("compare.col.a")}</th>
                  <th class="num" class:col-hidden={societyHiddenColumns.includes("b")}>{t("compare.col.b")}</th>
                  <th class="num" class:col-hidden={societyHiddenColumns.includes("delta")}>{t("compare.society.col.delta")}</th>
                  <th class="num" class:col-hidden={societyHiddenColumns.includes("shareA")}>% A</th>
                  <th class="num" class:col-hidden={societyHiddenColumns.includes("shareB")}>% B</th>
                </tr>
              </thead>
              <tbody>
                {#each shownSocietyRows as row (row.category + "-" + row.key)}
                  <tr>
                    <td class:col-hidden={societyHiddenColumns.includes("name")}>
                      <strong>{breakdownName(row)}</strong>
                      <small class="muted"> {row.key}</small>
                    </td>
                    <td class="num" class:col-hidden={societyHiddenColumns.includes("a")}>{formatNumber(row.a)}</td>
                    <td class="num" class:col-hidden={societyHiddenColumns.includes("b")}>{formatNumber(row.b)}</td>
                    <td class={`num ${row.delta > 0 ? "pos" : row.delta < 0 ? "neg" : "muted"}`} class:col-hidden={societyHiddenColumns.includes("delta")}>
                      {row.delta > 0 ? "+" : row.delta < 0 ? "-" : ""}{formatNumber(Math.abs(row.delta))}
                    </td>
                    <td class="num" class:col-hidden={societyHiddenColumns.includes("shareA")}>{formatPercent(row.aShare, 1)}</td>
                    <td class="num" class:col-hidden={societyHiddenColumns.includes("shareB")}>{formatPercent(row.bShare, 1)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
          {#if societyRows.length > 12}
            <button class="secondary more" onclick={() => (showAllSociety = !showAllSociety)}>
              {showAllSociety
                ? t("compare.society.showFewer")
                : t("compare.society.showAll", { n: societyRows.length })}
            </button>
          {/if}
        {/if}
      </section>

      <section class="panel">
        <div class="panel-head">
          <h3>{t("compare.products.title")}</h3>
          <div class="panel-tools">
            <ColumnPicker
              columns={productColumnOptions}
              hidden={productHiddenColumns}
              ontoggle={(key) => toggleColumn("product", key)}
            />
            <input
              type="search"
              placeholder={t("compare.products.searchPlaceholder")}
              bind:value={productQuery}
              aria-label={t("compare.products.searchAria")}
            />
          </div>
        </div>
        {#if comparison.sameSnapshot}
          <p class="muted small">{t("compare.products.sameSnapshot")}</p>
        {/if}
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th class:col-hidden={productHiddenColumns.includes("product")}>{t("compare.products.col.product")}</th>
                <th class:col-hidden={productHiddenColumns.includes("category")}>{t("compare.products.col.category")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("priceA")}>{t("compare.products.col.priceA")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("priceB")}>{t("compare.products.col.priceB")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("delta")}>{t("compare.products.col.delta")}</th>
                <th class="num" class:col-hidden={productHiddenColumns.includes("pct")}>{t("compare.products.col.pct")}</th>
              </tr>
            </thead>
            <tbody>
              {#each filteredProducts as product (product.name)}
                <tr class:changed={Math.abs(product.priceDelta) > 1e-9}>
                  <td class:col-hidden={productHiddenColumns.includes("product")}>
                    <span class="tag">
                      <ProductIcon name={product.name} />
                      <span>{product.displayName || product.name}</span>
                      <small class="muted">{product.name}</small>
                    </span>
                  </td>
                  <td class:col-hidden={productHiddenColumns.includes("category")}>{categoryLabel(product.category)}</td>
                  <td class="num" class:col-hidden={productHiddenColumns.includes("priceA")}>{formatPrice(product.priceA)}</td>
                  <td class="num" class:col-hidden={productHiddenColumns.includes("priceB")}>{formatPrice(product.priceB)}</td>
                  <td class={`num ${product.priceDelta > 0 ? "pos" : product.priceDelta < 0 ? "neg" : "muted"}`} class:col-hidden={productHiddenColumns.includes("delta")}>
                    {product.priceDelta > 0 ? "+" : product.priceDelta < 0 ? "-" : ""}{formatPrice(Math.abs(product.priceDelta))}
                  </td>
                  <td class={`num ${product.priceDelta > 0 ? "pos" : product.priceDelta < 0 ? "neg" : "muted"}`} class:col-hidden={productHiddenColumns.includes("pct")}>
                    {signedPercent(product.pricePct)}
                  </td>
                </tr>
              {:else}
                <tr>
                  <td colspan="6" class="muted">{t("compare.products.noMatch")}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if comparison.products.length > 12}
          <button class="secondary more" onclick={() => (showAllProducts = !showAllProducts)}>
            {showAllProducts
              ? t("compare.products.showFewer")
              : t("compare.products.showAll", { n: comparison.products.length })}
          </button>
        {/if}
      </section>

      {#if comparison.snapshotDiff && !comparison.sameSnapshot}
        <section class="panel">
          <div class="panel-head">
            <h3>{t("compare.wars.title")}</h3>
          </div>
          {#if warGroups.length === 0}
            <p class="muted small">{t("compare.wars.none")}</p>
          {:else}
            <div class="war-groups">
              {#each warGroups as group (group.key)}
                <div class="war-group">
                  <h4>{group.label} ({group.wars.length})</h4>
                  <ul>
                    {#each group.wars as war (war.name + "-" + war.startDate)}
                      <li>
                        <strong>{war.name}</strong>
                        <span class="muted small">
                          {warCountryName(war.originalAttacker)} vs {warCountryName(war.originalDefender)}
                          {#if war.startDate}· {war.startDate}{/if}
                          {#if war.endDate}→ {war.endDate}{/if}
                        </span>
                      </li>
                    {/each}
                  </ul>
                </div>
              {/each}
            </div>
          {/if}
        </section>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .compare {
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
  .warn {
    margin: 0;
    font-size: 0.8rem;
    color: #e7c97a;
    background: rgba(201, 162, 39, 0.12);
    border: 1px solid rgba(201, 162, 39, 0.35);
    border-radius: 6px;
    padding: 0.4rem 0.65rem;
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
    color: var(--accent-2);
  }
  .controls-panel {
    gap: 0.65rem;
  }
  .controls-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    flex-wrap: wrap;
  }
  .controls-actions {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .mode-switch {
    display: inline-flex;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
  }
  .mode-switch button {
    border: none;
    border-radius: 0;
    background: transparent;
    padding: 0.35rem 0.7rem;
    font-size: 0.8rem;
    color: var(--muted);
  }
  .mode-switch button.active {
    background: rgba(201, 162, 39, 0.2);
    color: var(--text);
  }
  .control-grid {
    display: grid;
    gap: 0.65rem;
  }
  .control-grid.single {
    grid-template-columns: minmax(260px, 560px);
  }
  .control-grid.two {
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
  }
  .side-picker {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    border: 1px solid var(--border);
    border-radius: 7px;
    padding: 0.55rem 0.65rem;
    background: var(--panel-2);
  }
  .side-picker h4 {
    margin: 0;
    font-size: 0.8rem;
    color: var(--accent-2);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    font-size: 0.76rem;
  }
  .field select,
  .field input {
    width: 100%;
    font-size: 0.8rem;
  }
  .inline-field {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.76rem;
  }
  .inline-field select {
    font-size: 0.78rem;
    padding: 0.3rem 0.45rem;
  }
  .hint {
    margin: 0;
  }
  .cmp-head {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
  }
  .cmp-title h2 {
    margin: 0 0 0.15rem;
    font-size: 1.05rem;
  }
  .cmp-exports {
    display: flex;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .side-cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 0.65rem;
  }
  .side-card {
    border: 1px solid var(--border);
    border-left: 4px solid var(--accent-2);
    border-radius: 8px;
    background: var(--panel);
    padding: 0.6rem 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .side-card.side-b {
    border-left-color: var(--accent);
  }
  .side-head {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .side-letter {
    display: inline-grid;
    place-items: center;
    width: 1.45rem;
    height: 1.45rem;
    border-radius: 50%;
    background: var(--accent-2);
    color: #10151c;
    font-weight: 800;
    font-size: 0.78rem;
    flex: none;
  }
  .side-b .side-letter {
    background: var(--accent);
    color: #1a1600;
  }
  .side-title {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    min-width: 0;
  }
  .side-title strong {
    font-size: 0.95rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .side-title .small {
    font-size: 0.74rem;
  }
  .side-figures {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(110px, 1fr));
    gap: 0.35rem 0.6rem;
  }
  .side-figures div {
    display: flex;
    flex-direction: column;
    gap: 0.05rem;
    font-size: 0.74rem;
  }
  .side-figures strong {
    font-size: 0.82rem;
    font-variant-numeric: tabular-nums;
  }
  .charts-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(340px, 1fr));
    gap: 0.75rem;
  }
  .metric-group h4 {
    margin: 0.25rem 0 0.1rem;
    font-size: 0.82rem;
    color: var(--muted);
  }
  .table-wrap {
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  .table-wrap table {
    font-size: 0.8rem;
  }
  .table-wrap th,
  .table-wrap td {
    padding: 0.32rem 0.5rem;
  }
  .metric-group tr.better-a td:first-child {
    box-shadow: inset 3px 0 0 var(--accent-2);
  }
  .metric-group tr.better-b td:first-child {
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .metric-group td.best {
    font-weight: 700;
  }
  .better-pill {
    display: inline-block;
    min-width: 1.4rem;
    text-align: center;
    font-size: 0.7rem;
    font-weight: 700;
    padding: 0.05rem 0.35rem;
    border-radius: 4px;
    background: var(--panel-2);
    color: var(--muted);
  }
  .better-pill.a {
    background: rgba(127, 179, 213, 0.22);
    color: var(--accent-2);
  }
  .better-pill.b {
    background: rgba(201, 162, 39, 0.22);
    color: var(--accent);
  }
  .pos {
    color: #8fd19e;
  }
  .neg {
    color: #ff9c8f;
  }
  .muted {
    color: var(--muted);
  }
  .changed td:first-child {
    box-shadow: inset 3px 0 0 rgba(201, 162, 39, 0.75);
  }
  .more {
    align-self: flex-start;
  }
  .war-groups {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: 0.65rem;
  }
  .war-group {
    border: 1px solid var(--border);
    border-radius: 7px;
    padding: 0.5rem 0.65rem;
    background: var(--panel-2);
  }
  .war-group h4 {
    margin: 0 0 0.3rem;
    font-size: 0.8rem;
    color: var(--accent-2);
  }
  .war-group ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 0.78rem;
  }
  .war-group li {
    display: flex;
    flex-direction: column;
    gap: 0.05rem;
  }
  .empty-panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 1.5rem 1rem;
    text-align: center;
  }
  .empty-panel h2 {
    margin: 0 0 0.3rem;
  }
  .empty-panel p {
    margin: 0;
  }
</style>

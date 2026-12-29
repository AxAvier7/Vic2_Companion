import { untrack } from "svelte";
import type { MapProductMetric, MapViewMode } from "./types";

/**
 * Preferencias de vista por pestaña.
 *
 * Se guardan en `localStorage` con una versión explícita para poder migrar o
 * descartar datos antiguos sin romper la interfaz. Cada campo se valida al
 * leerlo: si el JSON está corrupto o falta un campo, se usa el valor por
 * defecto de esa pestaña.
 */

const KEY = "vic2-companion.viewPrefs.v1";
const VERSION = 1;

export type AppTab =
  | "overview"
  | "country"
  | "wars"
  | "economy"
  | "map"
  | "history"
  | "compare"
  | "evolution"
  | "settings";

export type WarStatusFilter = "all" | "active" | "past";
export type WarSort = "date_desc" | "date_asc" | "losses" | "battles" | "name";

export type EconomyView = "summary" | "spheres" | "countries" | "products";
export type EconomyCountrySort =
  | "rank"
  | "name"
  | "gdp"
  | "gdpReal"
  | "gdpPerCapita"
  | "gdpRealPerCapita"
  | "gdpDeflator"
  | "population"
  | "unemploymentRgo"
  | "unemploymentFactory"
  | "goldIncome"
  | "exported"
  | "imported";
export type EconomyProductSort =
  | "name"
  | "category"
  | "price"
  | "inflation"
  | "supply"
  | "demand"
  | "consumption"
  | "actualSupply"
  | "overproduced"
  | "valueAdded"
  | "valueAddedReal";

export type CompareMode = "countries" | "dates";
export type RankMode = "bars" | "pie";

export const WAR_COLUMN_KEYS = [
  "war",
  "attacker",
  "defender",
  "cb",
  "start",
  "end",
  "battles",
  "losses",
] as const;

export const ECONOMY_COUNTRY_COLUMN_KEYS = [
  "rank",
  "country",
  "sphere",
  "gdp",
  "gdpReal",
  "gdpPerCapita",
  "gdpRealPerCapita",
  "gdpDeflator",
  "population",
  "unemploymentRgo",
  "unemploymentFactory",
  "goldIncome",
  "exported",
  "imported",
] as const;

export const ECONOMY_PRODUCT_COLUMN_KEYS = [
  "product",
  "category",
  "price",
  "basePrice",
  "inflation",
  "trend",
  "supply",
  "demand",
  "maxDemand",
  "consumption",
  "actualSupply",
  "overproduced",
  "valueAdded",
  "valueAddedReal",
] as const;

export const HISTORY_COUNTRY_COLUMN_KEYS = [
  "country",
  "rank",
  "currentGdp",
  "gdpChange",
  "percentChange",
  "currentGdpReal",
  "gdpRealChange",
  "gdpDeflator",
  "gdpRgo",
  "gdpFactory",
  "gdpArtisan",
  "population",
  "gdpPerCapita",
  "gdpRealPerCapita",
] as const;

export const HISTORY_PRODUCT_COLUMN_KEYS = [
  "product",
  "price",
  "priceChange",
  "percentChange",
  "currentInflation",
  "supplyDelta",
  "demandDelta",
  "consumptionDelta",
] as const;

export const HISTORY_WAR_COLUMN_KEYS = [
  "status",
  "war",
  "attacker",
  "defender",
  "startEnd",
  "cb",
  "battles",
  "losses",
] as const;

export const HISTORY_LIST_COLUMN_KEYS = [
  "gameDate",
  "player",
  "saved",
  "gdp",
  "gdpReal",
  "gdpDeflator",
  "population",
  "wars",
  "countriesGoods",
  "mods",
  "actions",
] as const;

export const COMPARE_METRIC_COLUMN_KEYS = [
  "metric",
  "a",
  "b",
  "delta",
  "pct",
  "better",
] as const;

export const COMPARE_SOCIETY_COLUMN_KEYS = [
  "name",
  "a",
  "b",
  "delta",
  "shareA",
  "shareB",
] as const;

export const COMPARE_PRODUCT_COLUMN_KEYS = [
  "product",
  "category",
  "priceA",
  "priceB",
  "delta",
  "pct",
] as const;

export interface AppViewPrefs {
  tab: AppTab;
}

export interface CountryViewPrefs {
  query: string;
  selectedTag: string;
}

export interface WarsViewPrefs {
  query: string;
  status: WarStatusFilter;
  sortBy: WarSort;
  selectedWarKey: string;
  hiddenColumns: string[];
}

export interface EconomyViewPrefs {
  view: EconomyView;
  countryQuery: string;
  countrySort: EconomyCountrySort;
  countryAsc: boolean;
  selectedTag: string;
  productQuery: string;
  productCategory: string;
  productSort: EconomyProductSort;
  productAsc: boolean;
  selectedProduct: string;
  countryHiddenColumns: string[];
  productHiddenColumns: string[];
}

export interface MapViewPrefs {
  viewMode: MapViewMode;
  product: string;
  productCategory: string;
  productMetric: MapProductMetric;
}

export interface HistoryViewPrefs {
  fromId: string;
  toId: string;
  countryQuery: string;
  productQuery: string;
  showAllCountries: boolean;
  showAllProducts: boolean;
  countryHiddenColumns: string[];
  productHiddenColumns: string[];
  warHiddenColumns: string[];
  listHiddenColumns: string[];
}

export interface CompareViewPrefs {
  mode: CompareMode;
  snapshotAId: string;
  snapshotBId: string;
  queryA: string;
  queryB: string;
  tagA: string;
  tagB: string;
  trajectoryKey: string;
  productQuery: string;
  showAllProducts: boolean;
  societyCategory: string;
  showAllSociety: boolean;
  metricHiddenColumns: string[];
  societyHiddenColumns: string[];
  productHiddenColumns: string[];
}

export interface EvolutionViewPrefs {
  selectedTag: string;
  countryQuery: string;
  scanFolder: string;
  saveQuery: string;
  selectedPaths: Record<string, boolean>;
  lineageOpen: boolean;
  rankModes: Record<string, RankMode>;
}

export interface ViewPrefs {
  app: AppViewPrefs;
  country: CountryViewPrefs;
  wars: WarsViewPrefs;
  economy: EconomyViewPrefs;
  map: MapViewPrefs;
  history: HistoryViewPrefs;
  compare: CompareViewPrefs;
  evolution: EvolutionViewPrefs;
}

const APP_TABS: readonly AppTab[] = [
  "overview",
  "country",
  "wars",
  "economy",
  "map",
  "history",
  "compare",
  "evolution",
  "settings",
];
const WAR_STATUSES: readonly WarStatusFilter[] = ["all", "active", "past"];
const WAR_SORTS: readonly WarSort[] = ["date_desc", "date_asc", "losses", "battles", "name"];
const ECONOMY_VIEWS: readonly EconomyView[] = ["summary", "spheres", "countries", "products"];
const ECONOMY_COUNTRY_SORTS: readonly EconomyCountrySort[] = [
  "rank",
  "name",
  "gdp",
  "gdpReal",
  "gdpPerCapita",
  "gdpRealPerCapita",
  "gdpDeflator",
  "population",
  "unemploymentRgo",
  "unemploymentFactory",
  "goldIncome",
  "exported",
  "imported",
];
const ECONOMY_PRODUCT_SORTS: readonly EconomyProductSort[] = [
  "name",
  "category",
  "price",
  "inflation",
  "supply",
  "demand",
  "consumption",
  "actualSupply",
  "overproduced",
  "valueAdded",
  "valueAddedReal",
];
const MAP_VIEW_MODES: readonly MapViewMode[] = [
  "political",
  "provinces",
  "states",
  "spheres",
  "dependencies",
  "gdp",
  "gdpReal",
  "gdpRealPerCapita",
  "gdpDeflator",
  "gdpRgo",
  "gdpFactory",
  "gdpArtisan",
  "gdpPerCapita",
  "product",
  "productMain",
  "goldIncome",
  "exports",
  "imports",
  "tradeBalance",
  "unemployment",
  "industryShare",
  "wagesRgo",
  "wagesFactory",
  "population",
  "density",
  "literacy",
  "militancy",
  "consciousness",
  "culture",
  "religion",
  "popType",
];
const MAP_PRODUCT_METRICS: readonly MapProductMetric[] = ["production", "netExport"];
const MAP_PRODUCT_CATEGORIES = [
  "all",
  "military_goods",
  "raw_material_goods",
  "industrial_goods",
  "consumer_goods",
] as const;
const COMPARE_MODES: readonly CompareMode[] = ["countries", "dates"];
const RANK_MODES: readonly RankMode[] = ["bars", "pie"];
const RANK_KEYS = ["gdp", "population", "army", "navy"] as const;
const TRAJECTORY_KEYS = [
  "gdp",
  "gdpReal",
  "gdpPerCapita",
  "gdpRealPerCapita",
  "gdpDeflator",
  "gdpShare",
  "population",
  "exports",
  "imports",
  "goldIncome",
  "literacy",
  "militancy",
  "consciousness",
  "armyBrigades",
  "armyStrength",
  "navyShips",
  "navyStrength",
] as const;
const SOCIETY_CATEGORIES = ["popTypes", "cultures", "religions"] as const;

function defaultAppPrefs(): AppViewPrefs {
  return { tab: "overview" };
}

function defaultCountryPrefs(): CountryViewPrefs {
  return { query: "", selectedTag: "" };
}

function defaultWarsPrefs(): WarsViewPrefs {
  return {
    query: "",
    status: "all",
    sortBy: "date_desc",
    selectedWarKey: "",
    hiddenColumns: [],
  };
}

function defaultEconomyPrefs(): EconomyViewPrefs {
  return {
    view: "summary",
    countryQuery: "",
    countrySort: "rank",
    countryAsc: true,
    selectedTag: "",
    productQuery: "",
    productCategory: "all",
    productSort: "name",
    productAsc: true,
    selectedProduct: "",
    countryHiddenColumns: [],
    productHiddenColumns: [],
  };
}

function defaultMapPrefs(): MapViewPrefs {
  return { viewMode: "political", product: "", productCategory: "all", productMetric: "production" };
}

function defaultHistoryPrefs(): HistoryViewPrefs {
  return {
    fromId: "",
    toId: "",
    countryQuery: "",
    productQuery: "",
    showAllCountries: false,
    showAllProducts: false,
    countryHiddenColumns: [],
    productHiddenColumns: [],
    warHiddenColumns: [],
    listHiddenColumns: [],
  };
}

function defaultComparePrefs(): CompareViewPrefs {
  return {
    mode: "countries",
    snapshotAId: "",
    snapshotBId: "",
    queryA: "",
    queryB: "",
    tagA: "",
    tagB: "",
    trajectoryKey: "gdp",
    productQuery: "",
    showAllProducts: false,
    societyCategory: "popTypes",
    showAllSociety: false,
    metricHiddenColumns: [],
    societyHiddenColumns: [],
    productHiddenColumns: [],
  };
}

function defaultEvolutionPrefs(): EvolutionViewPrefs {
  return {
    selectedTag: "",
    countryQuery: "",
    scanFolder: "",
    saveQuery: "",
    selectedPaths: {},
    lineageOpen: false,
    rankModes: {},
  };
}

function defaultViewPrefs(): ViewPrefs {
  return {
    app: defaultAppPrefs(),
    country: defaultCountryPrefs(),
    wars: defaultWarsPrefs(),
    economy: defaultEconomyPrefs(),
    map: defaultMapPrefs(),
    history: defaultHistoryPrefs(),
    compare: defaultComparePrefs(),
    evolution: defaultEvolutionPrefs(),
  };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function readString(value: unknown, fallback = ""): string {
  return typeof value === "string" ? value : fallback;
}

function readBoolean(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback;
}

function readEnum<T extends string>(
  value: unknown,
  allowed: readonly T[],
  fallback: T,
): T {
  return typeof value === "string" && (allowed as readonly string[]).includes(value)
    ? (value as T)
    : fallback;
}

function readStringList(value: unknown, allowed: readonly string[]): string[] {
  if (!Array.isArray(value)) return [];
  const allowedSet = new Set(allowed);
  const out: string[] = [];
  for (const item of value) {
    if (typeof item === "string" && allowedSet.has(item) && !out.includes(item)) {
      out.push(item);
      if (out.length >= allowedSet.size) break;
    }
  }
  return out;
}

function readBooleanRecord(value: unknown): Record<string, boolean> {
  if (!isRecord(value)) return {};
  const out: Record<string, boolean> = {};
  let count = 0;
  for (const [key, enabled] of Object.entries(value)) {
    if (enabled === true && key) {
      out[key] = true;
      count++;
      if (count >= 5000) break;
    }
  }
  return out;
}

function readRankModes(value: unknown): Record<string, RankMode> {
  if (!isRecord(value)) return {};
  const out: Record<string, RankMode> = {};
  for (const key of RANK_KEYS) {
    if (value[key] === "bars" || value[key] === "pie") {
      out[key] = value[key];
    }
  }
  return out;
}

function readAppPrefs(value: unknown): AppViewPrefs {
  const fallback = defaultAppPrefs();
  if (!isRecord(value)) return fallback;
  return {
    tab: readEnum(value.tab, APP_TABS, fallback.tab),
  };
}

function readCountryPrefs(value: unknown): CountryViewPrefs {
  const fallback = defaultCountryPrefs();
  if (!isRecord(value)) return fallback;
  return {
    query: readString(value.query),
    selectedTag: readString(value.selectedTag),
  };
}

function readWarsPrefs(value: unknown): WarsViewPrefs {
  const fallback = defaultWarsPrefs();
  if (!isRecord(value)) return fallback;
  return {
    query: readString(value.query),
    status: readEnum(value.status, WAR_STATUSES, fallback.status),
    sortBy: readEnum(value.sortBy, WAR_SORTS, fallback.sortBy),
    selectedWarKey: readString(value.selectedWarKey),
    hiddenColumns: readStringList(value.hiddenColumns, WAR_COLUMN_KEYS),
  };
}

function readEconomyPrefs(value: unknown): EconomyViewPrefs {
  const fallback = defaultEconomyPrefs();
  if (!isRecord(value)) return fallback;
  return {
    view: readEnum(value.view, ECONOMY_VIEWS, fallback.view),
    countryQuery: readString(value.countryQuery),
    countrySort: readEnum(value.countrySort, ECONOMY_COUNTRY_SORTS, fallback.countrySort),
    countryAsc: readBoolean(value.countryAsc, fallback.countryAsc),
    selectedTag: readString(value.selectedTag),
    productQuery: readString(value.productQuery),
    productCategory: readString(value.productCategory, fallback.productCategory),
    productSort: readEnum(value.productSort, ECONOMY_PRODUCT_SORTS, fallback.productSort),
    productAsc: readBoolean(value.productAsc, fallback.productAsc),
    selectedProduct: readString(value.selectedProduct),
    countryHiddenColumns: readStringList(
      value.countryHiddenColumns,
      ECONOMY_COUNTRY_COLUMN_KEYS,
    ),
    productHiddenColumns: readStringList(
      value.productHiddenColumns,
      ECONOMY_PRODUCT_COLUMN_KEYS,
    ),
  };
}

function readMapPrefs(value: unknown): MapViewPrefs {
  const fallback = defaultMapPrefs();
  if (!isRecord(value)) return fallback;
  return {
    viewMode: readEnum(value.viewMode, MAP_VIEW_MODES, fallback.viewMode),
    product: readString(value.product),
    productCategory: readEnum(value.productCategory, MAP_PRODUCT_CATEGORIES, "all"),
    productMetric: readEnum(value.productMetric, MAP_PRODUCT_METRICS, fallback.productMetric),
  };
}

function readHistoryPrefs(value: unknown): HistoryViewPrefs {
  const fallback = defaultHistoryPrefs();
  if (!isRecord(value)) return fallback;
  return {
    fromId: readString(value.fromId),
    toId: readString(value.toId),
    countryQuery: readString(value.countryQuery),
    productQuery: readString(value.productQuery),
    showAllCountries: readBoolean(value.showAllCountries, fallback.showAllCountries),
    showAllProducts: readBoolean(value.showAllProducts, fallback.showAllProducts),
    countryHiddenColumns: readStringList(
      value.countryHiddenColumns,
      HISTORY_COUNTRY_COLUMN_KEYS,
    ),
    productHiddenColumns: readStringList(
      value.productHiddenColumns,
      HISTORY_PRODUCT_COLUMN_KEYS,
    ),
    warHiddenColumns: readStringList(value.warHiddenColumns, HISTORY_WAR_COLUMN_KEYS),
    listHiddenColumns: readStringList(value.listHiddenColumns, HISTORY_LIST_COLUMN_KEYS),
  };
}

function readComparePrefs(value: unknown): CompareViewPrefs {
  const fallback = defaultComparePrefs();
  if (!isRecord(value)) return fallback;
  return {
    mode: readEnum(value.mode, COMPARE_MODES, fallback.mode),
    snapshotAId: readString(value.snapshotAId),
    snapshotBId: readString(value.snapshotBId),
    queryA: readString(value.queryA),
    queryB: readString(value.queryB),
    tagA: readString(value.tagA),
    tagB: readString(value.tagB),
    trajectoryKey: readEnum(value.trajectoryKey, TRAJECTORY_KEYS, fallback.trajectoryKey),
    productQuery: readString(value.productQuery),
    showAllProducts: readBoolean(value.showAllProducts, fallback.showAllProducts),
    societyCategory: readEnum(
      value.societyCategory,
      SOCIETY_CATEGORIES,
      fallback.societyCategory,
    ),
    showAllSociety: readBoolean(value.showAllSociety, fallback.showAllSociety),
    metricHiddenColumns: readStringList(
      value.metricHiddenColumns,
      COMPARE_METRIC_COLUMN_KEYS,
    ),
    societyHiddenColumns: readStringList(
      value.societyHiddenColumns,
      COMPARE_SOCIETY_COLUMN_KEYS,
    ),
    productHiddenColumns: readStringList(
      value.productHiddenColumns,
      COMPARE_PRODUCT_COLUMN_KEYS,
    ),
  };
}

function readEvolutionPrefs(value: unknown): EvolutionViewPrefs {
  const fallback = defaultEvolutionPrefs();
  if (!isRecord(value)) return fallback;
  return {
    selectedTag: readString(value.selectedTag),
    countryQuery: readString(value.countryQuery),
    scanFolder: readString(value.scanFolder),
    saveQuery: readString(value.saveQuery),
    selectedPaths: readBooleanRecord(value.selectedPaths),
    lineageOpen: readBoolean(value.lineageOpen, fallback.lineageOpen),
    rankModes: readRankModes(value.rankModes),
  };
}

function readStored(): unknown {
  if (typeof localStorage === "undefined") return null;
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    if (!isRecord(parsed) || parsed.version !== VERSION) return null;
    return parsed;
  } catch {
    return null;
  }
}

function readPrefs(): ViewPrefs {
  const stored = readStored();
  if (!isRecord(stored)) return defaultViewPrefs();
  return {
    app: readAppPrefs(stored.app),
    country: readCountryPrefs(stored.country),
    wars: readWarsPrefs(stored.wars),
    economy: readEconomyPrefs(stored.economy),
    map: readMapPrefs(stored.map),
    history: readHistoryPrefs(stored.history),
    compare: readComparePrefs(stored.compare),
    evolution: readEvolutionPrefs(stored.evolution),
  };
}

export const prefs = $state<ViewPrefs>(readPrefs());

/** Copia plana que además registra las dependencias reactivas al serializar. */
export function viewPrefsSnapshot(): ViewPrefs {
  const p = prefs;
  return {
    app: { tab: p.app.tab },
    country: { query: p.country.query, selectedTag: p.country.selectedTag },
    wars: {
      query: p.wars.query,
      status: p.wars.status,
      sortBy: p.wars.sortBy,
      selectedWarKey: p.wars.selectedWarKey,
      hiddenColumns: [...p.wars.hiddenColumns],
    },
    economy: {
      view: p.economy.view,
      countryQuery: p.economy.countryQuery,
      countrySort: p.economy.countrySort,
      countryAsc: p.economy.countryAsc,
      selectedTag: p.economy.selectedTag,
      productQuery: p.economy.productQuery,
      productCategory: p.economy.productCategory,
      productSort: p.economy.productSort,
      productAsc: p.economy.productAsc,
      selectedProduct: p.economy.selectedProduct,
      countryHiddenColumns: [...p.economy.countryHiddenColumns],
      productHiddenColumns: [...p.economy.productHiddenColumns],
    },
    map: {
      viewMode: p.map.viewMode,
      product: p.map.product,
      productCategory: p.map.productCategory,
      productMetric: p.map.productMetric,
    },
    history: {
      fromId: p.history.fromId,
      toId: p.history.toId,
      countryQuery: p.history.countryQuery,
      productQuery: p.history.productQuery,
      showAllCountries: p.history.showAllCountries,
      showAllProducts: p.history.showAllProducts,
      countryHiddenColumns: [...p.history.countryHiddenColumns],
      productHiddenColumns: [...p.history.productHiddenColumns],
      warHiddenColumns: [...p.history.warHiddenColumns],
      listHiddenColumns: [...p.history.listHiddenColumns],
    },
    compare: {
      mode: p.compare.mode,
      snapshotAId: p.compare.snapshotAId,
      snapshotBId: p.compare.snapshotBId,
      queryA: p.compare.queryA,
      queryB: p.compare.queryB,
      tagA: p.compare.tagA,
      tagB: p.compare.tagB,
      trajectoryKey: p.compare.trajectoryKey,
      productQuery: p.compare.productQuery,
      showAllProducts: p.compare.showAllProducts,
      societyCategory: p.compare.societyCategory,
      showAllSociety: p.compare.showAllSociety,
      metricHiddenColumns: [...p.compare.metricHiddenColumns],
      societyHiddenColumns: [...p.compare.societyHiddenColumns],
      productHiddenColumns: [...p.compare.productHiddenColumns],
    },
    evolution: {
      selectedTag: p.evolution.selectedTag,
      countryQuery: p.evolution.countryQuery,
      scanFolder: p.evolution.scanFolder,
      saveQuery: p.evolution.saveQuery,
      selectedPaths: { ...p.evolution.selectedPaths },
      lineageOpen: p.evolution.lineageOpen,
      rankModes: { ...p.evolution.rankModes },
    },
  };
}

export function persistViewPrefs() {
  if (typeof localStorage === "undefined") return;
  try {
    const snapshot = untrack(viewPrefsSnapshot);
    localStorage.setItem(KEY, JSON.stringify({ version: VERSION, ...snapshot }));
  } catch {
    // Private mode or quota errors are not critical.
  }
}

/** Alterna una columna sin dejar la tabla sin columnas visibles. */
export function toggleHiddenColumn(
  current: readonly string[],
  key: string,
  allKeys: readonly string[],
): string[] {
  if (current.includes(key)) return current.filter((item) => item !== key);
  if (current.length >= allKeys.length - 1) return [...current];
  return [...current, key];
}

/** Restablece las preferencias de todas las pestañas sin cambiar la pestaña activa. */
export function resetAllViewPrefs() {
  Object.assign(prefs.app, defaultAppPrefs());
  Object.assign(prefs.country, defaultCountryPrefs());
  Object.assign(prefs.wars, defaultWarsPrefs());
  Object.assign(prefs.economy, defaultEconomyPrefs());
  Object.assign(prefs.map, defaultMapPrefs());
  Object.assign(prefs.history, defaultHistoryPrefs());
  Object.assign(prefs.compare, defaultComparePrefs());
  Object.assign(prefs.evolution, defaultEvolutionPrefs());
}

export { RANK_MODES };

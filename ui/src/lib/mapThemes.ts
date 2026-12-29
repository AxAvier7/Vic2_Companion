/**
 * Thematic definitions for the world map: colours per province, legends,
 * formatted values and tooltip rows for diplomatic, economic and social maps.
 *
 * Everything here is derived from the loaded map metadata, the raster pixel
 * counts and the economy context. Zero or missing values are rendered in the
 * neutral "no data" grey.
 */
import type {
  EconomyContext,
  EconomyCountry,
  EconomyProduct,
  MapMetadata,
  MapProductMetric,
  MapProvince,
  MapViewMode,
} from "./types";
import {
  categoryLabel,
  formatCompact,
  formatMoney,
  formatPerCapita,
  formatPercent,
} from "./economy";
import { prettyId } from "./format";
import { localeTag, popTypeLabel, t } from "./i18n.svelte";
import {
  UNOWNED,
  blendColor,
  hashColor,
  provinceColor,
  stateColor,
  type Rgb,
} from "./mapColors";

export type MapThemeCategory = "base" | "diplomatic" | "economic" | "social";

export const NO_DATA: Rgb = [64, 68, 76];

export const MAP_CATEGORY_ORDER: readonly MapThemeCategory[] = [
  "base",
  "diplomatic",
  "economic",
  "social",
];

export const MAP_THEMES_BY_CATEGORY: Record<MapThemeCategory, readonly MapViewMode[]> = {
  base: ["political", "provinces", "states"],
  diplomatic: ["spheres", "dependencies"],
  economic: [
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
  ],
  social: [
    "population",
    "density",
    "literacy",
    "militancy",
    "consciousness",
    "culture",
    "religion",
    "popType",
  ],
};

export const MAP_PRODUCT_CATEGORIES: readonly string[] = [
  "all",
  "military_goods",
  "raw_material_goods",
  "industrial_goods",
  "consumer_goods",
];

export function categoryOfMode(mode: MapViewMode): MapThemeCategory {
  for (const category of MAP_CATEGORY_ORDER) {
    if (MAP_THEMES_BY_CATEGORY[category].includes(mode)) return category;
  }
  return "base";
}

export function isThematicMode(mode: MapViewMode): boolean {
  return categoryOfMode(mode) !== "base";
}

export function modeNeedsEconomy(mode: MapViewMode): boolean {
  if (!isThematicMode(mode)) return false;
  return mode !== "population" && mode !== "density";
}

export function mapCategoryLabel(category: MapThemeCategory): string {
  switch (category) {
    case "diplomatic":
      return t("map.cat.diplomatic");
    case "economic":
      return t("map.cat.economic");
    case "social":
      return t("map.cat.social");
    default:
      return t("map.cat.base");
  }
}

export function themeLabel(mode: MapViewMode): string {
  switch (mode) {
    case "political":
      return t("map.viewPolitical");
    case "provinces":
      return t("map.viewProvinces");
    case "states":
      return t("map.viewStates");
    case "spheres":
      return t("map.theme.spheres");
    case "dependencies":
      return t("map.theme.dependencies");
    case "gdp":
      return t("map.theme.gdp");
    case "gdpReal":
      return t("map.theme.gdpReal");
    case "gdpRealPerCapita":
      return t("map.theme.gdpRealPerCapita");
    case "gdpDeflator":
      return t("map.theme.gdpDeflator");
    case "gdpRgo":
      return t("map.theme.gdpRgo");
    case "gdpFactory":
      return t("map.theme.gdpFactory");
    case "gdpArtisan":
      return t("map.theme.gdpArtisan");
    case "gdpPerCapita":
      return t("map.theme.gdpPerCapita");
    case "product":
      return t("map.theme.product");
    case "productMain":
      return t("map.theme.productMain");
    case "goldIncome":
      return t("map.theme.goldIncome");
    case "exports":
      return t("map.theme.exports");
    case "imports":
      return t("map.theme.imports");
    case "tradeBalance":
      return t("map.theme.tradeBalance");
    case "unemployment":
      return t("map.theme.unemployment");
    case "industryShare":
      return t("map.theme.industryShare");
    case "wagesRgo":
      return t("map.theme.wagesRgo");
    case "wagesFactory":
      return t("map.theme.wagesFactory");
    case "population":
      return t("map.theme.population");
    case "density":
      return t("map.theme.density");
    case "literacy":
      return t("map.theme.literacy");
    case "militancy":
      return t("map.theme.militancy");
    case "consciousness":
      return t("map.theme.consciousness");
    case "culture":
      return t("map.theme.culture");
    case "religion":
      return t("map.theme.religion");
    case "popType":
      return t("map.theme.popType");
    default:
      return t("map.viewPolitical");
  }
}

export function productMetricLabel(metric: MapProductMetric): string {
  return metric === "netExport"
    ? t("map.productMetric.netExport")
    : t("map.productMetric.production");
}

export interface MapThemeTooltipRow {
  label: string;
  value: string;
}

export interface MapLegendStep {
  color: Rgb;
  label: string;
}

export interface MapLegendSwatch {
  key: string;
  color: Rgb;
  label: string;
  detail?: string;
}

export interface MapLegend {
  kind: "swatches" | "scale" | "diverging";
  swatches: MapLegendSwatch[];
  steps: MapLegendStep[];
  lowLabel: string;
  highLabel: string;
  note: string;
}

export interface MapThemeInput {
  metadata: MapMetadata;
  economy: EconomyContext | null;
  mode: MapViewMode;
  selectedProduct: string;
  productCategory: string;
  productMetric: MapProductMetric;
  pixelCounts: Uint32Array | null;
}

export interface MapThemeData {
  mode: MapViewMode;
  title: string;
  isThematic: boolean;
  showCountryBorders: boolean;
  needsEconomy: boolean;
  legend: MapLegend;
  provinceColors: Map<number, Rgb>;
  countryColors: Map<string, Rgb>;
  countryValueText: Map<string, string>;
  provinceRows: (province: MapProvince) => MapThemeTooltipRow[];
  countryRows: (tag: string) => MapThemeTooltipRow[];
  /** Country tags hatched on the map (puppets and substates in the spheres map). */
  dependentTags: Set<string>;
  /** Whether the shared grey "no data" swatch should be appended to the legend. */
  showNoDataLegend: boolean;
}

// ---------------------------------------------------------------------------
// Formatting helpers
// ---------------------------------------------------------------------------

function decimal(value: number, digits = 2): string {
  if (!Number.isFinite(value)) return "-";
  return value.toLocaleString(localeTag(), { maximumFractionDigits: digits });
}

function formatUnits(value: number): string {
  return t("economy.unitsValue", { value: formatCompact(value) });
}

function formatSignedUnits(value: number): string {
  const body = formatCompact(value);
  const signed = value > 0 ? `+${body}` : body;
  return t("economy.unitsValue", { value: signed });
}

function formatSignedMoney(value: number): string {
  const body = formatMoney(value);
  return value > 0 ? `+${body}` : body;
}

function formatDensity(value: number): string {
  return t("map.unitPeoplePerPixel", { value: decimal(value, 2) });
}

function formatValueOfTen(value: number): string {
  return t("country.society.valueOfTen", { value: decimal(value, 2) });
}

function membersLabel(n: number): string {
  return n === 1 ? t("economy.members.one") : t("economy.members.many", { n });
}

// ---------------------------------------------------------------------------
// Colour ramps and scales
// ---------------------------------------------------------------------------

const INFERNO_STOPS: Rgb[] = [
  [55, 30, 94],
  [110, 36, 113],
  [178, 55, 114],
  [236, 93, 78],
  [250, 158, 62],
  [250, 240, 150],
];

function sampleRamp(stops: Rgb[], tValue: number): Rgb {
  const clamped = Math.min(1, Math.max(0, tValue));
  const pos = clamped * (stops.length - 1);
  const index = Math.min(stops.length - 2, Math.floor(pos));
  const fraction = pos - index;
  return blendColor(stops[index], stops[index + 1], fraction);
}

function infernoRamp(value: number): Rgb {
  return sampleRamp(INFERNO_STOPS, value);
}

function luminance(color: Rgb): number {
  return 0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2];
}

function ensureLight(color: Rgb, minLuminance = 190): Rgb {
  let out = color;
  let amount = 0.2;
  while (luminance(out) < minLuminance && amount <= 1) {
    out = blendColor(color, [255, 252, 240], amount);
    amount += 0.2;
  }
  return out;
}

function productRamp(productColor: Rgb): (value: number) => Rgb {
  const low = blendColor(productColor, [28, 30, 38], 0.78);
  const mid = productColor;
  const high = ensureLight(blendColor(productColor, [255, 252, 240], 0.35));
  const stops: Rgb[] = [low, mid, high];
  return (value: number) => sampleRamp(stops, value);
}

function quantile(sorted: number[], p: number): number {
  if (sorted.length === 0) return 0;
  const pos = (sorted.length - 1) * p;
  const base = Math.floor(pos);
  const rest = pos - base;
  const next = sorted[base + 1];
  return next !== undefined ? sorted[base] + rest * (next - sorted[base]) : sorted[base];
}

interface ScaleResult {
  colorFor(value: number): Rgb | null;
  steps: MapLegendStep[];
  hasData: boolean;
}

function emptyScale(): ScaleResult {
  return { colorFor: () => null, steps: [], hasData: false };
}

function finalizeSequential(
  cuts: number[],
  ramp: (value: number) => Rgb,
  format: (value: number) => string,
  singleLabel?: string,
): ScaleResult {
  const binCount = cuts.length + 1;
  const colors: Rgb[] = [];
  for (let index = 0; index < binCount; index++) {
    colors.push(ramp((index + 0.5) / binCount));
  }
  let steps: MapLegendStep[];
  if (singleLabel !== undefined) {
    steps = [{ color: colors[0], label: singleLabel }];
  } else {
    steps = colors.map((color, index) => {
      let label: string;
      if (index === 0) {
        label = `≤ ${format(cuts[0])}`;
      } else if (index === binCount - 1) {
        label = `> ${format(cuts[cuts.length - 1])}`;
      } else {
        label = `${format(cuts[index - 1])} – ${format(cuts[index])}`;
      }
      return { color, label };
    });
  }
  const colorFor = (value: number): Rgb | null => {
    if (!Number.isFinite(value) || value <= 0) return null;
    let index = 0;
    while (index < cuts.length && value > cuts[index]) index++;
    return colors[Math.min(index, colors.length - 1)];
  };
  return { colorFor, steps, hasData: true };
}

function buildSequentialScale(
  values: number[],
  format: (value: number) => string,
  opts: {
    mode: "quantile" | "fixed";
    fixedMin?: number;
    fixedMax?: number;
    bins?: number;
    ramp?: (value: number) => Rgb;
  },
): ScaleResult {
  const ramp = opts.ramp ?? infernoRamp;
  const valid = values.filter((value) => Number.isFinite(value) && value > 0);

  if (opts.mode === "quantile") {
    if (valid.length === 0) return emptyScale();
    const sorted = [...valid].sort((a, b) => a - b);
    const min = sorted[0];
    const max = sorted[sorted.length - 1];
    if (min === max) {
      const color = ramp(0.7);
      return {
        colorFor: (value) => (Number.isFinite(value) && value > 0 ? color : null),
        steps: [{ color, label: format(min) }],
        hasData: true,
      };
    }
    const binCount = opts.bins ?? 6;
    const cuts: number[] = [];
    for (let index = 1; index < binCount; index++) {
      const cut = quantile(sorted, index / binCount);
      if (cuts.length === 0 || cut > cuts[cuts.length - 1]) cuts.push(cut);
    }
    return finalizeSequential(cuts, ramp, format);
  }

  const min = opts.fixedMin ?? 0;
  const max = opts.fixedMax ?? 100;
  const binCount = opts.bins ?? 5;
  const cuts: number[] = [];
  if (max > min) {
    for (let index = 1; index < binCount; index++) {
      cuts.push(min + ((max - min) * index) / binCount);
    }
  }
  return finalizeSequential(cuts, ramp, format, max > min ? undefined : format(min));
}

function buildDivergingScale(
  values: number[],
  format: (value: number) => string,
): ScaleResult {
  const finite = values.filter((value) => Number.isFinite(value) && value !== 0);
  if (finite.length === 0) return emptyScale();
  let maxAbs = 0;
  for (const value of finite) maxAbs = Math.max(maxAbs, Math.abs(value));
  if (!(maxAbs > 0)) return emptyScale();
  const third = maxAbs / 3;
  const twoThirds = (maxAbs * 2) / 3;
  const negColors: Rgb[] = [
    [118, 64, 70],
    [181, 80, 70],
    [232, 106, 78],
  ];
  const posColors: Rgb[] = [
    [49, 92, 72],
    [84, 151, 92],
    [156, 214, 109],
  ];
  const steps: MapLegendStep[] = [
    { color: negColors[2], label: `≤ ${format(-twoThirds)}` },
    { color: negColors[1], label: `${format(-twoThirds)} – ${format(-third)}` },
    { color: negColors[0], label: `${format(-third)} – ${format(0)}` },
    { color: posColors[0], label: `${format(0)} – ${format(third)}` },
    { color: posColors[1], label: `${format(third)} – ${format(twoThirds)}` },
    { color: posColors[2], label: `> ${format(twoThirds)}` },
  ];
  const colorFor = (value: number): Rgb | null => {
    if (!Number.isFinite(value) || value === 0) return null;
    const magnitude = Math.abs(value);
    const tier = magnitude <= third ? 0 : magnitude <= twoThirds ? 1 : 2;
    return value < 0 ? negColors[tier] : posColors[tier];
  };
  return { colorFor, steps, hasData: true };
}

// ---------------------------------------------------------------------------
// Theme builders
// ---------------------------------------------------------------------------

function baseTheme(
  mode: MapViewMode,
  meta: MapMetadata,
  landProvinces: MapProvince[],
  countryByTag: Map<string, MapMetadata["countries"][number]>,
  stateById: Map<string, { id: string; name: string }>,
): MapThemeData {
  const provinceColors = new Map<number, Rgb>();
  const countryColors = new Map<string, Rgb>();
  for (const country of meta.countries) countryColors.set(country.tag, country.color);
  for (const province of landProvinces) {
    if (mode === "political") {
      const country = province.owner ? countryByTag.get(province.owner) : undefined;
      provinceColors.set(province.id, country ? country.color : UNOWNED);
    } else if (mode === "provinces") {
      provinceColors.set(province.id, provinceColor(province.id, province.name));
    } else {
      const state = province.state ? stateById.get(province.state) : undefined;
      provinceColors.set(
        province.id,
        state ? stateColor(state.id, state.name) : provinceColor(province.id, province.name),
      );
    }
  }
  return {
    mode,
    title: themeLabel(mode),
    isThematic: false,
    showCountryBorders: mode === "political",
    needsEconomy: false,
    legend: {
      kind: "swatches",
      swatches: [],
      steps: [],
      lowLabel: "",
      highLabel: "",
      note: "",
    },
    provinceColors,
    countryColors,
    countryValueText: new Map(),
    provinceRows: () => [],
    countryRows: () => [],
    dependentTags: new Set(),
    showNoDataLegend: false,
  };
}

function noDataTheme(
  mode: MapViewMode,
  title: string,
  note: string,
  meta: MapMetadata,
  landProvinces: MapProvince[],
  needsEconomy: boolean,
): MapThemeData {
  const provinceColors = new Map<number, Rgb>();
  for (const province of landProvinces) provinceColors.set(province.id, NO_DATA);
  const countryColors = new Map<string, Rgb>();
  const countryValueText = new Map<string, string>();
  for (const country of meta.countries) {
    countryColors.set(country.tag, NO_DATA);
    countryValueText.set(country.tag, t("map.noData"));
  }
  return {
    mode,
    title,
    isThematic: true,
    showCountryBorders: true,
    needsEconomy,
    legend: {
      kind: "swatches",
      swatches: [{ key: "nodata", color: NO_DATA, label: t("map.noData") }],
      steps: [],
      lowLabel: "",
      highLabel: "",
      note,
    },
    provinceColors,
    countryColors,
    countryValueText,
    provinceRows: () => [],
    countryRows: () => [],
    dependentTags: new Set(),
    showNoDataLegend: false,
  };
}

function paintProvincesFromCountries(
  landProvinces: MapProvince[],
  countryColors: Map<string, Rgb>,
): Map<number, Rgb> {
  const provinceColors = new Map<number, Rgb>();
  for (const province of landProvinces) {
    const color = province.owner ? countryColors.get(province.owner) : undefined;
    provinceColors.set(province.id, color ?? NO_DATA);
  }
  return provinceColors;
}

interface QuantitativeThemeArgs {
  mode: MapViewMode;
  title: string;
  meta: MapMetadata;
  economyByTag: Map<string, EconomyCountry>;
  visibleEco: EconomyCountry[];
  landProvinces: MapProvince[];
  legendNote: string;
  metricLabel: string;
  metric: (country: EconomyCountry) => number | null;
  formatValue: (value: number) => string;
  formatScale?: (value: number) => string;
  scale: "quantile" | "fixed" | "diverging";
  fixedMin?: number;
  fixedMax?: number;
  ramp?: (value: number) => Rgb;
  extraRows?: (country: EconomyCountry) => MapThemeTooltipRow[];
  lowLabel?: string;
  highLabel?: string;
}

function buildQuantitativeTheme(args: QuantitativeThemeArgs): MapThemeData {
  const {
    mode,
    title,
    meta,
    economyByTag,
    visibleEco,
    landProvinces,
    legendNote,
    metricLabel,
    metric,
    formatValue,
    scale,
    lowLabel = "",
    highLabel = "",
  } = args;
  const scaleFormat = args.formatScale ?? formatValue;
  const rawValues: number[] = [];
  for (const country of visibleEco) {
    const value = metric(country);
    if (value !== null && Number.isFinite(value)) rawValues.push(value);
  }
  const builtScale =
    scale === "diverging"
      ? buildDivergingScale(rawValues, scaleFormat)
      : buildSequentialScale(rawValues, scaleFormat, {
          mode: scale,
          fixedMin: args.fixedMin,
          fixedMax: args.fixedMax,
          ramp: args.ramp,
        });

  const countryColors = new Map<string, Rgb>();
  const countryValueText = new Map<string, string>();
  for (const country of meta.countries) {
    countryColors.set(country.tag, NO_DATA);
    countryValueText.set(country.tag, t("map.noData"));
  }
  for (const country of visibleEco) {
    const value = metric(country);
    const color = value !== null ? builtScale.colorFor(value) : null;
    const colorValue = color ?? NO_DATA;
    countryColors.set(country.tag, colorValue);
    const hasValue =
      value !== null &&
      Number.isFinite(value) &&
      (scale === "diverging" ? true : color !== null && value > 0);
    countryValueText.set(
      country.tag,
      hasValue && value !== null ? formatValue(value) : t("map.noData"),
    );
  }
  const provinceColors = paintProvincesFromCountries(landProvinces, countryColors);

  const rowsForCountry = (country: EconomyCountry): MapThemeTooltipRow[] => [
    {
      label: metricLabel,
      value: countryValueText.get(country.tag) ?? t("map.noData"),
    },
    ...(args.extraRows ? args.extraRows(country) : []),
  ];
  const provinceRows = (province: MapProvince): MapThemeTooltipRow[] => {
    const country = province.owner ? economyByTag.get(province.owner) : undefined;
    if (!country) return [{ label: metricLabel, value: t("map.noData") }];
    return rowsForCountry(country);
  };
  const countryRows = (tag: string): MapThemeTooltipRow[] => {
    const country = economyByTag.get(tag);
    if (!country) return [{ label: metricLabel, value: t("map.noData") }];
    return rowsForCountry(country);
  };

  return {
    mode,
    title,
    isThematic: true,
    showCountryBorders: true,
    needsEconomy: true,
    legend: {
      kind: scale === "diverging" ? "diverging" : "scale",
      swatches: [],
      steps: builtScale.steps,
      lowLabel,
      highLabel,
      note: legendNote,
    },
    provinceColors,
    countryColors,
    countryValueText,
    provinceRows,
    countryRows,
    dependentTags: new Set(),
    showNoDataLegend: true,
  };
}

function dominantEntry(counts: Record<string, number>): {
  key: string;
  value: number;
  share: number;
} | null {
  let bestKey = "";
  let bestValue = 0;
  let total = 0;
  for (const [key, value] of Object.entries(counts)) {
    if (!Number.isFinite(value) || value <= 0) continue;
    total += value;
    if (value > bestValue) {
      bestValue = value;
      bestKey = key;
    }
  }
  if (!bestKey || total <= 0) return null;
  return { key: bestKey, value: bestValue, share: (bestValue / total) * 100 };
}

function buildDominantTheme(args: {
  mode: "culture" | "religion" | "popType";
  meta: MapMetadata;
  economy: EconomyContext;
  economyByTag: Map<string, EconomyCountry>;
  visibleTags: Set<string>;
  visibleEco: EconomyCountry[];
  landProvinces: MapProvince[];
  labelFor: (key: string) => string;
  colorFor: (key: string) => Rgb;
  rowLabel: string;
  note: string;
}): MapThemeData {
  const { mode, meta, economyByTag, visibleTags, visibleEco, landProvinces } = args;
  const title = themeLabel(mode);
  const countryColors = new Map<string, Rgb>();
  const countryValueText = new Map<string, string>();
  for (const country of meta.countries) {
    countryColors.set(country.tag, NO_DATA);
    countryValueText.set(country.tag, t("map.noData"));
  }
  const dominantByCountry = new Map<string, { key: string; share: number }>();
  const swatchCounts = new Map<string, number>();
  for (const country of visibleEco) {
    const counts: Record<string, number> =
      mode === "culture"
        ? country.society.cultures
        : mode === "religion"
          ? country.society.religions
          : country.society.popTypes;
    const dominant = dominantEntry(counts);
    if (!dominant) continue;
    dominantByCountry.set(country.tag, dominant);
    countryColors.set(country.tag, args.colorFor(dominant.key));
    countryValueText.set(country.tag, args.labelFor(dominant.key));
    swatchCounts.set(dominant.key, (swatchCounts.get(dominant.key) ?? 0) + 1);
  }
  const provinceColors = paintProvincesFromCountries(landProvinces, countryColors);
  const swatches: MapLegendSwatch[] = [...swatchCounts.entries()]
    .map(([key, count]) => ({
      key,
      color: args.colorFor(key),
      label: args.labelFor(key),
      detail: t("map.countOfCountries", { n: count }),
    }))
    .sort(
      (a, b) =>
        (swatchCounts.get(b.key) ?? 0) - (swatchCounts.get(a.key) ?? 0) ||
        a.label.localeCompare(b.label, localeTag()),
    );
  swatches.push({ key: "nodata", color: NO_DATA, label: t("map.noData") });

  const rowsForTag = (tag: string): MapThemeTooltipRow[] => {
    const dominant = dominantByCountry.get(tag);
    if (!dominant) return [{ label: args.rowLabel, value: t("map.noData") }];
    return [
      {
        label: args.rowLabel,
        value: `${args.labelFor(dominant.key)} (${formatPercent(dominant.share)})`,
      },
    ];
  };
  const provinceRows = (province: MapProvince): MapThemeTooltipRow[] => {
    if (!province.owner) return [{ label: args.rowLabel, value: t("map.noData") }];
    return rowsForTag(province.owner);
  };

  // Keep the visible-tag set meaningful when a territory belongs to a country
  // missing from the economy list: those provinces stay grey.
  for (const tag of visibleTags) {
    if (!countryColors.has(tag)) countryColors.set(tag, NO_DATA);
  }

  return {
    mode,
    title,
    isThematic: true,
    showCountryBorders: true,
    needsEconomy: true,
    legend: {
      kind: "swatches",
      swatches,
      steps: [],
      lowLabel: "",
      highLabel: "",
      note: args.note,
    },
    provinceColors,
    countryColors,
    countryValueText,
    provinceRows,
    countryRows: rowsForTag,
    dependentTags: new Set(),
    showNoDataLegend: false,
  };
}

function buildSpheresTheme(args: {
  meta: MapMetadata;
  economy: EconomyContext;
  countryByTag: Map<string, MapMetadata["countries"][number]>;
  economyByTag: Map<string, EconomyCountry>;
  visibleTags: Set<string>;
  landProvinces: MapProvince[];
}): MapThemeData {
  const { meta, economy, countryByTag, economyByTag, visibleTags, landProvinces } = args;
  const title = themeLabel("spheres");
  const nameByTag = new Map<string, string>();
  for (const country of meta.countries) nameByTag.set(country.tag, country.name || country.tag);
  for (const country of economy.countries) {
    const existing = nameByTag.get(country.tag);
    if ((!existing || existing === country.tag) && country.name) {
      nameByTag.set(country.tag, country.name);
    }
  }
  const displayName = (tag: string): string => (tag ? nameByTag.get(tag) || tag : "—");

  const allLeaderSet = new Set(economy.spheres.map((sphere) => sphere.leader));
  const leaderColor = (tag: string): Rgb =>
    countryByTag.get(tag)?.color ?? hashColor(`sphere:${tag}`);
  const memberColor = (leader: string): Rgb =>
    blendColor(leaderColor(leader), [255, 255, 255], 0.42);

  const countryColors = new Map<string, Rgb>();
  const countryValueText = new Map<string, string>();
  for (const country of meta.countries) {
    countryColors.set(country.tag, NO_DATA);
    countryValueText.set(country.tag, t("map.noData"));
  }
  for (const tag of visibleTags) {
    const country = economyByTag.get(tag);
    if (!country) continue;
    if (allLeaderSet.has(tag)) {
      countryColors.set(tag, leaderColor(tag));
      countryValueText.set(tag, t("economy.sphereLeader"));
    } else if (country.sphereLeader && allLeaderSet.has(country.sphereLeader)) {
      countryColors.set(tag, memberColor(country.sphereLeader));
      countryValueText.set(tag, t("economy.sphereOf", { country: displayName(country.sphereLeader) }));
    } else {
      countryColors.set(tag, NO_DATA);
      countryValueText.set(tag, t("map.noSphere"));
    }
  }
  const provinceColors = paintProvincesFromCountries(landProvinces, countryColors);

  const dependentTags = new Set<string>();
  for (const country of economy.countries) {
    if (country.puppetOf || country.substateOf) dependentTags.add(country.tag);
  }

  const dependencyRows = (country: EconomyCountry): MapThemeTooltipRow[] => {
    const rows: MapThemeTooltipRow[] = [];
    if (country.puppetOf) {
      rows.push({
        label: t("map.tooltipDependency"),
        value: t("map.puppetOf", { country: displayName(country.puppetOf) }),
      });
    }
    if (country.substateOf) {
      rows.push({
        label: t("map.tooltipDependency"),
        value: t("map.substateOf", { country: displayName(country.substateOf) }),
      });
    }
    return rows;
  };
  const rowsForTag = (tag: string): MapThemeTooltipRow[] => {
    const country = economyByTag.get(tag);
    if (!country) return [{ label: t("map.tooltipSphere"), value: t("map.noData") }];
    const rows: MapThemeTooltipRow[] = [];
    if (allLeaderSet.has(tag)) {
      rows.push({ label: t("map.tooltipSphere"), value: t("economy.sphereLeader") });
    } else if (country.sphereLeader && allLeaderSet.has(country.sphereLeader)) {
      rows.push({
        label: t("map.tooltipSphere"),
        value: displayName(country.sphereLeader),
      });
    } else {
      rows.push({ label: t("map.tooltipSphere"), value: t("map.noSphere") });
    }
    rows.push(...dependencyRows(country));
    return rows;
  };
  const provinceRows = (province: MapProvince): MapThemeTooltipRow[] => {
    if (!province.owner) return [{ label: t("map.tooltipSphere"), value: t("map.noData") }];
    return rowsForTag(province.owner);
  };

  const visibleSpheres = economy.spheres.filter(
    (sphere) =>
      visibleTags.has(sphere.leader) ||
      sphere.members.some((member) => visibleTags.has(member)),
  );
  const swatches: MapLegendSwatch[] = visibleSpheres.map((sphere) => ({
    key: sphere.leader,
    color: leaderColor(sphere.leader),
    label: displayName(sphere.leader),
    detail: t("map.sphereSwatchDetail", {
      members: membersLabel(sphere.members.length),
      share: formatPercent(sphere.gdpPart),
    }),
  }));
  swatches.push({ key: "sphere:none", color: NO_DATA, label: t("map.noSphere") });

  return {
    mode: "spheres",
    title,
    isThematic: true,
    showCountryBorders: true,
    needsEconomy: true,
    legend: {
      kind: "swatches",
      swatches,
      steps: [],
      lowLabel: "",
      highLabel: "",
      note: t("map.note.spheres"),
    },
    provinceColors,
    countryColors,
    countryValueText,
    provinceRows,
    countryRows: rowsForTag,
    dependentTags,
    showNoDataLegend: false,
  };
}

function buildDependenciesTheme(args: {
  meta: MapMetadata;
  economy: EconomyContext;
  countryByTag: Map<string, MapMetadata["countries"][number]>;
  economyByTag: Map<string, EconomyCountry>;
  visibleTags: Set<string>;
  landProvinces: MapProvince[];
}): MapThemeData {
  const { meta, economy, countryByTag, economyByTag, visibleTags, landProvinces } = args;
  const title = themeLabel("dependencies");
  const nameByTag = new Map<string, string>();
  for (const country of meta.countries) nameByTag.set(country.tag, country.name || country.tag);
  for (const country of economy.countries) {
    const existing = nameByTag.get(country.tag);
    if ((!existing || existing === country.tag) && country.name) {
      nameByTag.set(country.tag, country.name);
    }
  }
  const displayName = (tag: string): string => (tag ? nameByTag.get(tag) || tag : "—");
  const overlordColor = (tag: string): Rgb =>
    countryByTag.get(tag)?.color ?? hashColor(`overlord:${tag}`);

  const countryColors = new Map<string, Rgb>();
  const countryValueText = new Map<string, string>();
  for (const country of meta.countries) {
    countryColors.set(country.tag, NO_DATA);
    countryValueText.set(country.tag, t("map.noData"));
  }
  const overlordCounts = new Map<string, number>();
  for (const tag of visibleTags) {
    const country = economyByTag.get(tag);
    if (!country) continue;
    const overlord = country.substateOf ?? country.puppetOf ?? null;
    if (overlord) {
      countryColors.set(tag, overlordColor(overlord));
      overlordCounts.set(overlord, (overlordCounts.get(overlord) ?? 0) + 1);
      const relation = country.substateOf
        ? t("map.substateOf", { country: displayName(country.substateOf) })
        : t("map.puppetOf", { country: displayName(country.puppetOf ?? "") });
      countryValueText.set(tag, relation);
    } else {
      countryColors.set(tag, NO_DATA);
      countryValueText.set(tag, t("map.independent"));
    }
  }
  const provinceColors = paintProvincesFromCountries(landProvinces, countryColors);

  const swatches: MapLegendSwatch[] = [...overlordCounts.entries()]
    .map(([overlord, count]) => ({
      key: overlord,
      color: overlordColor(overlord),
      label: displayName(overlord),
      detail: t("map.dependentCount", { n: count }),
    }))
    .sort(
      (a, b) =>
        (overlordCounts.get(b.key) ?? 0) - (overlordCounts.get(a.key) ?? 0) ||
        a.label.localeCompare(b.label, localeTag()),
    );
  swatches.push({ key: "independent", color: NO_DATA, label: t("map.independent") });

  const rowsForTag = (tag: string): MapThemeTooltipRow[] => {
    const country = economyByTag.get(tag);
    if (!country) return [{ label: t("map.tooltipDependency"), value: t("map.noData") }];
    const rows: MapThemeTooltipRow[] = [];
    if (country.puppetOf) {
      rows.push({
        label: t("map.tooltipDependency"),
        value: t("map.puppetOf", { country: displayName(country.puppetOf) }),
      });
    }
    if (country.substateOf) {
      rows.push({
        label: t("map.tooltipDependency"),
        value: t("map.substateOf", { country: displayName(country.substateOf) }),
      });
    }
    if (rows.length === 0) {
      rows.push({ label: t("map.tooltipDependency"), value: t("map.independent") });
    }
    return rows;
  };
  const provinceRows = (province: MapProvince): MapThemeTooltipRow[] => {
    if (!province.owner) return [{ label: t("map.tooltipDependency"), value: t("map.noData") }];
    return rowsForTag(province.owner);
  };

  return {
    mode: "dependencies",
    title,
    isThematic: true,
    showCountryBorders: true,
    needsEconomy: true,
    legend: {
      kind: "swatches",
      swatches,
      steps: [],
      lowLabel: "",
      highLabel: "",
      note: t("map.note.dependencies"),
    },
    provinceColors,
    countryColors,
    countryValueText,
    provinceRows,
    countryRows: rowsForTag,
    dependentTags: new Set(),
    showNoDataLegend: false,
  };
}

function buildProvinceLevelTheme(args: {
  mode: "population" | "density";
  meta: MapMetadata;
  landProvinces: MapProvince[];
  pixelCounts: Uint32Array | null;
}): MapThemeData {
  const { mode, meta, landProvinces, pixelCounts } = args;
  const title = themeLabel(mode);
  const isDensity = mode === "density";
  const valueOf = (province: MapProvince): number | null => {
    if (!isDensity) return province.population > 0 ? province.population : null;
    if (!pixelCounts) return null;
    const pixels = pixelCounts[province.id] ?? 0;
    if (pixels <= 0 || province.population <= 0) return null;
    return province.population / pixels;
  };
  const values: number[] = [];
  for (const province of landProvinces) {
    const value = valueOf(province);
    if (value !== null && Number.isFinite(value) && value > 0) values.push(value);
  }
  const formatScale = isDensity ? formatDensity : (value: number) => formatCompact(value);
  const scale = buildSequentialScale(values, formatScale, { mode: "quantile", bins: 6 });
  const provinceColors = new Map<number, Rgb>();
  for (const province of landProvinces) {
    const value = valueOf(province);
    provinceColors.set(province.id, value !== null ? (scale.colorFor(value) ?? NO_DATA) : NO_DATA);
  }

  const countryValueText = new Map<string, string>();
  const countryDensity = new Map<string, { population: number; pixels: number }>();
  for (const province of landProvinces) {
    if (!province.owner) continue;
    const entry = countryDensity.get(province.owner) ?? { population: 0, pixels: 0 };
    entry.population += province.population;
    entry.pixels += pixelCounts ? (pixelCounts[province.id] ?? 0) : 0;
    countryDensity.set(province.owner, entry);
  }
  for (const country of meta.countries) {
    if (!isDensity) {
      countryValueText.set(
        country.tag,
        country.population > 0 ? formatCompact(country.population) : t("map.noData"),
      );
    } else {
      const entry = countryDensity.get(country.tag);
      const density = entry && entry.pixels > 0 && entry.population > 0
        ? entry.population / entry.pixels
        : null;
      countryValueText.set(country.tag, density !== null ? formatDensity(density) : t("map.noData"));
    }
  }

  const provinceRows = (province: MapProvince): MapThemeTooltipRow[] => {
    if (!isDensity) return [];
    const value = valueOf(province);
    return [
      {
        label: t("map.rowDensity"),
        value: value !== null ? formatDensity(value) : t("map.noData"),
      },
    ];
  };
  const countryRows = (tag: string): MapThemeTooltipRow[] => {
    if (!isDensity) return [];
    const entry = countryDensity.get(tag);
    const density = entry && entry.pixels > 0 && entry.population > 0
      ? entry.population / entry.pixels
      : null;
    return [
      {
        label: t("map.rowDensity"),
        value: density !== null ? formatDensity(density) : t("map.noData"),
      },
    ];
  };

  return {
    mode,
    title,
    isThematic: true,
    showCountryBorders: true,
    needsEconomy: false,
    legend: {
      kind: "scale",
      swatches: [],
      steps: scale.steps,
      lowLabel: "",
      highLabel: "",
      note: isDensity ? t("map.note.density") : t("map.note.population"),
    },
    provinceColors,
    countryColors: new Map(),
    countryValueText,
    provinceRows,
    countryRows,
    dependentTags: new Set(),
    showNoDataLegend: true,
  };
}

function buildProductTheme(args: {
  input: MapThemeInput;
  meta: MapMetadata;
  economy: EconomyContext;
  economyByTag: Map<string, EconomyCountry>;
  visibleEco: EconomyCountry[];
  landProvinces: MapProvince[];
}): MapThemeData {
  const { input, meta, economy, economyByTag, visibleEco, landProvinces } = args;
  const product =
    economy.products.find((entry) => entry.name === input.selectedProduct) ??
    economy.products[0] ??
    null;
  if (!product) {
    return noDataTheme(
      "product",
      themeLabel("product"),
      t("map.noData"),
      meta,
      landProvinces,
      true,
    );
  }
  const productName = product.displayName || prettyId(product.name);
  const title = t("map.title.product", { product: productName });
  const metricValue = (country: EconomyCountry): number | null => {
    const storage = country.storage[product.name];
    if (!storage) return null;
    return input.productMetric === "production"
      ? storage.sold
      : storage.exported - storage.imported;
  };
  const extraRows = (country: EconomyCountry): MapThemeTooltipRow[] => {
    const storage = country.storage[product.name];
    if (!storage) return [];
    const net = storage.exported - storage.imported;
    const rows: MapThemeTooltipRow[] = [];
    if (input.productMetric === "production") {
      rows.push({ label: t("map.netExport"), value: formatSignedUnits(net) });
    } else {
      rows.push({ label: t("economy.stat.soldProduction"), value: formatUnits(storage.sold) });
    }
    rows.push({
      label: t("economy.summary.exports"),
      value: formatUnits(storage.exported),
    });
    rows.push({
      label: t("economy.summary.imports"),
      value: formatUnits(storage.imported),
    });
    rows.push({
      label: t("economy.colValueAdded"),
      value: formatMoney(storage.valueAdded),
    });
    rows.push({
      label: t("economy.colValueAddedReal"),
      value: formatMoney(storage.valueAddedReal),
    });
    return rows;
  };

  if (input.productMetric === "netExport") {
    return buildQuantitativeTheme({
      mode: "product",
      title,
      meta,
      economyByTag,
      visibleEco,
      landProvinces,
      legendNote: t("map.note.productNetExport"),
      metricLabel: t("map.netExport"),
      metric: metricValue,
      formatValue: formatSignedUnits,
      scale: "diverging",
      extraRows,
      lowLabel: t("map.legendImporter"),
      highLabel: t("map.legendExporter"),
    });
  }
  return buildQuantitativeTheme({
    mode: "product",
    title,
    meta,
    economyByTag,
    visibleEco,
    landProvinces,
    legendNote: t("map.note.productProduction"),
    metricLabel: t("economy.stat.soldProduction"),
    metric: metricValue,
    formatValue: formatUnits,
    formatScale: formatUnits,
    scale: "quantile",
    ramp: productRamp(product.color),
    extraRows,
  });
}

function buildProductMainTheme(args: {
  input: MapThemeInput;
  meta: MapMetadata;
  economy: EconomyContext;
  economyByTag: Map<string, EconomyCountry>;
  visibleTags: Set<string>;
  visibleEco: EconomyCountry[];
  landProvinces: MapProvince[];
}): MapThemeData {
  const { input, meta, economy, economyByTag, visibleTags, visibleEco, landProvinces } = args;
  const category = input.productCategory;
  const categoryProducts = economy.products.filter(
    (product) => category === "all" || product.category === category,
  );
  const productByName = new Map<string, EconomyProduct>(
    categoryProducts.map((product) => [product.name, product]),
  );
  const categoryText =
    category === "all" ? t("economy.products.allCategories") : categoryLabel(category);
  const title = t("map.title.productMain", { category: categoryText });

  const bestByCountry = new Map<
    string,
    { product: EconomyProduct; value: number; sold: number }
  >();
  for (const country of visibleEco) {
    let best: { product: EconomyProduct; value: number; sold: number } | null = null;
    for (const [key, storage] of Object.entries(country.storage)) {
      const product = productByName.get(key);
      if (!product) continue;
      const value = storage.valueAdded;
      if (!(value > 0)) continue;
      if (
        !best ||
        value > best.value ||
        (value === best.value && storage.sold > best.sold)
      ) {
        best = { product, value, sold: storage.sold };
      }
    }
    if (best) bestByCountry.set(country.tag, best);
  }

  const countryColors = new Map<string, Rgb>();
  const countryValueText = new Map<string, string>();
  for (const country of meta.countries) {
    countryColors.set(country.tag, NO_DATA);
    countryValueText.set(country.tag, t("map.noData"));
  }
  const swatchCounts = new Map<string, number>();
  for (const [tag, best] of bestByCountry) {
    countryColors.set(tag, best.product.color);
    countryValueText.set(tag, best.product.displayName || prettyId(best.product.name));
    swatchCounts.set(
      best.product.name,
      (swatchCounts.get(best.product.name) ?? 0) + 1,
    );
  }
  const provinceColors = paintProvincesFromCountries(landProvinces, countryColors);

  const swatches: MapLegendSwatch[] = [...swatchCounts.entries()]
    .map(([name, count]) => {
      const product = productByName.get(name) ?? economy.products.find((p) => p.name === name);
      return {
        key: name,
        color: product ? product.color : NO_DATA,
        label: product ? product.displayName || prettyId(product.name) : prettyId(name),
        detail: t("map.countOfCountries", { n: count }),
      };
    })
    .sort(
      (a, b) =>
        (swatchCounts.get(b.key) ?? 0) - (swatchCounts.get(a.key) ?? 0) ||
        a.label.localeCompare(b.label, localeTag()),
    );
  swatches.push({ key: "nodata", color: NO_DATA, label: t("map.noData") });

  const rowsForTag = (tag: string): MapThemeTooltipRow[] => {
    const best = bestByCountry.get(tag);
    if (!best) return [{ label: t("map.theme.productMain"), value: t("map.noData") }];
    return [
      {
        label: t("map.theme.productMain"),
        value: best.product.displayName || prettyId(best.product.name),
      },
      { label: t("economy.colValueAdded"), value: formatMoney(best.value) },
      { label: t("economy.stat.soldProduction"), value: formatUnits(best.sold) },
    ];
  };
  const provinceRows = (province: MapProvince): MapThemeTooltipRow[] => {
    if (!province.owner) return [{ label: t("map.theme.productMain"), value: t("map.noData") }];
    return rowsForTag(province.owner);
  };

  // Keep territories of countries missing from the economy grey as well.
  for (const tag of visibleTags) {
    if (!countryColors.has(tag)) countryColors.set(tag, NO_DATA);
  }

  return {
    mode: "productMain",
    title,
    isThematic: true,
    showCountryBorders: true,
    needsEconomy: true,
    legend: {
      kind: "swatches",
      swatches,
      steps: [],
      lowLabel: "",
      highLabel: "",
      note: t("map.note.productMain"),
    },
    provinceColors,
    countryColors,
    countryValueText,
    provinceRows,
    countryRows: rowsForTag,
    dependentTags: new Set(),
    showNoDataLegend: false,
  };
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

export function buildMapTheme(input: MapThemeInput): MapThemeData {
  const { metadata: meta, economy, mode } = input;
  const landProvinces = meta.provinces.filter(
    (province) => !province.sea && province.id > 0 && province.id <= 65535,
  );
  const countryByTag = new Map(meta.countries.map((country) => [country.tag, country]));
  const stateById = new Map(meta.states.map((state) => [state.id, state]));

  if (!isThematicMode(mode)) {
    return baseTheme(mode, meta, landProvinces, countryByTag, stateById);
  }
  if (mode === "population" || mode === "density") {
    return buildProvinceLevelTheme({
      mode,
      meta,
      landProvinces,
      pixelCounts: input.pixelCounts,
    });
  }
  if (!economy) {
    return noDataTheme(
      mode,
      themeLabel(mode),
      t("map.economyUnavailable"),
      meta,
      landProvinces,
      true,
    );
  }

  const economyByTag = new Map(economy.countries.map((country) => [country.tag, country]));
  const visibleTags = new Set<string>();
  for (const province of landProvinces) {
    if (province.owner) visibleTags.add(province.owner);
  }
  const visibleEco = economy.countries.filter((country) => visibleTags.has(country.tag));

  switch (mode) {
    case "spheres":
      return buildSpheresTheme({
        meta,
        economy,
        countryByTag,
        economyByTag,
        visibleTags,
        landProvinces,
      });
    case "dependencies":
      return buildDependenciesTheme({
        meta,
        economy,
        countryByTag,
        economyByTag,
        visibleTags,
        landProvinces,
      });
    case "product":
      return buildProductTheme({
        input,
        meta,
        economy,
        economyByTag,
        visibleEco,
        landProvinces,
      });
    case "productMain":
      return buildProductMainTheme({
        input,
        meta,
        economy,
        economyByTag,
        visibleTags,
        visibleEco,
        landProvinces,
      });
    case "gdp":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.gdp"),
        metricLabel: t("map.theme.gdp"),
        metric: (country) => country.gdp,
        formatValue: formatMoney,
        scale: "quantile",
        extraRows: (country) => [
          { label: t("map.rowRank"), value: `#${country.rank}` },
          { label: t("economy.stat.gdpReal"), value: formatMoney(country.gdpReal) },
          { label: t("economy.stat.gdpDeflator"), value: decimal(country.gdpDeflator, 1) },
          {
            label: t("economy.sector.rgo"),
            value: formatMoney(country.gdpSectors.rgo.nominal),
          },
          {
            label: t("economy.sector.factory"),
            value: formatMoney(country.gdpSectors.factory.nominal),
          },
          {
            label: t("economy.sector.artisan"),
            value: formatMoney(country.gdpSectors.artisan.nominal),
          },
        ],
      });
    case "gdpReal":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.gdpReal"),
        metricLabel: t("map.theme.gdpReal"),
        metric: (country) => country.gdpReal,
        formatValue: formatMoney,
        scale: "quantile",
        extraRows: (country) => [
          { label: t("economy.stat.gdpDeflator"), value: decimal(country.gdpDeflator, 1) },
          { label: t("economy.gdp"), value: formatMoney(country.gdp) },
        ],
      });
    case "gdpRealPerCapita":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.gdpRealPerCapita"),
        metricLabel: t("map.theme.gdpRealPerCapita"),
        metric: (country) => country.gdpRealPerCapita,
        formatValue: formatPerCapita,
        scale: "quantile",
        extraRows: (country) => [
          { label: t("economy.gdpPerCapita"), value: formatPerCapita(country.gdpPerCapita) },
        ],
      });
    case "gdpDeflator":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.gdpDeflator"),
        metricLabel: t("map.theme.gdpDeflator"),
        metric: (country) => (country.gdp > 0 ? country.gdpDeflator : null),
        formatValue: (value) => decimal(value, 1),
        scale: "quantile",
        extraRows: (country) => [
          { label: t("economy.gdp"), value: formatMoney(country.gdp) },
          { label: t("economy.stat.gdpReal"), value: formatMoney(country.gdpReal) },
        ],
      });
    case "gdpRgo":
    case "gdpFactory":
    case "gdpArtisan": {
      const sectorKey =
        mode === "gdpRgo" ? "rgo" : mode === "gdpFactory" ? "factory" : "artisan";
      const sectorLabel =
        sectorKey === "rgo"
          ? t("economy.sector.rgo")
          : sectorKey === "factory"
            ? t("economy.sector.factory")
            : t("economy.sector.artisan");
      const noteKey =
        mode === "gdpRgo"
          ? "map.note.gdpRgo"
          : mode === "gdpFactory"
            ? "map.note.gdpFactory"
            : "map.note.gdpArtisan";
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t(noteKey),
        metricLabel: sectorLabel,
        metric: (country) => country.gdpSectors[sectorKey].nominal,
        formatValue: formatMoney,
        scale: "quantile",
        extraRows: (country) => [
          {
            label: t("map.rowSectorReal"),
            value: formatMoney(country.gdpSectors[sectorKey].real),
          },
          { label: t("economy.stat.gdpDeflator"), value: decimal(country.gdpDeflator, 1) },
        ],
      });
    }
    case "gdpPerCapita":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.gdpPerCapita"),
        metricLabel: t("map.theme.gdpPerCapita"),
        metric: (country) => country.gdpPerCapita,
        formatValue: formatPerCapita,
        scale: "quantile",
        extraRows: (country) => [
          {
            label: t("economy.stat.gdpRealPerCapita"),
            value: formatPerCapita(country.gdpRealPerCapita),
          },
        ],
      });
    case "goldIncome":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.goldIncome"),
        metricLabel: t("map.theme.goldIncome"),
        metric: (country) => country.goldIncome,
        formatValue: formatMoney,
        scale: "quantile",
      });
    case "exports":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.exports"),
        metricLabel: t("map.theme.exports"),
        metric: (country) => country.exported,
        formatValue: formatMoney,
        scale: "quantile",
      });
    case "imports":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.imports"),
        metricLabel: t("map.theme.imports"),
        metric: (country) => country.imported,
        formatValue: formatMoney,
        scale: "quantile",
      });
    case "tradeBalance":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.tradeBalance"),
        metricLabel: t("map.theme.tradeBalance"),
        metric: (country) => country.exported - country.imported,
        formatValue: formatSignedMoney,
        formatScale: formatSignedMoney,
        scale: "diverging",
        lowLabel: t("map.legendImporter"),
        highLabel: t("map.legendExporter"),
        extraRows: (country) => [
          { label: t("economy.summary.exports"), value: formatMoney(country.exported) },
          { label: t("economy.summary.imports"), value: formatMoney(country.imported) },
        ],
      });
    case "unemployment":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.unemployment"),
        metricLabel: t("map.theme.unemployment"),
        metric: (country) => {
          const totalWorkforce = country.workforceRgo + country.workforceFactory;
          if (totalWorkforce <= 0) return null;
          return (
            ((country.unemploymentRgo / 100) * country.workforceRgo +
              (country.unemploymentFactory / 100) * country.workforceFactory) /
            totalWorkforce *
            100
          );
        },
        formatValue: (value) => formatPercent(value),
        scale: "quantile",
        extraRows: (country) => [
          {
            label: t("economy.colUnemploymentRgo"),
            value: formatPercent(country.unemploymentRgo),
          },
          {
            label: t("economy.colUnemploymentFactory"),
            value: formatPercent(country.unemploymentFactory),
          },
        ],
      });
    case "industryShare":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.industryShare"),
        metricLabel: t("map.theme.industryShare"),
        metric: (country) => {
          const total = country.workforceRgo + country.workforceFactory;
          if (total <= 0) return null;
          return (country.workforceFactory / total) * 100;
        },
        formatValue: (value) => formatPercent(value),
        scale: "quantile",
        extraRows: (country) => [
          {
            label: t("map.rowFactoryWorkers"),
            value: formatCompact(country.workforceFactory),
          },
          {
            label: t("map.rowRgoWorkers"),
            value: formatCompact(country.workforceRgo),
          },
        ],
      });
    case "wagesRgo":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.wagesRgo"),
        metricLabel: t("map.theme.wagesRgo"),
        metric: (country) => country.wagesRgo,
        formatValue: formatMoney,
        scale: "quantile",
      });
    case "wagesFactory":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.wagesFactory"),
        metricLabel: t("map.theme.wagesFactory"),
        metric: (country) => country.wagesFactory,
        formatValue: formatMoney,
        scale: "quantile",
      });
    case "literacy":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.literacy"),
        metricLabel: t("map.theme.literacy"),
        metric: (country) => country.society.literacy * 100,
        formatValue: (value) => formatPercent(value),
        scale: "fixed",
        fixedMin: 0,
        fixedMax: 100,
      });
    case "militancy":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.militancy"),
        metricLabel: t("map.theme.militancy"),
        metric: (country) => country.society.militancy,
        formatValue: formatValueOfTen,
        formatScale: (value) => decimal(value, 1),
        scale: "fixed",
        fixedMin: 0,
        fixedMax: 10,
      });
    case "consciousness":
      return buildQuantitativeTheme({
        mode,
        title: themeLabel(mode),
        meta,
        economyByTag,
        visibleEco,
        landProvinces,
        legendNote: t("map.note.consciousness"),
        metricLabel: t("map.theme.consciousness"),
        metric: (country) => country.society.consciousness,
        formatValue: formatValueOfTen,
        formatScale: (value) => decimal(value, 1),
        scale: "fixed",
        fixedMin: 0,
        fixedMax: 10,
      });
    case "culture":
      return buildDominantTheme({
        mode,
        meta,
        economy,
        economyByTag,
        visibleTags,
        visibleEco,
        landProvinces,
        labelFor: (key) => economy.cultureNames?.[key] || prettyId(key),
        colorFor: (key) => hashColor(`culture:${key}`),
        rowLabel: t("map.theme.culture"),
        note: t("map.note.culture"),
      });
    case "religion":
      return buildDominantTheme({
        mode,
        meta,
        economy,
        economyByTag,
        visibleTags,
        visibleEco,
        landProvinces,
        labelFor: (key) => economy.religionNames?.[key] || prettyId(key),
        colorFor: (key) => hashColor(`religion:${key}`),
        rowLabel: t("map.theme.religion"),
        note: t("map.note.religion"),
      });
    case "popType":
      return buildDominantTheme({
        mode,
        meta,
        economy,
        economyByTag,
        visibleTags,
        visibleEco,
        landProvinces,
        labelFor: (key) => popTypeLabel(key),
        colorFor: (key) => hashColor(`poptype:${key}`),
        rowLabel: t("map.theme.popType"),
        note: t("map.note.popType"),
      });
    default:
      return noDataTheme(
        mode,
        themeLabel(mode),
        t("map.noData"),
        meta,
        landProvinces,
        modeNeedsEconomy(mode),
      );
  }
}

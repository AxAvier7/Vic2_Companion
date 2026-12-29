<script lang="ts">
  import type {
    EconomyContext,
    EconomyCountry,
    EconomyProduct,
    ExportOption,
    GdpSectors,
    InfluenceSphere,
  } from "../lib/types";
  import { prettyId } from "../lib/format";
  import {
    categoryLabel,
    formatCompact,
    formatMoney,
    formatPerCapita,
    formatPercent,
    formatPrice,
    productColor,
    shortLabel,
    trendLabel,
  } from "../lib/economy";
  import { exportFileName, pickExportPath, savePngDataUrl } from "../lib/export";
  import { localeTag, t } from "../lib/i18n.svelte";
  import {
    ECONOMY_COUNTRY_COLUMN_KEYS,
    ECONOMY_PRODUCT_COLUMN_KEYS,
    persistViewPrefs,
    prefs,
    toggleHiddenColumn,
  } from "../lib/prefs.svelte";
  import ColumnPicker from "./ColumnPicker.svelte";
  import EcoBarChart from "./EcoBarChart.svelte";
  import ExportMenu from "./ExportMenu.svelte";
  import Flag from "./Flag.svelte";
  import PieChart from "./PieChart.svelte";
  import ProductIcon from "./ProductIcon.svelte";
  import ResetViewButton from "./ResetViewButton.svelte";

  let {
    economy,
    elapsedMs = 0,
    initialTag = "",
    onOpenCountry,
  }: {
    economy: EconomyContext;
    elapsedMs?: number;
    initialTag?: string;
    onOpenCountry?: (tag: string) => void;
  } = $props();

  const exportOptions = $derived.by((): ExportOption[] => [
    { kind: "economy-json", label: t("economy.exportFullJson"), ext: "json", filter: "JSON" },
    { kind: "economy-summary-csv", label: t("economy.exportSummaryCsv"), ext: "csv", filter: "CSV" },
    { kind: "economy-countries-csv", label: t("economy.exportCountriesCsv"), ext: "csv", filter: "CSV" },
    { kind: "economy-products-csv", label: t("economy.exportProductsCsv"), ext: "csv", filter: "CSV" },
  ]);

  let gdpChart = $state<{ pngDataUrl: (title?: string) => string | null } | null>(null);
  let pngBusy = $state(false);
  let pngMsg = $state("");
  let pngError = $state("");

  async function exportGdpPng() {
    pngMsg = "";
    pngError = "";
    const dataUrl = gdpChart?.pngDataUrl(
      t("economy.png.title", { date: economy.metadata.date }),
    );
    if (!dataUrl) {
      pngError = t("economy.png.notReady");
      return;
    }
    pngBusy = true;
    try {
      const path = await pickExportPath(
        exportFileName("vic2-pib-paises", economy.metadata.date, "png"),
        "png",
        t("economy.png.filter"),
      );
      if (!path) return;
      const result = await savePngDataUrl(dataUrl, path);
      pngMsg = t("economy.png.done", { path: result.path });
    } catch (e) {
      pngError = String(e);
    } finally {
      pngBusy = false;
    }
  }

  type View = "summary" | "spheres" | "countries" | "products";
  type CountrySort =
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
  type ProductSort =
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

  interface StorageRow {
    key: string;
    display: string;
    color: string;
    price: number;
    totalSupply: number;
    soldDomestic: number;
    sold: number;
    bought: number;
    imported: number;
    exported: number;
    gdpUnits: number;
    valueAdded: number;
    valueAddedReal: number;
    maxDemand: number;
  }

  interface ProductCountryRow {
    country: EconomyCountry;
    totalSupply: number;
    soldDomestic: number;
    sold: number;
    bought: number;
    imported: number;
    exported: number;
    gdp: number;
    valueAdded: number;
    valueAddedReal: number;
  }

  let view = $state<View>(prefs.economy.view);
  let countryQuery = $state(prefs.economy.countryQuery);
  let countrySort = $state<CountrySort>(prefs.economy.countrySort);
  let countryAsc = $state(prefs.economy.countryAsc);
  let selectedTag = $state(prefs.economy.selectedTag);
  let productQuery = $state(prefs.economy.productQuery);
  let productCategory = $state(prefs.economy.productCategory);
  let productSort = $state<ProductSort>(prefs.economy.productSort);
  let productAsc = $state(prefs.economy.productAsc);
  let selectedProduct = $state(prefs.economy.selectedProduct);
  let countryHiddenColumns = $state<string[]>([
    ...prefs.economy.countryHiddenColumns,
  ]);
  let productHiddenColumns = $state<string[]>([
    ...prefs.economy.productHiddenColumns,
  ]);
  let appliedInitialTag = "";
  let appliedEconomy: EconomyContext | null = null;

  const countryColumnOptions = $derived([
    { key: "rank", label: "#" },
    { key: "country", label: t("economy.colCountry") },
    { key: "sphere", label: t("economy.colSphere") },
    { key: "gdp", label: t("economy.colGdpPounds") },
    { key: "gdpReal", label: t("economy.colGdpReal") },
    { key: "gdpPerCapita", label: t("economy.colGdpPerCapita") },
    { key: "gdpRealPerCapita", label: t("economy.colGdpRealPerCapita") },
    { key: "gdpDeflator", label: t("economy.colDeflator") },
    { key: "population", label: t("economy.colPopulation") },
    { key: "unemploymentRgo", label: t("economy.colUnemploymentRgo") },
    {
      key: "unemploymentFactory",
      label: t("economy.colUnemploymentFactory"),
    },
    { key: "goldIncome", label: t("economy.colGoldPounds") },
    { key: "exported", label: t("economy.colExports") },
    { key: "imported", label: t("economy.colImports") },
  ]);

  const productColumnOptions = $derived([
    { key: "product", label: t("economy.colProduct") },
    { key: "category", label: t("economy.colCategory") },
    { key: "price", label: t("economy.colPricePounds") },
    { key: "basePrice", label: t("economy.colBasePounds") },
    { key: "inflation", label: t("economy.colInflation") },
    { key: "trend", label: t("economy.colTrend") },
    { key: "supply", label: t("economy.colSupply") },
    { key: "demand", label: t("economy.colDemand") },
    { key: "maxDemand", label: t("economy.colMaxDemand") },
    { key: "consumption", label: t("economy.colConsumption") },
    { key: "actualSupply", label: t("economy.colActualSupply") },
    { key: "overproduced", label: t("economy.colOverproduced") },
    { key: "valueAdded", label: t("economy.colValueAdded") },
    { key: "valueAddedReal", label: t("economy.colValueAddedReal") },
  ]);

  // Reconcile persisted selections when another save is analysed, keeping any
  // value that is still valid in the new data set.
  $effect(() => {
    const e = economy;
    if (appliedEconomy === e) return;
    appliedEconomy = e;
    if (!e.countries.some((c) => c.tag === selectedTag)) {
      selectedTag =
        e.metadata.player && e.countries.some((c) => c.tag === e.metadata.player)
          ? e.metadata.player
          : (e.countries[0]?.tag ?? "");
    }
    if (!e.products.some((p) => p.name === selectedProduct)) {
      selectedProduct = e.products[0]?.name ?? "";
    }
    if (
      productCategory !== "all" &&
      !e.products.some((p) => p.category === productCategory)
    ) {
      productCategory = "all";
    }
  });

  $effect(() => {
    prefs.economy.view = view;
    prefs.economy.countryQuery = countryQuery;
    prefs.economy.countrySort = countrySort;
    prefs.economy.countryAsc = countryAsc;
    prefs.economy.selectedTag = selectedTag;
    prefs.economy.productQuery = productQuery;
    prefs.economy.productCategory = productCategory;
    prefs.economy.productSort = productSort;
    prefs.economy.productAsc = productAsc;
    prefs.economy.selectedProduct = selectedProduct;
    prefs.economy.countryHiddenColumns = [...countryHiddenColumns];
    prefs.economy.productHiddenColumns = [...productHiddenColumns];
    persistViewPrefs();
  });

  function toggleCountryColumn(key: string) {
    countryHiddenColumns = toggleHiddenColumn(
      countryHiddenColumns,
      key,
      ECONOMY_COUNTRY_COLUMN_KEYS,
    );
  }

  function toggleProductColumn(key: string) {
    productHiddenColumns = toggleHiddenColumn(
      productHiddenColumns,
      key,
      ECONOMY_PRODUCT_COLUMN_KEYS,
    );
  }

  function resetView() {
    view = "summary";
    countryQuery = "";
    countrySort = "rank";
    countryAsc = true;
    selectedTag =
      economy.metadata.player && economy.countries.some((c) => c.tag === economy.metadata.player)
        ? economy.metadata.player
        : (economy.countries[0]?.tag ?? "");
    productQuery = "";
    productCategory = "all";
    productSort = "name";
    productAsc = true;
    selectedProduct = economy.products[0]?.name ?? "";
    countryHiddenColumns = [];
    productHiddenColumns = [];
  }

  // A country opened from the country profile (or another tab) wins over the
  // default player selection.
  $effect(() => {
    const preferred = initialTag.trim();
    if (!preferred || preferred === appliedInitialTag) return;
    const e = economy;
    if (!e.countries.some((c) => c.tag === preferred)) return;
    appliedInitialTag = preferred;
    selectedTag = preferred;
    view = "countries";
  });

  const productsByName = $derived(
    new Map<string, EconomyProduct>(economy.products.map((p) => [p.name, p])),
  );
  const playerCountry = $derived(
    economy.countries.find((c) => c.tag === economy.metadata.player) ?? null,
  );
  const selectedCountry = $derived(
    economy.countries.find((c) => c.tag === selectedTag) ?? economy.countries[0] ?? null,
  );
  const selectedProductObj = $derived(
    economy.products.find((p) => p.name === selectedProduct) ?? economy.products[0] ?? null,
  );
  const countriesByTag = $derived(
    new Map<string, EconomyCountry>(economy.countries.map((c) => [c.tag, c])),
  );
  const spheresByLeader = $derived(
    new Map<string, InfluenceSphere>(economy.spheres.map((s) => [s.leader, s])),
  );

  function countryLabel(tag: string | null | undefined): string {
    if (!tag) return "";
    return countriesByTag.get(tag)?.name || tag;
  }

  function membersLabel(n: number): string {
    return n === 1 ? t("economy.members.one") : t("economy.members.many", { n });
  }

  function sectorRows(sectors: GdpSectors) {
    return [
      { key: "rgo", label: t("economy.sector.rgo"), ...sectors.rgo },
      { key: "factory", label: t("economy.sector.factory"), ...sectors.factory },
      { key: "artisan", label: t("economy.sector.artisan"), ...sectors.artisan },
    ];
  }

  const summarySectorRows = $derived(sectorRows(economy.summary.gdpSectors));
  const selectedSectorRows = $derived(
    selectedCountry ? sectorRows(selectedCountry.gdpSectors) : [],
  );

  function sectorShare(value: number, total: number): number {
    return total > 0 ? (value / total) * 100 : 0;
  }

  function isSphereLeader(tag: string): boolean {
    return spheresByLeader.has(tag);
  }

  function shareOfSphere(c: EconomyCountry, sphere: InfluenceSphere): number {
    return sphere.gdp > 0 ? (c.gdp / sphere.gdp) * 100 : 0;
  }

  const sphereMembersCount = $derived(
    economy.spheres.reduce((sum, sphere) => sum + sphere.members.length, 0),
  );

  const sphereRowsByLeader = $derived.by(() => {
    const map = new Map<string, EconomyCountry[]>();
    for (const sphere of economy.spheres) {
      const rows = [sphere.leader, ...sphere.members]
        .map((tag) => countriesByTag.get(tag))
        .filter((c): c is EconomyCountry => !!c);
      rows.sort((a, b) => {
        if (a.tag === sphere.leader) return -1;
        if (b.tag === sphere.leader) return 1;
        return a.rank - b.rank;
      });
      map.set(sphere.leader, rows);
    }
    return map;
  });

  interface SphereProductRow {
    name: string;
    displayName: string;
    color: string;
    output: number;
    gdp: number;
    gdpPart: number;
  }

  const sphereProductRowsByLeader = $derived.by(() => {
    const map = new Map<string, SphereProductRow[]>();
    for (const sphere of economy.spheres) {
      map.set(
        sphere.leader,
        sphere.production.slice(0, 12).map((p) => {
          const product = productsByName.get(p.name);
          return {
            name: p.name,
            displayName: product?.displayName ?? prettyId(p.name),
            color: product ? productColor(product) : "#8a93a3",
            output: p.output,
            gdp: p.gdp,
            gdpPart: p.gdpPart,
          };
        }),
      );
    }
    return map;
  });

  const sphereProductionChartsByLeader = $derived.by(() => {
    const map = new Map<
      string,
      { labels: string[]; fullLabels: string[]; values: number[] }
    >();
    for (const sphere of economy.spheres) {
      const top = (sphereProductRowsByLeader.get(sphere.leader) ?? []).slice(0, 10);
      map.set(sphere.leader, {
        labels: top.map((r) => shortLabel(r.displayName, 12)),
        fullLabels: top.map((r) =>
          t("economy.spheres.productFull", {
            name: r.displayName,
            output: formatCompact(r.output),
            share: formatPercent(r.gdpPart),
          }),
        ),
        values: top.map((r) => r.gdp),
      });
    }
    return map;
  });

  const spherePieByLeader = $derived.by(() => {
    const map = new Map<string, { label: string; detail?: string; value: number }[]>();
    for (const sphere of economy.spheres) {
      const rows = sphereRowsByLeader.get(sphere.leader) ?? [];
      map.set(
        sphere.leader,
        rows
          .filter((c) => c.gdp > 0)
          .map((c) => ({
            label: c.name || c.tag,
            detail: c.tag,
            value: c.gdp,
          })),
      );
    }
    return map;
  });

  const sphereGdpChart = $derived({
    labels: economy.spheres.map((s) => shortLabel(countryLabel(s.leader), 12)),
    fullLabels: economy.spheres.map((s) =>
      t("economy.spheres.gdpFull", {
        country: countryLabel(s.leader),
        share: formatPercent(s.gdpPart),
        members: membersLabel(s.members.length),
      }),
    ),
    flagTags: economy.spheres.map((s) => s.leader),
    values: economy.spheres.map((s) => s.gdp),
  });

  const sphereWorldPieItems = $derived.by(() => {
    if (economy.spheres.length === 0) return [];
    const spheresGdp = economy.spheres.reduce((sum, s) => sum + s.gdp, 0);
    const items: { label: string; detail?: string; value: number }[] = economy.spheres.map(
      (s) => ({
        label: countryLabel(s.leader),
        detail: membersLabel(s.members.length),
        value: s.gdp,
      }),
    );
    const rest = Math.max(0, economy.summary.totalGdp - spheresGdp);
    if (rest > 0) {
      items.push({ label: t("economy.restOfWorld"), value: rest });
    }
    return items;
  });

  const sphereDependencyCountsByLeader = $derived.by(() => {
    const map = new Map<string, { puppets: number; substates: number }>();
    for (const sphere of economy.spheres) {
      const rows = sphereRowsByLeader.get(sphere.leader) ?? [];
      map.set(sphere.leader, {
        puppets: rows.filter((c) => c.puppetOf).length,
        substates: rows.filter((c) => c.substateOf).length,
      });
    }
    return map;
  });

  const sphereDependencyTotals = $derived.by(() => {
    let puppets = 0;
    let substates = 0;
    for (const counts of sphereDependencyCountsByLeader.values()) {
      puppets += counts.puppets;
      substates += counts.substates;
    }
    return { puppets, substates };
  });
  const categoriesList = $derived(
    [...new Set(economy.products.map((p) => p.category))].sort((a, b) =>
      categoryLabel(a).localeCompare(categoryLabel(b), localeTag()),
    ),
  );

  // -------------------------------------------------------------------------
  // Country list and detail
  // -------------------------------------------------------------------------

  function sortMark(active: boolean, asc: boolean): string {
    return active ? (asc ? " ▲" : " ▼") : "";
  }

  function sortCountries(key: CountrySort) {
    if (countrySort === key) {
      countryAsc = !countryAsc;
    } else {
      countrySort = key;
      countryAsc = key === "rank" || key === "name";
    }
  }

  function countrySortValue(c: EconomyCountry, key: CountrySort): number | string {
    switch (key) {
      case "name":
        return c.name || c.tag;
      case "rank":
        return c.rank;
      default:
        return c[key];
    }
  }

  const filteredCountries = $derived.by(() => {
    const q = countryQuery.trim().toLowerCase();
    const list = economy.countries.filter((c) => {
      if (!q) return true;
      return [
        c.tag,
        c.name,
        c.government,
        prettyId(c.government),
        c.sphereLeader ?? "",
        countryLabel(c.sphereLeader),
        c.puppetOf ?? "",
        countryLabel(c.puppetOf),
        c.substateOf ?? "",
        countryLabel(c.substateOf),
      ]
        .join(" ")
        .toLowerCase()
        .includes(q);
    });
    const dir = countryAsc ? 1 : -1;
    return [...list].sort((a, b) => {
      let primary: number;
      if (countrySort === "name") {
        primary = (a.name || a.tag).localeCompare(b.name || b.tag, localeTag());
      } else if (countrySort === "rank") {
        primary = a.rank - b.rank;
      } else {
        const av = countrySortValue(a, countrySort) as number;
        const bv = countrySortValue(b, countrySort) as number;
        primary = av - bv;
      }
      if (primary !== 0) return primary * dir;
      return a.rank - b.rank || a.tag.localeCompare(b.tag);
    });
  });

  const countryRows = $derived.by((): StorageRow[] => {
    const c = selectedCountry;
    if (!c) return [];
    const rows: StorageRow[] = [];
    for (const [key, s] of Object.entries(c.storage)) {
      const p = productsByName.get(key);
      const price = p?.price ?? 0;
      rows.push({
        key,
        display: p?.displayName ?? key,
        color: p ? productColor(p) : "#8a93a3",
        price,
        totalSupply: s.totalSupply,
        soldDomestic: s.soldDomestic,
        sold: s.sold,
        bought: s.bought,
        imported: s.imported,
        exported: s.exported,
        gdpUnits: s.gdp,
        valueAdded: s.valueAdded,
        valueAddedReal: s.valueAddedReal,
        maxDemand: s.maxDemand,
      });
    }
    rows.sort((a, b) => b.valueAdded - a.valueAdded || b.sold - a.sold);
    return rows.filter(
      (r) =>
        r.gdpUnits > 0 ||
        r.valueAdded !== 0 ||
        r.sold > 0 ||
        r.bought > 0 ||
        r.exported > 0 ||
        r.imported > 0 ||
        r.totalSupply > 0 ||
        r.soldDomestic > 0,
    );
  });

  const countryTopRows = $derived(countryRows.filter((r) => r.valueAdded > 0).slice(0, 8));
  const countryTopMax = $derived(Math.max(1, ...countryTopRows.map((r) => r.valueAdded)));
  const countryChart = $derived.by(() => {
    const top = countryRows.filter((r) => r.valueAdded > 0).slice(0, 10);
    return {
      labels: top.map((r) => shortLabel(r.display, 13)),
      fullLabels: top.map((r) => r.display),
      values: top.map((r) => r.valueAdded),
    };
  });

  // -------------------------------------------------------------------------
  // Product list and detail
  // -------------------------------------------------------------------------

  function sortProducts(key: ProductSort) {
    if (productSort === key) {
      productAsc = !productAsc;
    } else {
      productSort = key;
      productAsc = key === "name" || key === "category";
    }
  }

  const filteredProducts = $derived.by(() => {
    const q = productQuery.trim().toLowerCase();
    const list = economy.products.filter((p) => {
      if (productCategory !== "all" && p.category !== productCategory) return false;
      if (!q) return true;
      return [p.name, p.displayName, p.category, categoryLabel(p.category)]
        .join(" ")
        .toLowerCase()
        .includes(q);
    });
    const dir = productAsc ? 1 : -1;
    return [...list].sort((a, b) => {
      let primary: number;
      if (productSort === "name") {
        primary = (a.displayName || a.name).localeCompare(b.displayName || b.name, localeTag());
      } else if (productSort === "category") {
        primary = categoryLabel(a.category).localeCompare(categoryLabel(b.category), localeTag());
      } else {
        primary = a[productSort] - b[productSort];
      }
      if (primary !== 0) return primary * dir;
      return (a.displayName || a.name).localeCompare(b.displayName || b.name, localeTag());
    });
  });

  const productCountryRows = $derived.by((): ProductCountryRow[] => {
    const p = selectedProductObj;
    if (!p) return [];
    const rows: ProductCountryRow[] = [];
    for (const c of economy.countries) {
      const s = c.storage[p.name];
      if (!s) continue;
      if (
        !(
          s.totalSupply > 0 ||
          s.sold > 0 ||
          s.bought > 0 ||
          s.exported > 0 ||
          s.imported > 0 ||
          s.gdp > 0 ||
          s.valueAdded !== 0 ||
          s.soldDomestic > 0
        )
      ) {
        continue;
      }
      rows.push({
        country: c,
        totalSupply: s.totalSupply,
        soldDomestic: s.soldDomestic,
        sold: s.sold,
        bought: s.bought,
        imported: s.imported,
        exported: s.exported,
        gdp: s.gdp,
        valueAdded: s.valueAdded,
        valueAddedReal: s.valueAddedReal,
      });
    }
    rows.sort((a, b) => b.sold - a.sold || b.valueAdded - a.valueAdded);
    return rows;
  });

  const productTopRows = $derived(productCountryRows.filter((r) => r.sold > 0).slice(0, 8));
  const productTopMax = $derived(Math.max(1, ...productTopRows.map((r) => r.sold)));
  const productChart = $derived.by(() => {
    const top = productCountryRows.filter((r) => r.sold > 0).slice(0, 10);
    return {
      labels: top.map((r) => shortLabel(r.country.name || r.country.tag, 10)),
      fullLabels: top.map((r) => r.country.name || r.country.tag),
      flagTags: top.map((r) => r.country.tag),
      values: top.map((r) => r.sold),
    };
  });

  // -------------------------------------------------------------------------
  // Summary
  // -------------------------------------------------------------------------

  const topGdpCountries = $derived(
    [...economy.countries].sort((a, b) => b.gdp - a.gdp || a.rank - b.rank).slice(0, 10),
  );
  const topGdpMax = $derived(Math.max(1, topGdpCountries[0]?.gdp ?? 1));
  const topGdpChart = $derived({
    labels: topGdpCountries.map((c) => shortLabel(c.name || c.tag, 10)),
    fullLabels: topGdpCountries.map((c) => c.name || c.tag),
    flagTags: topGdpCountries.map((c) => c.tag),
    values: topGdpCountries.map((c) => c.gdp),
  });
  const topInflation = $derived(
    economy.products
      .filter((p) => p.basePrice > 0 && p.price > 0)
      .sort((a, b) => b.inflation - a.inflation || a.name.localeCompare(b.name))
      .slice(0, 8),
  );
  const topInflationMax = $derived(Math.max(1, ...topInflation.map((p) => p.inflation)));
  const topConsumption = $derived(
    economy.products
      .map((p) => ({ product: p, value: p.consumption * p.price }))
      .filter((x) => x.value > 0)
      .sort((a, b) => b.value - a.value)
      .slice(0, 8),
  );
  const topConsumptionMax = $derived(Math.max(1, ...topConsumption.map((x) => x.value)));

  function barWidth(value: number, max: number): string {
    if (!(value > 0) || !(max > 0)) return "0%";
    return `${Math.max(2, Math.min(100, (value / max) * 100))}%`;
  }

  function signed(n: number, digits = 2): string {
    if (!Number.isFinite(n)) return "-";
    const text = n.toLocaleString(localeTag(), { maximumFractionDigits: digits });
    return n > 0 ? `+${text}` : text;
  }

  function signedPrice(n: number): string {
    if (!Number.isFinite(n)) return "-";
    if (n === 0) return formatPrice(0);
    return `${n > 0 ? "+" : "−"}${formatPrice(Math.abs(n))}`;
  }
</script>

<div class="economy">
  <div class="head-row">
    <div class="segmented" role="group" aria-label={t("economy.sectionAria")}>
      <button class:active={view === "summary"} onclick={() => (view = "summary")}>
        {t("economy.viewSummary")}
      </button>
      <button class:active={view === "spheres"} onclick={() => (view = "spheres")}>
        {t("economy.viewSpheres", { n: economy.spheres.length })}
      </button>
      <button class:active={view === "countries"} onclick={() => (view = "countries")}>
        {t("economy.viewCountries", { n: economy.countries.length })}
      </button>
      <button class:active={view === "products"} onclick={() => (view = "products")}>
        {t("economy.viewProducts", { n: economy.products.length })}
      </button>
    </div>
    <span class="muted date-note">
      {t("economy.dateNote", {
        date: economy.metadata.date,
        pop: economy.popCount.toLocaleString(localeTag()),
      })}{#if elapsedMs > 0}{t("economy.analysisTime", { ms: Math.round(elapsedMs) })}{/if}
    </span>
    <ResetViewButton onreset={resetView} />
    <ExportMenu
      prefix="vic2-economia"
      gameDate={economy.metadata.date}
      options={exportOptions}
    />
  </div>

  {#if view === "summary"}
    <div class="cards">
      <div class="card">
        <span class="muted">{t("economy.summary.date")}</span>
        <strong>{economy.metadata.date || "-"}</strong>
        <small class="muted">
          {t("economy.summary.start", { date: economy.metadata.start_date || "-" })}
        </small>
      </div>
      <div class="card">
        <span class="muted">{t("economy.summary.playerCountry")}</span>
        {#if playerCountry}
          <strong class="with-flag">
            <Flag tag={playerCountry.tag} width={25} />
            <span>
              {playerCountry.name}
              <small class="muted">{playerCountry.tag} · {prettyId(playerCountry.government)}</small>
            </span>
          </strong>
        {:else}
          <strong>{economy.metadata.player || "-"}</strong>
        {/if}
      </div>
      <div class="card">
        <span class="muted">{t("economy.summary.totalGdp")}</span>
        <strong>{formatMoney(economy.summary.totalGdp)}</strong>
        <small class="muted">
          {t("economy.summary.countriesCount", { n: economy.summary.countriesCount })}
        </small>
      </div>
      <div class="card">
        <span class="muted">{t("economy.summary.totalGdpReal")}</span>
        <strong>{formatMoney(economy.summary.totalGdpReal)}</strong>
        <small class="muted">
          {t("economy.summary.gdpDeflator", {
            value: economy.summary.gdpDeflator.toLocaleString(localeTag(), {
              maximumFractionDigits: 1,
            }),
          })}
        </small>
      </div>
      <div class="card">
        <span class="muted">{t("economy.summary.totalPopulation")}</span>
        <strong>{formatCompact(economy.summary.totalPopulation)}</strong>
        <small class="muted">
          {t("economy.summary.popCount", { n: economy.popCount.toLocaleString(localeTag()) })}
        </small>
      </div>
      <div class="card">
        <span class="muted">{t("economy.summary.consumption")}</span>
        <strong>{formatMoney(economy.summary.totalConsumption)}</strong>
      </div>
      <div class="card">
        <span class="muted">{t("economy.summary.exports")}</span>
        <strong>{formatMoney(economy.summary.totalExport)}</strong>
      </div>
      <div class="card">
        <span class="muted">{t("economy.summary.imports")}</span>
        <strong>{formatMoney(economy.summary.totalImport)}</strong>
      </div>
      <div class="card">
        <span class="muted">{t("economy.summary.goldIncome")}</span>
        <strong>{formatMoney(economy.summary.goldIncome)}</strong>
      </div>
      <div class="card">
        <span class="muted">{t("economy.summary.influenceSpheres")}</span>
        <strong>{economy.spheres.length}</strong>
        <small class="muted">
          {t("economy.summary.countriesInSpheres", { n: sphereMembersCount })}
        </small>
      </div>
    </div>

    <section class="panel">
      <div class="panel-head">
        <h2>{t("economy.world.title")}</h2>
        <span class="muted small">
          {t("economy.world.goodsCount", { n: economy.summary.goodsCount })}
        </span>
      </div>
      <div class="stat-row">
        <div class="stat">
          <span class="muted">{t("economy.world.avgPrice")}</span>
          <strong>{formatPrice(economy.summary.worldAvgPrice)}</strong>
          <small class="muted">
            {t("economy.world.basePrice", { price: formatPrice(economy.summary.worldAvgBasePrice) })}
          </small>
        </div>
        <div class="stat">
          <span class="muted">{t("economy.world.supplyValue")}</span>
          <strong>{formatMoney(economy.summary.worldProductSupply)}</strong>
        </div>
        <div class="stat">
          <span class="muted">{t("economy.world.consumptionValue")}</span>
          <strong>{formatMoney(economy.summary.worldProductConsumption)}</strong>
        </div>
        <div class="stat">
          <span class="muted">{t("economy.world.demandValue")}</span>
          <strong>{formatMoney(economy.summary.worldProductDemand)}</strong>
        </div>
        <div class="stat">
          <span class="muted">{t("economy.world.maxDemandValue")}</span>
          <strong>{formatMoney(economy.summary.worldProductMaxDemand)}</strong>
        </div>
        <div class="stat">
          <span class="muted">{t("economy.world.actualSupply")}</span>
          <strong>{formatMoney(economy.summary.worldProductActualSupply)}</strong>
        </div>
      </div>
      <p class="note muted">{t("economy.world.note")}</p>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>{t("economy.sectors.title")}</h2>
        <span class="muted small">
          {economy.summary.gdpAdvanced
            ? t("economy.sectors.advanced")
            : t("economy.sectors.legacy")}
        </span>
      </div>
      <div class="stat-row">
        {#each summarySectorRows as sector (sector.key)}
          <div class="stat">
            <span class="muted">{sector.label}</span>
            <strong>{formatMoney(sector.nominal)}</strong>
            <small class="muted">
              {t("economy.sectors.realShare", {
                real: formatMoney(sector.real),
                share: formatPercent(
                  sectorShare(sector.nominal, economy.summary.totalGdp),
                ),
              })}
            </small>
          </div>
        {/each}
      </div>
    </section>

    <div class="two-col">
      <section class="panel">
        <div class="panel-head">
          <h2>{t("economy.topGdp.title")}</h2>
          <button
            class="secondary"
            onclick={() => void exportGdpPng()}
            disabled={pngBusy}
            title={t("economy.png.exportTitle")}
          >
            {pngBusy ? t("export.exporting") : "PNG"}
          </button>
        </div>
        <EcoBarChart
          bind:this={gdpChart}
          categories={topGdpChart.labels}
          fullLabels={topGdpChart.fullLabels}
          flagTags={topGdpChart.flagTags}
          values={topGdpChart.values}
          formatter={formatMoney}
          height={230}
          ariaLabel={t("economy.topGdp.aria")}
        />
        {#if pngError}
          <p class="png-msg error">{pngError}</p>
        {:else if pngMsg}
          <p class="png-msg muted">{pngMsg}</p>
        {/if}
        <div class="bar-list">
          {#each topGdpCountries.slice(0, 6) as c (c.tag)}
            <button class="bar-row" onclick={() => { selectedTag = c.tag; view = "countries"; }}>
              <div class="bar-label">
                <span class="tag">
                  <Flag tag={c.tag} />
                  <span>{c.name}</span>
                </span>
                <span class="muted">
                  {formatMoney(c.gdp)} · {formatPercent(c.gdpPart)}
                </span>
              </div>
              <div class="bar">
                <span style={`width:${barWidth(c.gdp, topGdpMax)}`}></span>
              </div>
            </button>
          {/each}
        </div>
      </section>

      <section class="panel">
        <div class="panel-head">
          <h2>{t("economy.topInflation.title")}</h2>
          <span class="muted small">{t("economy.topInflation.hint")}</span>
        </div>
        <div class="bar-list">
          {#each topInflation as p (p.name)}
            <button
              class="bar-row"
              onclick={() => { selectedProduct = p.name; view = "products"; }}
            >
              <div class="bar-label">
                <span class="tag">
                  <ProductIcon name={p.name} color={productColor(p)} />
                  <span>{p.displayName}</span>
                </span>
                <span class="muted">
                  {formatPrice(p.price)} · {formatPercent(p.inflation)}
                </span>
              </div>
              <div class="bar">
                <span style={`width:${barWidth(p.inflation, topInflationMax)}`}></span>
              </div>
            </button>
          {:else}
            <p class="muted">{t("economy.topInflation.empty")}</p>
          {/each}
        </div>

        <div class="panel-head second">
          <h2>{t("economy.topConsumption.title")}</h2>
        </div>
        <div class="bar-list">
          {#each topConsumption as { product, value } (product.name)}
            <button
              class="bar-row"
              onclick={() => { selectedProduct = product.name; view = "products"; }}
            >
              <div class="bar-label">
                <span class="tag">
                  <ProductIcon name={product.name} color={productColor(product)} />
                  <span>{product.displayName}</span>
                </span>
                <span class="muted">{formatMoney(value)}</span>
              </div>
              <div class="bar alt">
                <span style={`width:${barWidth(value, topConsumptionMax)}`}></span>
              </div>
            </button>
          {:else}
            <p class="muted">{t("economy.topConsumption.empty")}</p>
          {/each}
        </div>
      </section>
    </div>
  {:else if view === "spheres"}
    <p class="note muted sphere-note">
      {t("economy.spheres.noteBefore")}
      <span class="code">last_greatness_date</span>
      {t("economy.spheres.noteMiddle")}
      <span class="code">level=5</span>
      {t("economy.spheres.noteAfter")}
    </p>

    {#if economy.spheres.length === 0}
      <section class="panel">
        <p class="muted">{t("economy.spheres.empty")}</p>
      </section>
    {:else}
      <section class="panel">
        <div class="panel-head">
          <h2>{t("economy.spheres.summaryTitle")}</h2>
          <span class="muted small">
            {t("economy.spheres.summaryMeta", {
              count: economy.spheres.length,
              members: membersLabel(sphereMembersCount),
              puppets: t("economy.puppetsCount", { n: sphereDependencyTotals.puppets }),
              substates: t("economy.substatesCount", { n: sphereDependencyTotals.substates }),
            })}
          </span>
        </div>
        <div class="sphere-charts">
          <div>
            <h3>{t("economy.spheres.gdpBySphere")}</h3>
            <EcoBarChart
              categories={sphereGdpChart.labels}
              fullLabels={sphereGdpChart.fullLabels}
              flagTags={sphereGdpChart.flagTags}
              values={sphereGdpChart.values}
              formatter={formatMoney}
              height={220}
              ariaLabel={t("economy.spheres.gdpAria")}
              emptyText={t("economy.spheres.gdpEmpty")}
            />
          </div>
          <div>
            <h3>{t("economy.spheres.worldGdpShare")}</h3>
            <PieChart
              items={sphereWorldPieItems}
              height={200}
              valueFormatter={formatMoney}
              ariaLabel={t("economy.spheres.worldGdpAria")}
              emptyText={t("economy.spheres.worldGdpEmpty")}
            />
          </div>
        </div>
      </section>

      {#each economy.spheres as sphere (sphere.leader)}
        {@const leader = countriesByTag.get(sphere.leader)}
        {@const rows = sphereRowsByLeader.get(sphere.leader) ?? []}
        {@const productRows = sphereProductRowsByLeader.get(sphere.leader) ?? []}
        {@const productChart = sphereProductionChartsByLeader.get(sphere.leader) ?? { labels: [], fullLabels: [], values: [] }}
        {@const productMax = productRows[0]?.gdp || 1}
        {@const deps = sphereDependencyCountsByLeader.get(sphere.leader) ?? { puppets: 0, substates: 0 }}
        <section class="panel sphere-panel">
          <div class="panel-head">
            <h2 class="with-flag">
              <Flag tag={sphere.leader} width={24} />
              <span>{leader?.name || sphere.leader}</span>
              <small class="muted code">{sphere.leader}</small>
              <span class="badge sphere">{t("economy.sphereLeader")}</span>
            </h2>
            <span class="muted small">
              {t("economy.spheres.meta", {
                members: membersLabel(sphere.members.length),
                puppets: t("economy.puppetsCount", { n: deps.puppets }),
                substates: t("economy.substatesCount", { n: deps.substates }),
                share: formatPercent(sphere.gdpPart),
              })}
            </span>
          </div>

          <div class="stat-row">
            <div class="stat accent">
              <span class="muted">{t("economy.spheres.gdp")}</span>
              <strong>{formatMoney(sphere.gdp)}</strong>
              <small class="muted">
                {t("economy.ofWorldGdp", { share: formatPercent(sphere.gdpPart) })}
              </small>
            </div>
            <div class="stat">
              <span class="muted">{t("economy.summary.totalGdpReal")}</span>
              <strong>{formatMoney(sphere.gdpReal)}</strong>
              <small class="muted">
                {t("economy.summary.gdpDeflator", {
                  value: sphere.gdpDeflator.toLocaleString(localeTag(), {
                    maximumFractionDigits: 1,
                  }),
                })}
              </small>
            </div>
            <div class="stat">
              <span class="muted">{t("economy.gdpPerCapita")}</span>
              <strong>{formatPerCapita(sphere.gdpPerCapita)}</strong>
            </div>
            <div class="stat">
              <span class="muted">{t("economy.population")}</span>
              <strong>{formatCompact(sphere.population)}</strong>
              <small class="muted">
                {t("economy.ofWorldPopulation", { share: formatPercent(sphere.populationPart) })}
              </small>
            </div>
            <div class="stat">
              <span class="muted">{t("economy.army")}</span>
              <strong>
                {t("economy.brigadesCount", {
                  n: sphere.armyBrigades.toLocaleString(localeTag()),
                })}
              </strong>
              <small class="muted">
                {t("economy.menCount", { n: formatCompact(sphere.armyStrength) })}
              </small>
            </div>
            <div class="stat">
              <span class="muted">{t("economy.navy")}</span>
              <strong>
                {t("economy.shipsCount", {
                  n: sphere.navyShips.toLocaleString(localeTag()),
                })}
              </strong>
              <small class="muted">
                {t("economy.navalStrength", { n: formatCompact(sphere.navyStrength) })}
              </small>
            </div>
            <div class="stat">
              <span class="muted">{t("economy.summary.goldIncome")}</span>
              <strong>{formatMoney(sphere.goldIncome)}</strong>
            </div>
            <div class="stat">
              <span class="muted">{t("economy.trade")}</span>
              <strong>{formatMoney(sphere.exports)}</strong>
              <small class="muted">
                {t("economy.importsValue", { value: formatMoney(sphere.imports) })}
              </small>
            </div>
          </div>

          <div class="mini-stats">
            {#each sectorRows(sphere.gdpSectors) as sector (sector.key)}
              <div>
                <span class="muted">{sector.label}</span>
                <strong>{formatMoney(sector.nominal)}</strong>
                <small class="muted">
                  {t("economy.sectors.realShare", {
                    real: formatMoney(sector.real),
                    share: formatPercent(sectorShare(sector.nominal, sphere.gdp)),
                  })}
                </small>
              </div>
            {/each}
          </div>

          <div class="sphere-charts">
            <div>
              <h3>{t("economy.spheres.sphereGdpShare")}</h3>
              <PieChart
                items={spherePieByLeader.get(sphere.leader) ?? []}
                height={190}
                valueFormatter={formatMoney}
                ariaLabel={t("economy.spheres.sphereGdpAria", {
                  country: leader?.name || sphere.leader,
                })}
                emptyText={t("economy.spheres.sphereGdpEmpty")}
              />
            </div>
            <div>
              <h3>{t("economy.spheres.productionTitle")}</h3>
              <EcoBarChart
                categories={productChart.labels}
                fullLabels={productChart.fullLabels}
                values={productChart.values}
                formatter={formatMoney}
                height={200}
                color="#e07a5f"
                ariaLabel={t("economy.spheres.productionAria", {
                  country: leader?.name || sphere.leader,
                })}
                emptyText={t("economy.spheres.productionEmpty")}
              />
            </div>
          </div>

          {#if productRows.length > 0}
            <h3>{t("economy.spheres.topProducts")}</h3>
            <div class="bar-list sphere-products">
              {#each productRows.slice(0, 6) as p (p.name)}
                <div class="bar-row static">
                  <div class="bar-label">
                    <span class="tag" title={p.displayName}>
                      <ProductIcon name={p.name} color={p.color} />
                      <span>{p.displayName}</span>
                    </span>
                    <span class="muted">
                      {t("economy.sphereProductMeta", {
                        output: formatCompact(p.output),
                        gdp: formatMoney(p.gdp),
                        share: formatPercent(p.gdpPart),
                      })}
                    </span>
                  </div>
                  <div class="bar alt">
                    <span style={`width:${barWidth(p.gdp, productMax)}`}></span>
                  </div>
                </div>
              {/each}
            </div>
          {/if}

          <h3>{t("economy.spheres.composition")}</h3>
          <div class="table-wrap inner">
            <table>
              <thead>
                <tr>
                  <th>{t("economy.colCountry")}</th>
                  <th>{t("economy.colRoleRelations")}</th>
                  <th class="num">{t("economy.colGdpPounds")}</th>
                  <th class="num">{t("economy.colPercentSphere")}</th>
                  <th class="num">{t("economy.colPercentWorld")}</th>
                  <th class="num">{t("economy.colPopulation")}</th>
                  <th class="num">{t("economy.colBrigades")}</th>
                  <th class="num">{t("economy.colMen")}</th>
                  <th class="num">{t("economy.colShips")}</th>
                  <th class="num">{t("economy.colNavalStrength")}</th>
                </tr>
              </thead>
              <tbody>
                {#each rows as c (c.tag)}
                  <tr
                    class="clickable"
                    onclick={() => {
                      selectedTag = c.tag;
                      view = "countries";
                    }}
                  >
                    <td>
                      <span class="tag" title={`${c.name} (${c.tag})`}>
                        <Flag tag={c.tag} />
                        <span>{c.name}</span>
                        {#if c.name !== c.tag}
                          <small class="muted code">{c.tag}</small>
                        {/if}
                      </span>
                    </td>
                    <td>
                      <div class="badges">
                        {#if c.tag === sphere.leader}
                          <span class="badge sphere">{t("economy.badgeLeader")}</span>
                        {:else}
                          <span class="badge">{t("economy.badgeMember")}</span>
                        {/if}
                        {#if c.puppetOf}
                          <span
                            class="badge puppet"
                            title={t("economy.badgePuppetTitle", {
                              country: countryLabel(c.puppetOf),
                              tag: c.puppetOf,
                            })}
                          >
                            {t("economy.badgePuppet", { country: countryLabel(c.puppetOf) })}
                          </span>
                        {/if}
                        {#if c.substateOf}
                          <span
                            class="badge substate"
                            title={t("economy.badgeSubstateTitle", {
                              country: countryLabel(c.substateOf),
                              tag: c.substateOf,
                            })}
                          >
                            {t("economy.badgeSubstate", { country: countryLabel(c.substateOf) })}
                          </span>
                        {/if}
                      </div>
                    </td>
                    <td class="num">{formatMoney(c.gdp)}</td>
                    <td class="num">{formatPercent(shareOfSphere(c, sphere))}</td>
                    <td class="num">{formatPercent(c.gdpPart)}</td>
                    <td class="num">{formatCompact(c.population)}</td>
                    <td class="num">{c.military.armyBrigades.toLocaleString(localeTag())}</td>
                    <td class="num">{formatCompact(c.military.armyStrength)}</td>
                    <td class="num">{c.military.navyShips.toLocaleString(localeTag())}</td>
                    <td class="num">{formatCompact(c.military.navyStrength)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </section>
      {/each}
    {/if}
  {:else if view === "countries"}
    <div class="toolbar">
      <input
        type="search"
        placeholder={t("economy.countries.searchPlaceholder")}
        bind:value={countryQuery}
        aria-label={t("economy.countries.searchAria")}
      />
      <span class="muted count">
        {t("economy.countOf", { shown: filteredCountries.length, total: economy.countries.length })}
      </span>
      <ColumnPicker
        columns={countryColumnOptions}
        hidden={countryHiddenColumns}
        ontoggle={toggleCountryColumn}
      />
    </div>

    <div class="table-wrap">
      <table>
        <thead>
          <tr>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("rank")}>
              <button class="sort" onclick={() => sortCountries("rank")}>
                #{sortMark(countrySort === "rank", countryAsc)}
              </button>
            </th>
            <th class:col-hidden={countryHiddenColumns.includes("country")}>
              <button class="sort" onclick={() => sortCountries("name")}>
                {t("economy.colCountry")}{sortMark(countrySort === "name", countryAsc)}
              </button>
            </th>
            <th class:col-hidden={countryHiddenColumns.includes("sphere")}>{t("economy.colSphere")}</th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("gdp")}>
              <button class="sort" onclick={() => sortCountries("gdp")}>
                {t("economy.colGdpPounds")}{sortMark(countrySort === "gdp", countryAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpReal")}>
              <button class="sort" onclick={() => sortCountries("gdpReal")}>
                {t("economy.colGdpReal")}{sortMark(countrySort === "gdpReal", countryAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpPerCapita")}>
              <button class="sort" onclick={() => sortCountries("gdpPerCapita")}>
                {t("economy.colGdpPerCapita")}{sortMark(countrySort === "gdpPerCapita", countryAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpRealPerCapita")}>
              <button class="sort" onclick={() => sortCountries("gdpRealPerCapita")}>
                {t("economy.colGdpRealPerCapita")}{sortMark(
                  countrySort === "gdpRealPerCapita",
                  countryAsc,
                )}
              </button>
            </th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("gdpDeflator")}>
              <button class="sort" onclick={() => sortCountries("gdpDeflator")}>
                {t("economy.colDeflator")}{sortMark(countrySort === "gdpDeflator", countryAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("population")}>
              <button class="sort" onclick={() => sortCountries("population")}>
                {t("economy.colPopulation")}{sortMark(countrySort === "population", countryAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("unemploymentRgo")}>
              <button class="sort" onclick={() => sortCountries("unemploymentRgo")}>
                {t("economy.colUnemploymentRgo")}{sortMark(
                  countrySort === "unemploymentRgo",
                  countryAsc,
                )}
              </button>
            </th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("unemploymentFactory")}>
              <button class="sort" onclick={() => sortCountries("unemploymentFactory")}>
                {t("economy.colUnemploymentFactory")}{sortMark(
                  countrySort === "unemploymentFactory",
                  countryAsc,
                )}
              </button>
            </th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("goldIncome")}>
              <button class="sort" onclick={() => sortCountries("goldIncome")}>
                {t("economy.colGoldPounds")}{sortMark(countrySort === "goldIncome", countryAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("exported")}>
              <button class="sort" onclick={() => sortCountries("exported")}>
                {t("economy.colExports")}{sortMark(countrySort === "exported", countryAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={countryHiddenColumns.includes("imported")}>
              <button class="sort" onclick={() => sortCountries("imported")}>
                {t("economy.colImports")}{sortMark(countrySort === "imported", countryAsc)}
              </button>
            </th>
          </tr>
        </thead>
        <tbody>
          {#each filteredCountries as c (c.tag)}
            <tr
              class:selected={selectedCountry?.tag === c.tag}
              onclick={() => (selectedTag = c.tag)}
            >
              <td class="num muted" class:col-hidden={countryHiddenColumns.includes("rank")}>{c.rank}</td>
              <td class:col-hidden={countryHiddenColumns.includes("country")}>
                <span class="tag" title={`${c.name} (${c.tag})`}>
                  <Flag tag={c.tag} />
                  <span>{c.name}</span>
                  {#if c.name !== c.tag}
                    <small class="muted code">{c.tag}</small>
                  {/if}
                </span>
                {#if c.puppetOf || c.substateOf}
                  <div class="badges">
                    {#if c.puppetOf}
                      <span class="badge puppet">
                        {t("economy.badgePuppet", { country: countryLabel(c.puppetOf) })}
                      </span>
                    {/if}
                    {#if c.substateOf}
                      <span class="badge substate">
                        {t("economy.badgeSubstate", { country: countryLabel(c.substateOf) })}
                      </span>
                    {/if}
                  </div>
                {/if}
              </td>
              <td class:col-hidden={countryHiddenColumns.includes("sphere")}>
                {#if c.sphereLeader}
                  <span class="tag" title={t("economy.sphereOf", { country: countryLabel(c.sphereLeader) })}>
                    <Flag tag={c.sphereLeader} width={18} />
                    <span>{countryLabel(c.sphereLeader)}</span>
                  </span>
                {:else if isSphereLeader(c.tag)}
                  <span class="badge sphere">
                    {t("economy.leaderCount", {
                      n: spheresByLeader.get(c.tag)?.members.length ?? 0,
                    })}
                  </span>
                {:else}
                  <span class="muted">—</span>
                {/if}
              </td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("gdp")} title={formatMoney(c.gdp)}>{formatMoney(c.gdp)}</td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("gdpReal")} title={formatMoney(c.gdpReal)}>{formatMoney(c.gdpReal)}</td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("gdpPerCapita")}>{formatPerCapita(c.gdpPerCapita)}</td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("gdpRealPerCapita")}>{formatPerCapita(c.gdpRealPerCapita)}</td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("gdpDeflator")}>{c.gdpDeflator.toLocaleString(localeTag(), { maximumFractionDigits: 1 })}</td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("population")} title={c.population.toLocaleString(localeTag())}>
                {formatCompact(c.population)}
              </td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("unemploymentRgo")}>{formatPercent(c.unemploymentRgo)}</td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("unemploymentFactory")}>{formatPercent(c.unemploymentFactory)}</td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("goldIncome")}>{formatCompact(c.goldIncome)}</td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("exported")}>{formatMoney(c.exported)}</td>
              <td class="num" class:col-hidden={countryHiddenColumns.includes("imported")}>{formatMoney(c.imported)}</td>
            </tr>
          {:else}
            <tr>
              <td colspan="15" class="muted pad">{t("economy.countries.noMatch")}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    {#if selectedCountry}
      {@const c = selectedCountry}
      <section class="detail">
        <div class="detail-head">
          <div>
            <h2 class="with-flag">
              <Flag tag={c.tag} width={28} />
              <span>{c.name}</span>
              <span class="badge">#{c.rank}</span>
              {#if c.tag === economy.metadata.player}
                <span class="badge active">{t("economy.playerCountryBadge")}</span>
              {/if}
              {#if c.puppetOf}
                <span class="badge puppet">
                  {t("economy.badgePuppet", { country: countryLabel(c.puppetOf) })}
                </span>
              {/if}
              {#if c.substateOf}
                <span class="badge substate">
                  {t("economy.badgeSubstate", { country: countryLabel(c.substateOf) })}
                </span>
              {/if}
              {#if c.sphereLeader}
                <span class="badge sphere">
                  {t("economy.sphereOf", { country: countryLabel(c.sphereLeader) })}
                </span>
              {/if}
              {#if isSphereLeader(c.tag)}
                <span class="badge sphere">{t("economy.sphereLeader")}</span>
              {/if}
            </h2>
            <p class="muted">
              {t("economy.countryMeta", {
                tag: c.tag,
                government: prettyId(c.government) || t("economy.unknownGovernment"),
                share: formatPercent(c.gdpPart, 2),
              })}
            </p>
          </div>
          <div class="detail-actions">
            <div class="detail-meta">
              <span class="muted">{t("economy.gdp")}</span>
              <strong>{formatMoney(c.gdp)}</strong>
            </div>
            {#if onOpenCountry}
              <button class="secondary" onclick={() => onOpenCountry(c.tag)}>
                {t("country.openProfile")} →
              </button>
            {/if}
          </div>
        </div>

        <div class="stat-row">
          <div class="stat accent">
            <span class="muted">{t("economy.stat.totalGdp")}</span>
            <strong>{formatMoney(c.gdp)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.gdpReal")}</span>
            <strong>{formatMoney(c.gdpReal)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.gdpDeflator")}</span>
            <strong>{c.gdpDeflator.toLocaleString(localeTag(), { maximumFractionDigits: 1 })}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.gdpPerCapita")}</span>
            <strong>{formatPerCapita(c.gdpPerCapita)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.gdpRealPerCapita")}</span>
            <strong>{formatPerCapita(c.gdpRealPerCapita)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.population")}</span>
            <strong>{formatCompact(c.population)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.summary.goldIncome")}</span>
            <strong>{formatMoney(c.goldIncome)}</strong>
          </div>
          {#each selectedSectorRows as sector (sector.key)}
            <div class="stat">
              <span class="muted">{sector.label}</span>
              <strong>{formatMoney(sector.nominal)}</strong>
              <small class="muted">
                {t("economy.sectors.realShare", {
                  real: formatMoney(sector.real),
                  share: formatPercent(sectorShare(sector.nominal, c.gdp)),
                })}
              </small>
            </div>
          {/each}
          <div class="stat">
            <span class="muted">{t("economy.stat.employmentRgo")}</span>
            <strong>{formatCompact(c.employmentRgo)} / {formatCompact(c.workforceRgo)}</strong>
            <small class="muted">
              {t("economy.stat.unemployment", { share: formatPercent(c.unemploymentRgo) })}
            </small>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.employmentFactory")}</span>
            <strong>
              {formatCompact(c.employmentFactory)} / {formatCompact(c.workforceFactory)}
            </strong>
            <small class="muted">
              {t("economy.stat.unemployment", { share: formatPercent(c.unemploymentFactory) })}
            </small>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.wagesRgo")}</span>
            <strong>{formatMoney(c.wagesRgo)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.wagesFactory")}</span>
            <strong>{formatMoney(c.wagesFactory)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.soldProduction")}</span>
            <strong>{formatMoney(c.sold)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.purchases")}</span>
            <strong>{formatMoney(c.bought)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.summary.exports")}</span>
            <strong>{formatMoney(c.exported)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.summary.imports")}</span>
            <strong>{formatMoney(c.imported)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.army")}</span>
            <strong>
              {t("economy.brigadesCount", {
                n: c.military.armyBrigades.toLocaleString(localeTag()),
              })}
            </strong>
            <small class="muted">
              {t("economy.menCount", { n: formatCompact(c.military.armyStrength) })}
            </small>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.navy")}</span>
            <strong>
              {t("economy.shipsCount", {
                n: c.military.navyShips.toLocaleString(localeTag()),
              })}
            </strong>
            <small class="muted">
              {t("economy.navalStrength", { n: formatCompact(c.military.navyStrength) })}
            </small>
          </div>
        </div>

        <div class="detail-grid">
          <div>
            <h3>{t("economy.countryDetail.gdpByGood")}</h3>
            <EcoBarChart
              categories={countryChart.labels}
              fullLabels={countryChart.fullLabels}
              values={countryChart.values}
              formatter={formatMoney}
              height={220}
              ariaLabel={t("economy.countryDetail.gdpAria", { country: c.name })}
              emptyText={t("economy.countryDetail.gdpEmpty")}
            />
          </div>
          <div>
            <h3>{t("economy.countryDetail.topSectors")}</h3>
            <div class="bar-list">
              {#each countryTopRows as r (r.key)}
                <div class="bar-row static">
                  <div class="bar-label">
                    <span class="tag">
                      <ProductIcon name={r.key} color={r.color} />
                      <span>{r.display}</span>
                    </span>
                    <span class="muted">{formatMoney(r.valueAdded)}</span>
                  </div>
                  <div class="bar">
                    <span style={`width:${barWidth(r.valueAdded, countryTopMax)}`}></span>
                  </div>
                </div>
              {:else}
                <p class="muted">{t("economy.countryDetail.topSectorsEmpty")}</p>
              {/each}
            </div>
          </div>
        </div>

        <h3>{t("economy.countryDetail.breakdown")}</h3>
        <div class="table-wrap inner">
          <table>
            <thead>
              <tr>
                <th>{t("economy.colProduct")}</th>
                <th class="num">{t("economy.colPrice")}</th>
                <th class="num">{t("economy.colTotalSupply")}</th>
                <th class="num">{t("economy.colSoldDomestic")}</th>
                <th class="num">{t("economy.colSold")}</th>
                <th class="num">{t("economy.colBought")}</th>
                <th class="num">{t("economy.colImported")}</th>
                <th class="num">{t("economy.colExported")}</th>
                <th class="num">{t("economy.colGdpUnits")}</th>
                <th class="num">{t("economy.colValueAdded")}</th>
                <th class="num">{t("economy.colValueAddedReal")}</th>
              </tr>
            </thead>
            <tbody>
              {#each countryRows as r (r.key)}
                <tr
                  class="clickable"
                  onclick={() => {
                    if (productsByName.has(r.key)) {
                      selectedProduct = r.key;
                      view = "products";
                    }
                  }}
                >
                  <td>
                    <span class="tag">
                      <ProductIcon name={r.key} color={r.color} />
                      <span>{r.display}</span>
                    </span>
                  </td>
                  <td class="num">{formatPrice(r.price)}</td>
                  <td class="num">{formatCompact(r.totalSupply)}</td>
                  <td class="num">{formatCompact(r.soldDomestic)}</td>
                  <td class="num">{formatCompact(r.sold)}</td>
                  <td class="num">{formatCompact(r.bought)}</td>
                  <td class="num">{formatCompact(r.imported)}</td>
                  <td class="num">{formatCompact(r.exported)}</td>
                  <td class="num">{formatCompact(r.gdpUnits)}</td>
                  <td class="num" title={formatMoney(r.valueAdded)}>{formatMoney(r.valueAdded)}</td>
                  <td class="num" title={formatMoney(r.valueAddedReal)}>{formatMoney(r.valueAddedReal)}</td>
                </tr>
              {:else}
                <tr>
                  <td colspan="11" class="muted pad">
                    {t("economy.countryDetail.noMovements")}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    {/if}
  {:else}
    <div class="toolbar">
      <input
        type="search"
        placeholder={t("economy.products.searchPlaceholder")}
        bind:value={productQuery}
        aria-label={t("economy.products.searchAria")}
      />
      <select bind:value={productCategory} aria-label={t("economy.products.filterAria")}>
        <option value="all">{t("economy.products.allCategories")}</option>
        {#each categoriesList as category}
          <option value={category}>{categoryLabel(category)}</option>
        {/each}
      </select>
      <span class="muted count">
        {t("economy.countOf", { shown: filteredProducts.length, total: economy.products.length })}
      </span>
      <ColumnPicker
        columns={productColumnOptions}
        hidden={productHiddenColumns}
        ontoggle={toggleProductColumn}
      />
    </div>

    <div class="table-wrap">
      <table>
        <thead>
          <tr>
            <th class:col-hidden={productHiddenColumns.includes("product")}>
              <button class="sort" onclick={() => sortProducts("name")}>
                {t("economy.colProduct")}{sortMark(productSort === "name", productAsc)}
              </button>
            </th>
            <th class:col-hidden={productHiddenColumns.includes("category")}>
              <button class="sort" onclick={() => sortProducts("category")}>
                {t("economy.colCategory")}{sortMark(productSort === "category", productAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("price")}>
              <button class="sort" onclick={() => sortProducts("price")}>
                {t("economy.colPricePounds")}{sortMark(productSort === "price", productAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("basePrice")}>{t("economy.colBasePounds")}</th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("inflation")}>
              <button class="sort" onclick={() => sortProducts("inflation")}>
                {t("economy.colInflation")}{sortMark(productSort === "inflation", productAsc)}
              </button>
            </th>
            <th class:col-hidden={productHiddenColumns.includes("trend")}>{t("economy.colTrend")}</th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("supply")}>
              <button class="sort" onclick={() => sortProducts("supply")}>
                {t("economy.colSupply")}{sortMark(productSort === "supply", productAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("demand")}>
              <button class="sort" onclick={() => sortProducts("demand")}>
                {t("economy.colDemand")}{sortMark(productSort === "demand", productAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("maxDemand")}>{t("economy.colMaxDemand")}</th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("consumption")}>
              <button class="sort" onclick={() => sortProducts("consumption")}>
                {t("economy.colConsumption")}{sortMark(productSort === "consumption", productAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("actualSupply")}>
              <button class="sort" onclick={() => sortProducts("actualSupply")}>
                {t("economy.colActualSupply")}{sortMark(productSort === "actualSupply", productAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("overproduced")}>
              <button class="sort" onclick={() => sortProducts("overproduced")}>
                {t("economy.colOverproduced")}{sortMark(productSort === "overproduced", productAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("valueAdded")}>
              <button class="sort" onclick={() => sortProducts("valueAdded")}>
                {t("economy.colValueAdded")}{sortMark(productSort === "valueAdded", productAsc)}
              </button>
            </th>
            <th class="num" class:col-hidden={productHiddenColumns.includes("valueAddedReal")}>
              <button class="sort" onclick={() => sortProducts("valueAddedReal")}>
                {t("economy.colValueAddedReal")}{sortMark(productSort === "valueAddedReal", productAsc)}
              </button>
            </th>
          </tr>
        </thead>
        <tbody>
          {#each filteredProducts as p (p.name)}
            <tr
              class:selected={selectedProductObj?.name === p.name}
              onclick={() => (selectedProduct = p.name)}
            >
              <td class:col-hidden={productHiddenColumns.includes("product")}>
                <span class="tag">
                  <ProductIcon name={p.name} color={productColor(p)} />
                  <span>{p.displayName}</span>
                  {#if p.displayName.toLowerCase() !== p.name}
                    <small class="muted code">{p.name}</small>
                  {/if}
                </span>
              </td>
              <td class:col-hidden={productHiddenColumns.includes("category")}>{categoryLabel(p.category)}</td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("price")}>{formatPrice(p.price)}</td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("basePrice")}>{formatPrice(p.basePrice)}</td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("inflation")}>{formatPercent(p.inflation)}</td>
              <td class:up={p.trend === "UP"} class:down={p.trend === "DOWN"} class:col-hidden={productHiddenColumns.includes("trend")}>
                {p.trend === "UP"
                  ? t("economy.trend.up")
                  : p.trend === "DOWN"
                    ? t("economy.trend.down")
                    : "—"}
              </td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("supply")}>{formatCompact(p.supply)}</td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("demand")}>{formatCompact(p.demand)}</td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("maxDemand")}>{formatCompact(p.maxDemand)}</td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("consumption")}>{formatCompact(p.consumption)}</td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("actualSupply")}>{formatCompact(p.actualSupply)}</td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("overproduced")}>{formatPercent(p.overproduced)}</td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("valueAdded")} title={formatMoney(p.valueAdded)}>{formatMoney(p.valueAdded)}</td>
              <td class="num" class:col-hidden={productHiddenColumns.includes("valueAddedReal")} title={formatMoney(p.valueAddedReal)}>{formatMoney(p.valueAddedReal)}</td>
            </tr>
          {:else}
            <tr>
              <td colspan="14" class="muted pad">{t("economy.products.noMatch")}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    {#if selectedProductObj}
      {@const p = selectedProductObj}
      <section class="detail">
        <div class="detail-head">
          <div>
            <h2 class="with-flag">
              <ProductIcon name={p.name} color={productColor(p)} big />
              <span>{p.displayName}</span>
              <span class="badge">{categoryLabel(p.category)}</span>
              <span class:up={p.trend === "UP"} class:down={p.trend === "DOWN"} class="trend">
                {trendLabel(p.trend)}
              </span>
            </h2>
            <p class="muted">
              {t("economy.productDetail.meta", {
                name: p.name,
                price: formatPrice(p.price),
                change: signedPrice(p.priceChange),
              })}
            </p>
          </div>
          <div class="detail-meta">
            <span class="muted">{t("economy.productDetail.currentVsBase")}</span>
            <strong>{formatPercent(p.inflation)}</strong>
          </div>
        </div>

        <div class="stat-row">
          <div class="stat accent">
            <span class="muted">{t("economy.productDetail.currentPrice")}</span>
            <strong>{formatPrice(p.price)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.productDetail.basePrice")}</span>
            <strong>{formatPrice(p.basePrice)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.productDetail.priceRange")}</span>
            <strong>{formatPrice(p.minPrice)} – {formatPrice(p.maxPrice)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.colInflation")}</span>
            <strong>{formatPercent(p.inflation)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.colSupply")}</span>
            <strong>{formatCompact(p.supply)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.productDetail.realDemand")}</span>
            <strong>{formatCompact(p.demand)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.productDetail.maxDemand")}</span>
            <strong>{formatCompact(p.maxDemand)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.productDetail.worldConsumption")}</span>
            <strong>{formatCompact(p.consumption)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.colActualSupply")}</span>
            <strong>{formatCompact(p.actualSupply)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.productDetail.overproduction")}</span>
            <strong>{formatPercent(p.overproduced)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.productDetail.worldMarketPool")}</span>
            <strong>{formatCompact(p.worldmarketPool)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.productDetail.soldWorldMarket")}</span>
            <strong>{formatCompact(p.actualSoldWorld)}</strong>
          </div>
          <div class="stat accent">
            <span class="muted">{t("economy.colValueAdded")}</span>
            <strong>{formatMoney(p.valueAdded)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.colValueAddedReal")}</span>
            <strong>{formatMoney(p.valueAddedReal)}</strong>
          </div>
        </div>

        <div class="detail-grid">
          <div>
            <h3>{t("economy.productDetail.countriesBySold")}</h3>
            <EcoBarChart
              categories={productChart.labels}
              fullLabels={productChart.fullLabels}
              flagTags={productChart.flagTags}
              values={productChart.values}
              formatter={(v) => t("economy.unitsValue", { value: formatCompact(v) })}
              height={220}
              color="#7fb3d5"
              ariaLabel={t("economy.productDetail.soldAria", { product: p.displayName })}
              emptyText={t("economy.productDetail.soldEmpty")}
            />
          </div>
          <div>
            <h3>{t("economy.productDetail.topProducers")}</h3>
            <div class="bar-list">
              {#each productTopRows as r (r.country.tag)}
                <div class="bar-row static">
                  <div class="bar-label">
                    <span class="tag">
                      <Flag tag={r.country.tag} />
                      <span>{r.country.name}</span>
                    </span>
                    <span class="muted">
                      {t("economy.unitsValue", { value: formatCompact(r.sold) })}
                    </span>
                  </div>
                  <div class="bar alt">
                    <span style={`width:${barWidth(r.sold, productTopMax)}`}></span>
                  </div>
                </div>
              {:else}
                <p class="muted">{t("economy.productDetail.producersEmpty")}</p>
              {/each}
            </div>
          </div>
        </div>

        <h3>{t("economy.productDetail.breakdownByCountry")}</h3>
        <div class="table-wrap inner">
          <table>
            <thead>
              <tr>
                <th>{t("economy.colCountry")}</th>
                <th class="num">{t("economy.colTotalSupply")}</th>
                <th class="num">{t("economy.colSoldDomestic")}</th>
                <th class="num">{t("economy.colSold")}</th>
                <th class="num">{t("economy.colBought")}</th>
                <th class="num">{t("economy.colImported")}</th>
                <th class="num">{t("economy.colExported")}</th>
                <th class="num">{t("economy.colGdpUnits")}</th>
                <th class="num">{t("economy.colValueAdded")}</th>
                <th class="num">{t("economy.colValueAddedReal")}</th>
              </tr>
            </thead>
            <tbody>
              {#each productCountryRows as r (r.country.tag)}
                <tr class="clickable" onclick={() => { selectedTag = r.country.tag; view = "countries"; }}>
                  <td>
                    <span class="tag" title={r.country.name}>
                      <Flag tag={r.country.tag} />
                      <span>{r.country.name}</span>
                    </span>
                  </td>
                  <td class="num">{formatCompact(r.totalSupply)}</td>
                  <td class="num">{formatCompact(r.soldDomestic)}</td>
                  <td class="num">{formatCompact(r.sold)}</td>
                  <td class="num">{formatCompact(r.bought)}</td>
                  <td class="num">{formatCompact(r.imported)}</td>
                  <td class="num">{formatCompact(r.exported)}</td>
                  <td class="num">{formatCompact(r.gdp)}</td>
                  <td class="num" title={formatMoney(r.valueAdded)}>{formatMoney(r.valueAdded)}</td>
                  <td class="num" title={formatMoney(r.valueAddedReal)}>{formatMoney(r.valueAddedReal)}</td>
                </tr>
              {:else}
                <tr>
                  <td colspan="10" class="muted pad">
                    {t("economy.productDetail.noMovements")}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    {/if}
  {/if}
</div>

<style>
  .economy {
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
  }
  .head-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.7rem;
    flex-wrap: wrap;
  }
  .date-note {
    font-size: 0.8rem;
  }
  .segmented {
    display: inline-flex;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
  }
  .segmented button {
    border: none;
    border-radius: 0;
    background: var(--panel);
    padding: 0.4rem 0.75rem;
    font-size: 0.82rem;
  }
  .segmented button.active {
    background: var(--accent);
    color: #1a1600;
    font-weight: 600;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(165px, 1fr));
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
  .card strong {
    font-size: 1rem;
  }
  .card small {
    font-size: 0.7rem;
    display: block;
    font-weight: 400;
  }
  .with-flag {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }
  .panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.75rem 0.9rem;
    min-width: 0;
  }
  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.35rem;
  }
  .panel-head.second {
    margin-top: 0.8rem;
  }
  .panel-head h2 {
    margin: 0;
    font-size: 0.96rem;
  }
  .small {
    font-size: 0.75rem;
  }
  .note {
    font-size: 0.74rem;
    margin: 0.5rem 0 0;
    line-height: 1.35;
  }
  .sphere-note {
    margin: 0;
  }
  .sphere-charts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 0.8rem;
    margin-top: 0.4rem;
  }
  .sphere-charts > div {
    min-width: 0;
  }
  .sphere-products {
    margin-bottom: 0.3rem;
  }
  .sphere-panel .badges {
    margin-top: 0;
  }
  .badge.sphere {
    background: rgba(127, 179, 213, 0.22);
    color: #a9d3ef;
  }
  .badge.puppet {
    background: rgba(210, 106, 92, 0.25);
    color: #ffb4a8;
  }
  .badge.substate {
    background: rgba(201, 162, 39, 0.22);
    color: #e8c557;
  }
  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    margin-top: 0.25rem;
  }
  .badges .badge {
    margin-right: 0;
  }
  .stat-row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 0.45rem;
    margin-top: 0.3rem;
  }
  .stat {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.42rem 0.55rem;
    display: flex;
    flex-direction: column;
    gap: 0.12rem;
    min-width: 0;
  }
  .stat.accent {
    border-color: var(--accent);
  }
  .stat strong {
    font-size: 0.92rem;
  }
  .stat small {
    font-size: 0.7rem;
  }
  .mini-stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 0.45rem;
    margin-top: 0.45rem;
  }
  .mini-stats > div {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.42rem 0.55rem;
    display: flex;
    flex-direction: column;
    gap: 0.12rem;
    font-size: 0.76rem;
  }
  .mini-stats strong {
    font-size: 0.86rem;
  }
  .mini-stats small {
    font-size: 0.68rem;
  }
  .two-col {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(330px, 1fr));
    gap: 0.7rem;
  }
  .bar-list {
    display: flex;
    flex-direction: column;
    margin-top: 0.35rem;
  }
  .bar-row {
    display: flex;
    flex-direction: column;
    gap: 0.18rem;
    padding: 0.28rem 0;
    border: none;
    background: transparent;
    border-radius: 0;
    width: 100%;
    text-align: left;
    font-size: 0.8rem;
    cursor: pointer;
  }
  .bar-row.static {
    cursor: default;
  }
  .bar-row:not(.static):hover {
    background: rgba(255, 255, 255, 0.03);
  }
  .bar-label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
  }
  .bar-label .tag {
    min-width: 0;
  }
  .bar-label .tag > span:last-child {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar {
    height: 6px;
    border-radius: 3px;
    background: var(--panel-2);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: linear-gradient(90deg, var(--accent), #e8c557);
    border-radius: 3px;
  }
  .bar.alt span {
    background: linear-gradient(90deg, var(--accent-2), #a9d3ef);
  }
  .toolbar {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    flex-wrap: wrap;
  }
  .toolbar input[type="search"] {
    flex: 1;
    min-width: 200px;
    max-width: 420px;
  }
  .toolbar select {
    width: auto;
  }
  .count {
    font-size: 0.8rem;
    margin-left: auto;
  }
  .table-wrap {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: auto;
    max-height: 40vh;
  }
  .table-wrap.inner {
    max-height: 36vh;
  }
  .code {
    font-size: 0.68rem;
    font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  }
  button.sort {
    border: none;
    background: transparent;
    padding: 0;
    border-radius: 0;
    color: inherit;
    font-weight: 600;
    font-size: inherit;
    white-space: nowrap;
  }
  button.sort:hover {
    color: var(--accent);
  }
  th.num button.sort {
    text-align: right;
  }
  tr.clickable {
    cursor: pointer;
  }
  tr.clickable:hover {
    background: var(--panel-2);
  }
  .up {
    color: #9fe0a8;
  }
  .down {
    color: #f2a29a;
  }
  .trend {
    font-size: 0.8rem;
    font-weight: 600;
  }
  .detail {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.8rem 0.9rem;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  .detail-head {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .detail-head h2 {
    margin: 0 0 0.25rem;
    font-size: 1.05rem;
  }
  .detail-head p {
    margin: 0;
    font-size: 0.8rem;
  }
  .detail-meta {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 0.1rem;
    font-size: 0.8rem;
  }
  .detail-meta strong {
    font-size: 1.05rem;
  }
  .detail-actions {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 0.35rem;
  }
  h3 {
    margin: 0.35rem 0 0.25rem;
    font-size: 0.88rem;
  }
  .detail-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 0.9rem;
    margin-top: 0.25rem;
  }
  .png-msg {
    margin: 0.15rem 0 0;
    font-size: 0.76rem;
    overflow-wrap: anywhere;
  }
  .png-msg.error {
    color: #ffb4a8;
  }
</style>

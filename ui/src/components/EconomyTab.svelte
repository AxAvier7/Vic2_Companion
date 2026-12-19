<script lang="ts">
  import type {
    EconomyContext,
    EconomyCountry,
    EconomyProduct,
    ExportOption,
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
  import EcoBarChart from "./EcoBarChart.svelte";
  import ExportMenu from "./ExportMenu.svelte";
  import Flag from "./Flag.svelte";

  let { economy, elapsedMs = 0 }: { economy: EconomyContext; elapsedMs?: number } = $props();

  const exportOptions: ExportOption[] = [
    { kind: "economy-json", label: "JSON completo", ext: "json", filter: "JSON" },
    { kind: "economy-summary-csv", label: "CSV de resumen", ext: "csv", filter: "CSV" },
    { kind: "economy-countries-csv", label: "CSV de países", ext: "csv", filter: "CSV" },
    { kind: "economy-products-csv", label: "CSV de productos", ext: "csv", filter: "CSV" },
  ];

  let gdpChart = $state<{ pngDataUrl: (title?: string) => string | null } | null>(null);
  let pngBusy = $state(false);
  let pngMsg = $state("");
  let pngError = $state("");

  async function exportGdpPng() {
    pngMsg = "";
    pngError = "";
    const dataUrl = gdpChart?.pngDataUrl(`Top países por PIB · ${economy.metadata.date}`);
    if (!dataUrl) {
      pngError = "La gráfica aún no está lista.";
      return;
    }
    pngBusy = true;
    try {
      const path = await pickExportPath(
        exportFileName("vic2-pib-paises", economy.metadata.date, "png"),
        "png",
        "Imagen PNG",
      );
      if (!path) return;
      const result = await savePngDataUrl(dataUrl, path);
      pngMsg = `PNG exportado: ${result.path}`;
    } catch (e) {
      pngError = String(e);
    } finally {
      pngBusy = false;
    }
  }

  type View = "summary" | "countries" | "products";
  type CountrySort =
    | "rank"
    | "name"
    | "gdp"
    | "gdpPerCapita"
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
    | "overproduced";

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
    gdpPounds: number;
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
    gdpPounds: number;
  }

  let view = $state<View>("summary");
  let countryQuery = $state("");
  let countrySort = $state<CountrySort>("rank");
  let countryAsc = $state(true);
  let selectedTag = $state("");
  let productQuery = $state("");
  let productCategory = $state("all");
  let productSort = $state<ProductSort>("name");
  let productAsc = $state(true);
  let selectedProduct = $state("");

  // Reset filters and selections whenever another save is analysed.
  $effect(() => {
    const e = economy;
    selectedTag =
      e.metadata.player && e.countries.some((c) => c.tag === e.metadata.player)
        ? e.metadata.player
        : (e.countries[0]?.tag ?? "");
    selectedProduct = e.products[0]?.name ?? "";
    countryQuery = "";
    productQuery = "";
    productCategory = "all";
    countrySort = "rank";
    countryAsc = true;
    productSort = "name";
    productAsc = true;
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
  const categoriesList = $derived(
    [...new Set(economy.products.map((p) => p.category))].sort((a, b) =>
      categoryLabel(a).localeCompare(categoryLabel(b), "es"),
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
      return [c.tag, c.name, c.government, prettyId(c.government)]
        .join(" ")
        .toLowerCase()
        .includes(q);
    });
    const dir = countryAsc ? 1 : -1;
    return [...list].sort((a, b) => {
      let primary: number;
      if (countrySort === "name") {
        primary = (a.name || a.tag).localeCompare(b.name || b.tag, "es");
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
        gdpPounds: s.gdp * price,
        maxDemand: s.maxDemand,
      });
    }
    rows.sort((a, b) => b.gdpPounds - a.gdpPounds || b.sold - a.sold);
    return rows.filter(
      (r) =>
        r.gdpUnits > 0 ||
        r.sold > 0 ||
        r.bought > 0 ||
        r.exported > 0 ||
        r.imported > 0 ||
        r.totalSupply > 0 ||
        r.soldDomestic > 0,
    );
  });

  const countryTopRows = $derived(countryRows.filter((r) => r.gdpPounds > 0).slice(0, 8));
  const countryTopMax = $derived(Math.max(1, ...countryTopRows.map((r) => r.gdpPounds)));
  const countryChart = $derived.by(() => {
    const top = countryRows.filter((r) => r.gdpPounds > 0).slice(0, 10);
    return {
      labels: top.map((r) => shortLabel(r.display, 13)),
      fullLabels: top.map((r) => r.display),
      values: top.map((r) => r.gdpPounds),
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
        primary = (a.displayName || a.name).localeCompare(b.displayName || b.name, "es");
      } else if (productSort === "category") {
        primary = categoryLabel(a.category).localeCompare(categoryLabel(b.category), "es");
      } else {
        primary = a[productSort] - b[productSort];
      }
      if (primary !== 0) return primary * dir;
      return (a.displayName || a.name).localeCompare(b.displayName || b.name, "es");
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
        gdpPounds: s.gdp * p.price,
      });
    }
    rows.sort((a, b) => b.sold - a.sold || b.gdpPounds - a.gdpPounds);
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
    const text = n.toLocaleString("es-ES", { maximumFractionDigits: digits });
    return n > 0 ? `+${text}` : text;
  }
</script>

<div class="economy">
  <div class="head-row">
    <div class="segmented" role="group" aria-label="Sección de economía">
      <button class:active={view === "summary"} onclick={() => (view = "summary")}>
        Resumen
      </button>
      <button class:active={view === "countries"} onclick={() => (view = "countries")}>
        Países ({economy.countries.length})
      </button>
      <button class:active={view === "products"} onclick={() => (view = "products")}>
        Productos ({economy.products.length})
      </button>
    </div>
    <span class="muted date-note">
      {economy.metadata.date} · {economy.popCount.toLocaleString("es-ES")} POPs{#if elapsedMs > 0}{` · análisis en ${Math.round(elapsedMs)} ms`}{/if}
    </span>
    <ExportMenu
      prefix="vic2-economia"
      gameDate={economy.metadata.date}
      options={exportOptions}
    />
  </div>

  {#if view === "summary"}
    <div class="cards">
      <div class="card">
        <span class="muted">Fecha</span>
        <strong>{economy.metadata.date || "-"}</strong>
        <small class="muted">Inicio: {economy.metadata.start_date || "-"}</small>
      </div>
      <div class="card">
        <span class="muted">País jugador</span>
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
        <span class="muted">PIB total (países)</span>
        <strong>{formatMoney(economy.summary.totalGdp)}</strong>
        <small class="muted">{economy.summary.countriesCount} países</small>
      </div>
      <div class="card">
        <span class="muted">Población total</span>
        <strong>{formatCompact(economy.summary.totalPopulation)}</strong>
        <small class="muted">{economy.popCount.toLocaleString("es-ES")} POPs</small>
      </div>
      <div class="card">
        <span class="muted">Consumo (compras)</span>
        <strong>{formatMoney(economy.summary.totalConsumption)}</strong>
      </div>
      <div class="card">
        <span class="muted">Exportaciones</span>
        <strong>{formatMoney(economy.summary.totalExport)}</strong>
      </div>
      <div class="card">
        <span class="muted">Importaciones</span>
        <strong>{formatMoney(economy.summary.totalImport)}</strong>
      </div>
      <div class="card">
        <span class="muted">Ingresos de oro</span>
        <strong>{formatMoney(economy.summary.goldIncome)}</strong>
      </div>
    </div>

    <section class="panel">
      <div class="panel-head">
        <h2>Mercado mundial</h2>
        <span class="muted small">{economy.summary.goodsCount} productos</span>
      </div>
      <div class="stat-row">
        <div class="stat">
          <span class="muted">Precio medio ponderado</span>
          <strong>{formatPrice(economy.summary.worldAvgPrice)}</strong>
          <small class="muted">Base: {formatPrice(economy.summary.worldAvgBasePrice)}</small>
        </div>
        <div class="stat">
          <span class="muted">Oferta valorada</span>
          <strong>{formatMoney(economy.summary.worldProductSupply)}</strong>
        </div>
        <div class="stat">
          <span class="muted">Consumo valorado</span>
          <strong>{formatMoney(economy.summary.worldProductConsumption)}</strong>
        </div>
        <div class="stat">
          <span class="muted">Demanda valorada</span>
          <strong>{formatMoney(economy.summary.worldProductDemand)}</strong>
        </div>
        <div class="stat">
          <span class="muted">Demanda máxima</span>
          <strong>{formatMoney(economy.summary.worldProductMaxDemand)}</strong>
        </div>
        <div class="stat">
          <span class="muted">Producción real</span>
          <strong>{formatMoney(economy.summary.worldProductActualSupply)}</strong>
        </div>
      </div>
      <p class="note muted">
        Oferta, demanda y producción están valoradas a precio de mercado. El PIB de cada país se
        calcula en libras sumando el valor de lo vendido por cada sector, descontando insumos.
      </p>
    </section>

    <div class="two-col">
      <section class="panel">
        <div class="panel-head">
          <h2>Top 10 países por PIB</h2>
          <button
            class="secondary"
            onclick={() => void exportGdpPng()}
            disabled={pngBusy}
            title="Exportar esta gráfica como imagen PNG"
          >
            {pngBusy ? "Exportando…" : "PNG"}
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
          ariaLabel="PIB de los principales países"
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
          <h2>Productos más inflados</h2>
          <span class="muted small">precio actual / precio base</span>
        </div>
        <div class="bar-list">
          {#each topInflation as p (p.name)}
            <button
              class="bar-row"
              onclick={() => { selectedProduct = p.name; view = "products"; }}
            >
              <div class="bar-label">
                <span class="tag">
                  <span class="swatch" style={`background:${productColor(p)}`}></span>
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
            <p class="muted">Sin datos de precios.</p>
          {/each}
        </div>

        <div class="panel-head second">
          <h2>Mayor consumo por valor</h2>
        </div>
        <div class="bar-list">
          {#each topConsumption as { product, value } (product.name)}
            <button
              class="bar-row"
              onclick={() => { selectedProduct = product.name; view = "products"; }}
            >
              <div class="bar-label">
                <span class="tag">
                  <span class="swatch" style={`background:${productColor(product)}`}></span>
                  <span>{product.displayName}</span>
                </span>
                <span class="muted">{formatMoney(value)}</span>
              </div>
              <div class="bar alt">
                <span style={`width:${barWidth(value, topConsumptionMax)}`}></span>
              </div>
            </button>
          {:else}
            <p class="muted">Sin consumo registrado.</p>
          {/each}
        </div>
      </section>
    </div>
  {:else if view === "countries"}
    <div class="toolbar">
      <input
        type="search"
        placeholder="Buscar país, etiqueta o gobierno…"
        bind:value={countryQuery}
        aria-label="Buscar países"
      />
      <span class="muted count">{filteredCountries.length} de {economy.countries.length}</span>
    </div>

    <div class="table-wrap">
      <table>
        <thead>
          <tr>
            <th class="num">
              <button class="sort" onclick={() => sortCountries("rank")}>
                #{sortMark(countrySort === "rank", countryAsc)}
              </button>
            </th>
            <th>
              <button class="sort" onclick={() => sortCountries("name")}>
                País{sortMark(countrySort === "name", countryAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortCountries("gdp")}>
                PIB £{sortMark(countrySort === "gdp", countryAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortCountries("gdpPerCapita")}>
                PIB/hab{sortMark(countrySort === "gdpPerCapita", countryAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortCountries("population")}>
                Población{sortMark(countrySort === "population", countryAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortCountries("unemploymentRgo")}>
                Desemp. RGO{sortMark(countrySort === "unemploymentRgo", countryAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortCountries("unemploymentFactory")}>
                Desemp. fábrica{sortMark(countrySort === "unemploymentFactory", countryAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortCountries("goldIncome")}>
                Oro £{sortMark(countrySort === "goldIncome", countryAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortCountries("exported")}>
                Export.{sortMark(countrySort === "exported", countryAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortCountries("imported")}>
                Import.{sortMark(countrySort === "imported", countryAsc)}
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
              <td class="num muted">{c.rank}</td>
              <td>
                <span class="tag" title={`${c.name} (${c.tag})`}>
                  <Flag tag={c.tag} />
                  <span>{c.name}</span>
                  {#if c.name !== c.tag}
                    <small class="muted code">{c.tag}</small>
                  {/if}
                </span>
              </td>
              <td class="num" title={formatMoney(c.gdp)}>{formatMoney(c.gdp)}</td>
              <td class="num">{formatPerCapita(c.gdpPerCapita)}</td>
              <td class="num" title={c.population.toLocaleString("es-ES")}>
                {formatCompact(c.population)}
              </td>
              <td class="num">{formatPercent(c.unemploymentRgo)}</td>
              <td class="num">{formatPercent(c.unemploymentFactory)}</td>
              <td class="num">{formatCompact(c.goldIncome)}</td>
              <td class="num">{formatMoney(c.exported)}</td>
              <td class="num">{formatMoney(c.imported)}</td>
            </tr>
          {:else}
            <tr>
              <td colspan="10" class="muted pad">Ningún país coincide con la búsqueda.</td>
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
                <span class="badge active">País jugador</span>
              {/if}
            </h2>
            <p class="muted">
              {c.tag} · {prettyId(c.government) || "gobierno desconocido"} · {formatPercent(
                c.gdpPart,
                2,
              )} del PIB total
            </p>
          </div>
          <div class="detail-meta">
            <span class="muted">PIB</span>
            <strong>{formatMoney(c.gdp)}</strong>
          </div>
        </div>

        <div class="stat-row">
          <div class="stat accent">
            <span class="muted">PIB total</span>
            <strong>{formatMoney(c.gdp)}</strong>
          </div>
          <div class="stat">
            <span class="muted">PIB per cápita</span>
            <strong>{formatPerCapita(c.gdpPerCapita)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Población</span>
            <strong>{formatCompact(c.population)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Ingresos de oro</span>
            <strong>{formatMoney(c.goldIncome)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Empleo RGO</span>
            <strong>{formatCompact(c.employmentRgo)} / {formatCompact(c.workforceRgo)}</strong>
            <small class="muted">Desempleo {formatPercent(c.unemploymentRgo)}</small>
          </div>
          <div class="stat">
            <span class="muted">Empleo fábricas</span>
            <strong>{formatCompact(c.employmentFactory)} / {formatCompact(c.workforceFactory)}</strong>
            <small class="muted">Desempleo {formatPercent(c.unemploymentFactory)}</small>
          </div>
          <div class="stat">
            <span class="muted">Salarios RGO</span>
            <strong>{formatMoney(c.wagesRgo)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Salarios fábricas</span>
            <strong>{formatMoney(c.wagesFactory)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Producción vendida</span>
            <strong>{formatMoney(c.sold)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Compras (consumo)</span>
            <strong>{formatMoney(c.bought)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Exportaciones</span>
            <strong>{formatMoney(c.exported)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Importaciones</span>
            <strong>{formatMoney(c.imported)}</strong>
          </div>
        </div>

        <div class="detail-grid">
          <div>
            <h3>Contribución al PIB por bien</h3>
            <EcoBarChart
              categories={countryChart.labels}
              fullLabels={countryChart.fullLabels}
              values={countryChart.values}
              formatter={formatMoney}
              height={220}
              ariaLabel={`PIB por producto de ${c.name}`}
              emptyText="Este país no tiene producción vendida registrada."
            />
          </div>
          <div>
            <h3>Mayores sectores por PIB</h3>
            <div class="bar-list">
              {#each countryTopRows as r (r.key)}
                <div class="bar-row static">
                  <div class="bar-label">
                    <span class="tag">
                      <span class="swatch" style={`background:${r.color}`}></span>
                      <span>{r.display}</span>
                    </span>
                    <span class="muted">{formatMoney(r.gdpPounds)}</span>
                  </div>
                  <div class="bar">
                    <span style={`width:${barWidth(r.gdpPounds, countryTopMax)}`}></span>
                  </div>
                </div>
              {:else}
                <p class="muted">Sin sectores productivos con PIB positivo.</p>
              {/each}
            </div>
          </div>
        </div>

        <h3>Desglose por producto</h3>
        <div class="table-wrap inner">
          <table>
            <thead>
              <tr>
                <th>Producto</th>
                <th class="num">Precio</th>
                <th class="num">Oferta total</th>
                <th class="num">Vendido doméstico</th>
                <th class="num">Vendido</th>
                <th class="num">Comprado</th>
                <th class="num">Importado</th>
                <th class="num">Exportado</th>
                <th class="num">PIB (uds)</th>
                <th class="num">PIB £</th>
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
                      <span class="swatch" style={`background:${r.color}`}></span>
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
                  <td class="num" title={formatMoney(r.gdpPounds)}>{formatMoney(r.gdpPounds)}</td>
                </tr>
              {:else}
                <tr>
                  <td colspan="10" class="muted pad">Sin movimientos de productos.</td>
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
        placeholder="Buscar producto…"
        bind:value={productQuery}
        aria-label="Buscar productos"
      />
      <select bind:value={productCategory} aria-label="Filtrar por categoría">
        <option value="all">Todas las categorías</option>
        {#each categoriesList as category}
          <option value={category}>{categoryLabel(category)}</option>
        {/each}
      </select>
      <span class="muted count">{filteredProducts.length} de {economy.products.length}</span>
    </div>

    <div class="table-wrap">
      <table>
        <thead>
          <tr>
            <th>
              <button class="sort" onclick={() => sortProducts("name")}>
                Producto{sortMark(productSort === "name", productAsc)}
              </button>
            </th>
            <th>
              <button class="sort" onclick={() => sortProducts("category")}>
                Categoría{sortMark(productSort === "category", productAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortProducts("price")}>
                Precio £{sortMark(productSort === "price", productAsc)}
              </button>
            </th>
            <th class="num">Base £</th>
            <th class="num">
              <button class="sort" onclick={() => sortProducts("inflation")}>
                Inflación{sortMark(productSort === "inflation", productAsc)}
              </button>
            </th>
            <th>Tendencia</th>
            <th class="num">
              <button class="sort" onclick={() => sortProducts("supply")}>
                Oferta{sortMark(productSort === "supply", productAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortProducts("demand")}>
                Demanda{sortMark(productSort === "demand", productAsc)}
              </button>
            </th>
            <th class="num">Máx. demanda</th>
            <th class="num">
              <button class="sort" onclick={() => sortProducts("consumption")}>
                Consumo{sortMark(productSort === "consumption", productAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortProducts("actualSupply")}>
                Producción real{sortMark(productSort === "actualSupply", productAsc)}
              </button>
            </th>
            <th class="num">
              <button class="sort" onclick={() => sortProducts("overproduced")}>
                Sobreprod.{sortMark(productSort === "overproduced", productAsc)}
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
              <td>
                <span class="tag">
                  <span class="swatch" style={`background:${productColor(p)}`}></span>
                  <span>{p.displayName}</span>
                  {#if p.displayName.toLowerCase() !== p.name}
                    <small class="muted code">{p.name}</small>
                  {/if}
                </span>
              </td>
              <td>{categoryLabel(p.category)}</td>
              <td class="num">{formatPrice(p.price)}</td>
              <td class="num">{formatPrice(p.basePrice)}</td>
              <td class="num">{formatPercent(p.inflation)}</td>
              <td class:up={p.trend === "UP"} class:down={p.trend === "DOWN"}>
                {p.trend === "UP" ? "▲ Sube" : p.trend === "DOWN" ? "▼ Baja" : "—"}
              </td>
              <td class="num">{formatCompact(p.supply)}</td>
              <td class="num">{formatCompact(p.demand)}</td>
              <td class="num">{formatCompact(p.maxDemand)}</td>
              <td class="num">{formatCompact(p.consumption)}</td>
              <td class="num">{formatCompact(p.actualSupply)}</td>
              <td class="num">{formatPercent(p.overproduced)}</td>
            </tr>
          {:else}
            <tr>
              <td colspan="12" class="muted pad">Ningún producto coincide con el filtro.</td>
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
              <span class="swatch big" style={`background:${productColor(p)}`}></span>
              <span>{p.displayName}</span>
              <span class="badge">{categoryLabel(p.category)}</span>
              <span class:up={p.trend === "UP"} class:down={p.trend === "DOWN"} class="trend">
                {trendLabel(p.trend)}
              </span>
            </h2>
            <p class="muted">
              {p.name} · precio {formatPrice(p.price)} ({signed(p.priceChange, 2)} £)
            </p>
          </div>
          <div class="detail-meta">
            <span class="muted">Precio actual / base</span>
            <strong>{formatPercent(p.inflation)}</strong>
          </div>
        </div>

        <div class="stat-row">
          <div class="stat accent">
            <span class="muted">Precio actual</span>
            <strong>{formatPrice(p.price)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Precio base</span>
            <strong>{formatPrice(p.basePrice)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Rango de precio (×1/5 … ×5)</span>
            <strong>{formatPrice(p.minPrice)} – {formatPrice(p.maxPrice)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Inflación</span>
            <strong>{formatPercent(p.inflation)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Oferta</span>
            <strong>{formatCompact(p.supply)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Demanda real</span>
            <strong>{formatCompact(p.demand)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Demanda máxima</span>
            <strong>{formatCompact(p.maxDemand)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Consumo mundial</span>
            <strong>{formatCompact(p.consumption)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Producción real</span>
            <strong>{formatCompact(p.actualSupply)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Sobreproducción</span>
            <strong>{formatPercent(p.overproduced)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Pool de mercado mundial</span>
            <strong>{formatCompact(p.worldmarketPool)}</strong>
          </div>
          <div class="stat">
            <span class="muted">Vendido en mercado mundial</span>
            <strong>{formatCompact(p.actualSoldWorld)}</strong>
          </div>
        </div>

        <div class="detail-grid">
          <div>
            <h3>Países por producción vendida (unidades)</h3>
            <EcoBarChart
              categories={productChart.labels}
              fullLabels={productChart.fullLabels}
              flagTags={productChart.flagTags}
              values={productChart.values}
              formatter={(v) => `${formatCompact(v)} uds`}
              height={220}
              color="#7fb3d5"
              ariaLabel={`Producción vendida de ${p.displayName} por país`}
              emptyText="Ningún país vendió este producto en el mercado."
            />
          </div>
          <div>
            <h3>Mayores productores</h3>
            <div class="bar-list">
              {#each productTopRows as r (r.country.tag)}
                <div class="bar-row static">
                  <div class="bar-label">
                    <span class="tag">
                      <Flag tag={r.country.tag} />
                      <span>{r.country.name}</span>
                    </span>
                    <span class="muted">{formatCompact(r.sold)} uds</span>
                  </div>
                  <div class="bar alt">
                    <span style={`width:${barWidth(r.sold, productTopMax)}`}></span>
                  </div>
                </div>
              {:else}
                <p class="muted">Sin productores registrados.</p>
              {/each}
            </div>
          </div>
        </div>

        <h3>Desglose por país</h3>
        <div class="table-wrap inner">
          <table>
            <thead>
              <tr>
                <th>País</th>
                <th class="num">Oferta total</th>
                <th class="num">Vendido doméstico</th>
                <th class="num">Vendido</th>
                <th class="num">Comprado</th>
                <th class="num">Importado</th>
                <th class="num">Exportado</th>
                <th class="num">PIB (uds)</th>
                <th class="num">PIB £</th>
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
                  <td class="num" title={formatMoney(r.gdpPounds)}>{formatMoney(r.gdpPounds)}</td>
                </tr>
              {:else}
                <tr>
                  <td colspan="9" class="muted pad">Sin movimientos registrados para este producto.</td>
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
  .swatch {
    width: 11px;
    height: 11px;
    border-radius: 2px;
    border: 1px solid rgba(255, 255, 255, 0.25);
    display: inline-block;
    flex-shrink: 0;
  }
  .swatch.big {
    width: 16px;
    height: 16px;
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

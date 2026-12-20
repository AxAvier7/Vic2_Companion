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
  import type {
    CountryDelta,
    ExportOption,
    ProductDelta,
    SnapshotComparison,
    SnapshotSummary,
    SnapshotWar,
  } from "../lib/types";
  import Flag from "./Flag.svelte";
  import ProductIcon from "./ProductIcon.svelte";

  let { refreshKey = 0 }: { refreshKey?: number } = $props();

  const desktop = isTauri();

  let items = $state<SnapshotSummary[]>([]);
  let loading = $state(false);
  let error = $state("");
  let notice = $state("");
  let dir = $state("");
  let fromId = $state("");
  let toId = $state("");
  let comparison = $state<SnapshotComparison | null>(null);
  let compareLoading = $state(false);
  let compareError = $state("");
  let busyId = $state("");
  let cmpBusy = $state("");
  let countryQuery = $state("");
  let productQuery = $state("");
  let showAllCountries = $state(false);
  let showAllProducts = $state(false);

  const countryExports: ExportOption[] = [
    { kind: "comparison-json", label: "JSON completo", ext: "json", filter: "JSON" },
    { kind: "comparison-summary-csv", label: "CSV resumen", ext: "csv", filter: "CSV" },
    { kind: "comparison-countries-csv", label: "CSV países", ext: "csv", filter: "CSV" },
    { kind: "comparison-products-csv", label: "CSV productos", ext: "csv", filter: "CSV" },
    { kind: "comparison-wars-csv", label: "CSV guerras", ext: "csv", filter: "CSV" },
  ];

  function formatSaved(ms: number): string {
    if (!Number.isFinite(ms) || ms <= 0) return "-";
    try {
      return new Date(ms).toLocaleString("es-ES", {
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

  function percentOf(delta: number, from: number): number | null {
    if (!(Math.abs(from) > 0) || !Number.isFinite(from) || !Number.isFinite(delta)) return null;
    return (delta / Math.abs(from)) * 100;
  }

  function tone(value: number): string {
    return value > 0 ? "pos" : value < 0 ? "neg" : "muted";
  }

  function rankMove(c: CountryDelta): { text: string; cls: string } {
    if (c.rankFrom === null && c.rankTo !== null) return { text: "nuevo", cls: "pos" };
    if (c.rankFrom !== null && c.rankTo === null) return { text: "sale", cls: "neg" };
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
    if (!window.confirm(`¿Eliminar el snapshot del ${label}?`)) return;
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
      notice = `Exportado ${result.path} (${formatBytes(result.bytes)})`;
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
      notice = `Exportado ${result.path} (${formatBytes(result.bytes)})`;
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
      ...comparison.warsStarted.map((war) => ({ status: "iniciada", tone: "new", war })),
      ...comparison.warsEnded.map((war) => ({ status: "finalizada", tone: "ended", war })),
      ...comparison.warsOngoing.map((war) => ({ status: "en curso", tone: "ongoing", war })),
    ];
  });
</script>

<div class="history">
  <div class="head-row">
    <div>
      <h2>Historial de análisis</h2>
      <p class="muted small">
        Cada save analizado se guarda como snapshot con su fecha de juego, PIB, población, precios
        y guerras para comparar su evolución.
      </p>
    </div>
    <div class="head-actions">
      <button class="secondary" onclick={() => void loadList()} disabled={loading || !desktop}>
        {loading ? "Cargando…" : "Actualizar"}
      </button>
    </div>
  </div>

  {#if !desktop}
    <div class="empty-panel">
      <p class="muted">
        El historial persistente, las comparativas y la exportación están disponibles en la app de
        escritorio (Tauri).
      </p>
    </div>
  {:else}
    {#if dir}
      <p class="muted dir" title={dir}>Carpeta del historial: <code>{dir}</code></p>
    {/if}

    {#if error}
      <div class="banner error">{error}</div>
    {/if}
    {#if notice}
      <div class="banner">{notice}</div>
    {/if}

    {#if items.length > 0}
      <section class="compare-bar">
        <h3>Comparar snapshots</h3>
        <div class="compare-controls">
          <label>
            <span class="muted">Desde (base)</span>
            <select bind:value={fromId} aria-label="Snapshot base">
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
            title="Invertir orden"
            aria-label="Invertir orden"
            disabled={!fromId || !toId}
          >
            ⇄
          </button>
          <label>
            <span class="muted">Hasta (nuevo)</span>
            <select bind:value={toId} aria-label="Snapshot nuevo">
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
            {compareLoading ? "Comparando…" : "Comparar"}
          </button>
        </div>
        {#if items.length === 1}
          <p class="muted small">Carga y analiza otro save (o deja pasar una fecha) para comparar.</p>
        {/if}
        {#if compareError}
          <p class="banner error">{compareError}</p>
        {/if}
      </section>
    {/if}

    {#if comparison}
      <section class="cmp-head panel">
        <div class="cmp-title">
          <button class="secondary" onclick={() => (comparison = null)}>← Volver al listado</button>
          <div>
            <h2>{comparison.from.gameDate} → {comparison.to.gameDate}</h2>
            <p class="muted small">
              {comparison.from.playerName || comparison.from.player} ({comparison.from.player})
              {#if comparison.to.player !== comparison.from.player}
                · {comparison.to.playerName || comparison.to.player} ({comparison.to.player})
              {/if}
              {#if comparison.daysElapsed !== null}
                · {comparison.daysElapsed.toLocaleString("es-ES")} días de juego
              {/if}
              · {comparison.from.mods.length > 0 ? comparison.from.mods.join(", ") : "sin mods"}
            </p>
          </div>
        </div>
        <div class="cmp-exports" role="group" aria-label="Exportar comparación">
          {#each countryExports as option (option.kind)}
            <button
              class="secondary"
              onclick={() => void exportCmp(option)}
              title={option.kind}
              disabled={cmpBusy !== ""}
            >
              {cmpBusy === option.kind ? "Exportando…" : option.label}
              <small class="muted">.{option.ext}</small>
            </button>
          {/each}
        </div>
      </section>

      <section class="cards">
        <div class="card">
          <span class="muted">PIB total</span>
          <strong>{formatMoney(comparison.totals.gdpTo)}</strong>
          <small class={tone(comparison.totals.gdpDelta)}>
            {signedMoney(comparison.totals.gdpDelta)}
            ({signedPercent(percentOf(comparison.totals.gdpDelta, comparison.totals.gdpFrom))})
          </small>
        </div>
        <div class="card">
          <span class="muted">Población total</span>
          <strong>{formatCompact(comparison.totals.populationTo)}</strong>
          <small class={tone(comparison.totals.populationDelta)}>
            {signedNumber(comparison.totals.populationDelta)}
            ({signedPercent(
              percentOf(comparison.totals.populationDelta, comparison.totals.populationFrom),
            )})
          </small>
        </div>
        <div class="card">
          <span class="muted">PIB per cápita</span>
          <strong>{formatPerCapita(comparison.totals.gdpPerCapitaTo)}</strong>
          <small class={tone(comparison.totals.gdpPerCapitaDelta)}>
            {signedPerCapita(comparison.totals.gdpPerCapitaDelta)}
          </small>
        </div>
        <div class="card">
          <span class="muted">Precio medio mundial</span>
          <strong>{formatPrice(comparison.totals.worldAvgPriceTo)}</strong>
          <small class={tone(comparison.totals.worldAvgPriceDelta)}>
            {signedPrice(comparison.totals.worldAvgPriceDelta)}
            ({signedPercent(
              percentOf(comparison.totals.worldAvgPriceDelta, comparison.totals.worldAvgPriceFrom),
            )})
          </small>
        </div>
        <div class="card">
          <span class="muted">Guerras activas</span>
          <strong>{comparison.totals.activeWarsTo}</strong>
          <small class={tone(comparison.totals.activeWarsDelta)}>
            {comparison.totals.activeWarsDelta > 0 ? "+" : ""}{comparison.totals.activeWarsDelta}
            <span class="muted"> · antes {comparison.totals.activeWarsFrom}</span>
          </small>
        </div>
        <div class="card">
          <span class="muted">Bajas en batalla</span>
          <strong>{formatNumber(comparison.totals.battleLossesTo)}</strong>
          <small class={tone(comparison.totals.battleLossesDelta)}>
            {signedInt(comparison.totals.battleLossesDelta)}
            <span class="muted"> · {comparison.totals.battlesTo} batallas</span>
          </small>
        </div>
      </section>

      {#if !comparison.hasEconomy}
        <p class="warn">
          Uno o ambos snapshots no tienen análisis económico (por ejemplo, se guardó solo el
          análisis de guerras). Las variaciones económicas aparecen como 0.
        </p>
      {/if}

      {#if comparison.appliedLineages.length > 0}
        <p class="warn">
          Linajes aplicados en esta comparación: {comparison.appliedLineages.join(", ")}. Cada
          predecesor elegido sustituye al tag crudo de esa save solo cuando el tag actual falta;
          si el tag actual existe en la save, se cuenta a sí mismo y se ignora el vínculo guardado.
        </p>
      {/if}

      <section class="panel">
        <div class="panel-head">
          <h3>Países con mayores cambios de PIB</h3>
          <input
            type="search"
            placeholder="Buscar país o etiqueta…"
            bind:value={countryQuery}
            aria-label="Buscar país en la comparación"
          />
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>País</th>
                <th>Puesto</th>
                <th class="num">PIB actual</th>
                <th class="num">Variación PIB</th>
                <th class="num">Δ %</th>
                <th class="num">Población</th>
                <th class="num">PIB per cápita</th>
              </tr>
            </thead>
            <tbody>
              {#each filteredCountries as c (c.tag)}
                <tr>
                  <td>
                    <span class="tag" title={c.name}>
                      <Flag tag={c.tag} />
                      <span>{c.name}</span>
                      <small class="muted">{c.tag}</small>
                      {#if c.lineage}
                        <span
                          class="badge lineage"
                          title={`Linaje ${c.lineage}: tag original ${c.fromTag ?? "—"} → ${c.toTag ?? "—"}`}
                        >
                          antes {c.fromTag ?? "—"} → {c.toTag ?? "—"}
                        </span>
                      {/if}
                      {#if !c.presentFrom}
                        <span class="badge active">nuevo</span>
                      {:else if !c.presentTo}
                        <span class="badge active">desaparece</span>
                      {/if}
                    </span>
                  </td>
                  <td>
                    {c.rankFrom ?? "—"} → {c.rankTo ?? "—"}
                    {#if rankMove(c).text}
                      <small class={rankMove(c).cls}>{rankMove(c).text}</small>
                    {/if}
                  </td>
                  <td class="num" title={`${formatMoney(c.gdpFrom)} → ${formatMoney(c.gdpTo)}`}>
                    {formatMoney(c.gdpTo)}
                  </td>
                  <td class={`num ${tone(c.gdpDelta)}`}>{signedMoney(c.gdpDelta)}</td>
                  <td class={`num ${tone(c.gdpDelta)}`}>{signedPercent(c.gdpPct)}</td>
                  <td class={`num ${tone(c.populationDelta)}`}>
                    {signedNumber(c.populationDelta)}
                    <small class="muted"> / {formatCompact(c.populationTo)}</small>
                  </td>
                  <td class={`num ${tone(c.gdpPerCapitaDelta)}`}>
                    {formatPerCapita(c.gdpPerCapitaTo)}
                    <small class="muted"> ({signedPerCapita(c.gdpPerCapitaDelta)})</small>
                  </td>
                </tr>
              {:else}
                <tr>
                  <td colspan="7" class="muted">Sin países que coincidan con el filtro.</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if comparison.countries.length > 12}
          <button class="secondary more" onclick={() => (showAllCountries = !showAllCountries)}>
            {showAllCountries
              ? "Mostrar solo los 12 mayores cambios"
              : `Mostrar los ${comparison.countries.length} países`}
          </button>
        {/if}
      </section>

      <section class="panel">
        <div class="panel-head">
          <h3>Productos con mayores cambios de precio</h3>
          <input
            type="search"
            placeholder="Buscar producto o categoría…"
            bind:value={productQuery}
            aria-label="Buscar producto en la comparación"
          />
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Producto</th>
                <th class="num">Precio</th>
                <th class="num">Variación precio</th>
                <th class="num">Δ %</th>
                <th class="num">Inflación actual</th>
                <th class="num">Δ Oferta</th>
                <th class="num">Δ Demanda</th>
                <th class="num">Δ Consumo</th>
              </tr>
            </thead>
            <tbody>
              {#each filteredProducts as p (p.name)}
                <tr>
                  <td>
                    <span class="tag" title={p.name}>
                      <ProductIcon name={p.name} color="#8a93a3" />
                      <span>{p.displayName}</span>
                      <small class="muted">{categoryLabel(p.category)}</small>
                    </span>
                  </td>
                  <td class="num" title={`${formatPrice(p.priceFrom)} → ${formatPrice(p.priceTo)}`}>
                    {formatPrice(p.priceFrom)} → {formatPrice(p.priceTo)}
                  </td>
                  <td class={`num ${tone(p.priceDelta)}`}>{signedPrice(p.priceDelta)}</td>
                  <td class={`num ${tone(p.priceDelta)}`}>{signedPercent(p.pricePct)}</td>
                  <td class={`num ${tone(p.inflationDelta)}`}>
                    {formatPercent(p.inflationTo)}
                    <small class="muted"> ({signedPercent(p.inflationDelta)})</small>
                  </td>
                  <td class={`num ${tone(p.supplyDelta)}`}>{signedNumber(p.supplyDelta)}</td>
                  <td class={`num ${tone(p.demandDelta)}`}>{signedNumber(p.demandDelta)}</td>
                  <td class={`num ${tone(p.consumptionDelta)}`}>
                    {signedNumber(p.consumptionDelta)}
                  </td>
                </tr>
              {:else}
                <tr>
                  <td colspan="8" class="muted">Sin productos que coincidan con el filtro.</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if comparison.products.length > 12}
          <button class="secondary more" onclick={() => (showAllProducts = !showAllProducts)}>
            {showAllProducts
              ? "Mostrar solo los 12 mayores cambios"
              : `Mostrar los ${comparison.products.length} productos`}
          </button>
        {/if}
      </section>

      <section class="panel">
        <div class="panel-head">
          <h3>Guerras</h3>
          <span class="muted small">
            {comparison.warsStarted.length} iniciadas · {comparison.warsEnded.length} finalizadas ·
            {comparison.warsOngoing.length} en curso
          </span>
        </div>
        {#if warRows.length === 0}
          <p class="muted">No hay guerras iniciadas, finalizadas ni en curso entre ambos snapshots.</p>
        {:else}
          <div class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Estado</th>
                  <th>Guerra</th>
                  <th>Atacante</th>
                  <th>Defensor</th>
                  <th>Inicio / fin</th>
                  <th>CB</th>
                  <th class="num">Batallas</th>
                  <th class="num">Bajas</th>
                </tr>
              </thead>
              <tbody>
                {#each warRows as row (`${row.status}-${row.war.name}-${row.war.startDate}`)}
                  <tr>
                    <td>
                      <span class={`badge war-${row.tone}`}>{row.status}</span>
                    </td>
                    <td>{row.war.name}</td>
                    <td>
                      <span class="tag">
                        <Flag tag={row.war.originalAttacker} />
                        <span>{nameForTag(row.war.originalAttacker)}</span>
                      </span>
                    </td>
                    <td>
                      <span class="tag">
                        <Flag tag={row.war.originalDefender} />
                        <span>{nameForTag(row.war.originalDefender)}</span>
                      </span>
                    </td>
                    <td>
                      {row.war.startDate || "—"}
                      {#if row.war.endDate}
                        <small class="muted"> → {row.war.endDate}</small>
                      {/if}
                    </td>
                    <td>{prettyId(row.war.casusBelli)}</td>
                    <td class="num">{formatNumber(row.war.battles)}</td>
                    <td class="num">{formatNumber(row.war.losses)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </section>
    {:else if loading && items.length === 0}
      <div class="empty-panel"><p class="muted">Cargando historial…</p></div>
    {:else if items.length === 0}
      <div class="empty-panel">
        <h2>Aún no hay snapshots</h2>
        <p class="muted">
          Carga un save para analizar sus guerras y economía. Si la opción está activada en
          Ajustes, el resultado se guardará aquí automáticamente y podrás compararlo con otros
          saves o fechas.
        </p>
      </div>
    {:else}
      <section class="panel">
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Fecha de juego</th>
                <th>Jugador</th>
                <th>Guardado</th>
                <th class="num">PIB</th>
                <th class="num">Población</th>
                <th>Guerras</th>
                <th class="num">Países / bienes</th>
                <th>Mods</th>
                <th>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {#each items as s (s.id)}
                <tr class:selected={s.id === toId || s.id === fromId}>
                  <td>
                    <strong>{s.gameDate || "—"}</strong>
                    <br />
                    <small class="muted">Inicio: {s.startDate || "—"}</small>
                  </td>
                  <td>
                    <span class="tag" title={s.playerName || s.player}>
                      <Flag tag={s.player} />
                      <span>{s.playerName || s.player}</span>
                      <small class="muted">{s.player}</small>
                    </span>
                  </td>
                  <td>
                    {formatSaved(s.savedAtMs)}
                    <br />
                    <small class="muted" title={s.sourcePath}>{baseName(s.sourcePath)}</small>
                  </td>
                  <td class="num">
                    {#if s.hasEconomy}
                      {formatMoney(s.totalGdp)}
                    {:else}
                      <span class="muted">sin economía</span>
                    {/if}
                  </td>
                  <td class="num">
                    {#if s.hasEconomy}
                      {formatCompact(s.totalPopulation)}
                    {:else}
                      <span class="muted">—</span>
                    {/if}
                  </td>
                  <td>
                    {s.activeWars} activas <small class="muted">/ {s.wars}</small>
                    <br />
                    <small class="muted">
                      {formatNumber(s.battles)} batallas · {formatNumber(s.battleLosses)} bajas
                    </small>
                  </td>
                  <td class="num">
                    {s.countries}
                    <small class="muted"> / {s.products}</small>
                  </td>
                  <td>
                    {#if s.mods.length > 0}
                      {s.mods.join(", ")}
                    {:else if s.saveMod}
                      {s.saveMod} <small class="muted">(sin carpeta)</small>
                    {:else}
                      <span class="muted">Base</span>
                    {/if}
                  </td>
                  <td>
                    <div class="row-actions">
                      <button
                        class="secondary"
                        onclick={() => void exportSnapshotJson(s)}
                        disabled={busyId === s.id}
                        title="Exportar snapshot JSON"
                      >
                        JSON
                      </button>
                      <button
                        class="secondary danger"
                        onclick={() => void removeSnapshot(s)}
                        disabled={busyId === s.id}
                        title="Eliminar snapshot"
                      >
                        Eliminar
                      </button>
                    </div>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        <p class="muted small table-note">
          Las filas resaltadas son los snapshots seleccionados arriba para comparar ({formatSaved(
            items.find((s) => s.id === fromId)?.savedAtMs ?? 0,
          )} → {formatSaved(items.find((s) => s.id === toId)?.savedAtMs ?? 0)}).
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

<script lang="ts">
  import type { NumSeries } from "../lib/types";
  import {
    exportFileName,
    pickExportPath,
    savePngDataUrl,
  } from "../lib/export";
  import { formatCompact, formatPercent } from "../lib/economy";
  import { formatNumber } from "../lib/format";
  import EcoBarChart from "./EcoBarChart.svelte";
  import EvolutionLineChart from "./EvolutionLineChart.svelte";
  import PieChart from "./PieChart.svelte";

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

  let {
    title,
    dates,
    values,
    population,
    names = {},
    scopeLabel = "",
    gameDate = "",
    prefix = "vic2-evolucion",
    emptyText = "Sin datos para este desglose (los snapshots antiguos no incluyen sociedad).",
  }: {
    title: string;
    dates: string[];
    values: Record<string, NumSeries>;
    population: NumSeries;
    names?: Record<string, string>;
    scopeLabel?: string;
    gameDate?: string;
    prefix?: string;
    emptyText?: string;
  } = $props();

  interface Entry {
    key: string;
    name: string;
    latest: number;
    first: number | null;
    share: number | null;
  }

  let chart = $state<{ pngDataUrl: (title?: string) => string | null } | null>(null);
  let rankBarChart = $state<{ pngDataUrl: (title?: string) => string | null } | null>(null);
  let rankPieChart = $state<{ pngDataUrl: (title?: string) => string | null } | null>(null);
  let rankMode = $state<"bars" | "pie">("bars");
  let limit = $state(8);
  let query = $state("");
  let showAll = $state(false);
  let pngBusy = $state(false);
  let pngMsg = $state("");
  let pngError = $state("");
  let rankPngBusy = $state(false);
  let rankPngMsg = $state("");
  let rankPngError = $state("");

  function displayName(key: string): string {
    const localised = names[key]?.trim();
    if (localised) return localised;
    const text = key.replace(/_/g, " ").trim();
    return text ? text.charAt(0).toUpperCase() + text.slice(1) : key;
  }

  const entries = $derived.by((): Entry[] => {
    const out: Entry[] = [];
    for (const key of Object.keys(values)) {
      const series = values[key] ?? [];
      let latest = 0;
      let latestIndex = -1;
      let first: number | null = null;
      for (let i = 0; i < series.length; i++) {
        const v = series[i];
        if (v !== null && v !== undefined && Number.isFinite(v)) {
          if (first === null) first = v;
          latest = v;
          latestIndex = i;
        }
      }
      if (latestIndex < 0) continue;
      const pop = population[latestIndex];
      const share =
        pop !== null && pop !== undefined && Number.isFinite(pop) && pop > 0
          ? (latest / pop) * 100
          : null;
      out.push({ key, name: displayName(key), latest, first, share });
    }
    out.sort((a, b) => b.latest - a.latest || a.name.localeCompare(b.name));
    return out;
  });

  const chartSeries = $derived(
    entries.slice(0, limit).map((entry, index) => ({
      label: entry.name,
      color: PALETTE[index % PALETTE.length],
      values: values[entry.key] ?? [],
    })),
  );

  const barEntries = $derived(entries.slice(0, 10));

  const PIE_TOP = 9;

  const pieItems = $derived.by(() => {
    const top = entries.slice(0, PIE_TOP);
    const rest = entries.slice(PIE_TOP);
    const items: Array<{
      label: string;
      value: number;
      detail: string;
      color?: string;
    }> = top.map((e) => ({
      label: e.name,
      value: e.latest,
      detail: e.key,
    }));
    if (rest.length > 0) {
      const restValue = rest.reduce((sum, e) => sum + e.latest, 0);
      if (restValue > 0) {
        items.push({
          label: `Otros (${rest.length})`,
          value: restValue,
          detail: "resto de grupos",
          color: "#6b7280",
        });
      }
    }
    return items;
  });

  const filteredEntries = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const rows = q
      ? entries.filter((e) => `${e.name} ${e.key}`.toLowerCase().includes(q))
      : entries;
    return showAll ? rows : rows.slice(0, 12);
  });

  function changeText(entry: Entry): string {
    if (entry.first === null || entry.first === entry.latest) return "—";
    const delta = entry.latest - entry.first;
    const pct =
      entry.first !== 0 ? (delta / Math.abs(entry.first)) * 100 : null;
    const sign = delta > 0 ? "+" : "−";
    const pctText =
      pct !== null
        ? ` (${pct > 0 ? "+" : "−"}${formatPercent(Math.abs(pct))})`
        : "";
    return `${sign}${formatCompact(Math.abs(delta))}${pctText}`;
  }

  function changeClass(entry: Entry): string {
    if (entry.first === null || entry.first === entry.latest) return "muted";
    return entry.latest > entry.first ? "pos" : "neg";
  }

  async function exportRankingPng() {
    rankPngMsg = "";
    rankPngError = "";
    const handle = rankMode === "pie" ? rankPieChart : rankBarChart;
    const dataUrl = handle?.pngDataUrl(
      `${title} · ranking · ${scopeLabel}${gameDate ? ` · ${gameDate}` : ""}`,
    );
    if (!dataUrl) {
      rankPngError = "La gráfica aún no está lista.";
      return;
    }
    rankPngBusy = true;
    try {
      const path = await pickExportPath(
        exportFileName(`${prefix}-ranking`, gameDate || "evolucion", "png"),
        "png",
        "Imagen PNG",
      );
      if (!path) return;
      const result = await savePngDataUrl(dataUrl, path);
      rankPngMsg = `PNG exportado: ${result.path}`;
    } catch (e) {
      rankPngError = String(e);
    } finally {
      rankPngBusy = false;
    }
  }

  async function exportPng() {
    pngMsg = "";
    pngError = "";
    const dataUrl = chart?.pngDataUrl(
      `${title} · ${scopeLabel}${gameDate ? ` · ${gameDate}` : ""}`,
    );
    if (!dataUrl) {
      pngError = "La gráfica aún no está lista.";
      return;
    }
    pngBusy = true;
    try {
      const path = await pickExportPath(
        exportFileName(prefix, gameDate || "evolucion", "png"),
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
</script>

<section class="panel breakdown-panel">
  <div class="panel-head">
    <div class="title-wrap">
      <h3>{title}</h3>
      {#if scopeLabel}
        <span class="muted small">{scopeLabel}</span>
      {/if}
    </div>
    {#if entries.length > 0}
      <label class="lines-label muted">
        Líneas
        <select bind:value={limit} aria-label={`Número de líneas en ${title}`}>
          <option value={5}>Top 5</option>
          <option value={8}>Top 8</option>
          <option value={12}>Top 12</option>
          <option value={20}>Top 20</option>
        </select>
      </label>
    {/if}
  </div>

  {#if entries.length === 0}
    <p class="muted small empty">{emptyText}</p>
  {:else}
    <div class="chart-block">
      <div class="chart-head">
        <h4>Evolución por fecha</h4>
        <button
          class="secondary"
          onclick={() => void exportPng()}
          disabled={pngBusy}
          title="Exportar esta gráfica como PNG"
        >
          {pngBusy ? "Exportando…" : "PNG"}
        </button>
      </div>
      <EvolutionLineChart
        bind:this={chart}
        dates={dates}
        series={chartSeries}
        formatter={formatCompact}
        title={`${title} · ${scopeLabel}`}
        ariaLabel={`${title} por fecha`}
        emptyText={emptyText}
      />
      {#if pngError}
        <p class="msg error">{pngError}</p>
      {:else if pngMsg}
        <p class="msg muted">{pngMsg}</p>
      {/if}
    </div>

    <div class="chart-block">
      <div class="rank-head">
        <h4>Ranking en la última fecha</h4>
        <div
          class="mode-switch"
          role="group"
          aria-label={`Tipo de gráfica para ${title}`}
        >
          <button
            type="button"
            class:active={rankMode === "bars"}
            aria-pressed={rankMode === "bars"}
            onclick={() => (rankMode = "bars")}
          >
            Barras
          </button>
          <button
            type="button"
            class:active={rankMode === "pie"}
            aria-pressed={rankMode === "pie"}
            onclick={() => (rankMode = "pie")}
          >
            Pastel
          </button>
        </div>
        <button
          class="secondary rank-png"
          onclick={() => void exportRankingPng()}
          disabled={rankPngBusy}
          title="Exportar esta gráfica como PNG"
        >
          {rankPngBusy ? "Exportando…" : "PNG"}
        </button>
      </div>
      {#if rankMode === "pie"}
        <PieChart
          bind:this={rankPieChart}
          items={pieItems}
          height={250}
          valueFormatter={formatCompact}
          ariaLabel={`Distribución de ${title} en pastel`}
          emptyText={emptyText}
        />
      {:else}
        <EcoBarChart
          bind:this={rankBarChart}
          categories={barEntries.map((e) => e.name)}
          fullLabels={barEntries.map(
            (e) =>
              `${e.name} · ${formatNumber(e.latest)} hab.${
                e.share !== null ? ` · ${formatPercent(e.share)}` : ""
              }`,
          )}
          values={barEntries.map((e) => e.latest)}
          formatter={formatCompact}
          height={210}
          ariaLabel={`Ranking de ${title}`}
          emptyText={emptyText}
        />
      {/if}
      {#if rankPngError}
        <p class="msg error">{rankPngError}</p>
      {:else if rankPngMsg}
        <p class="msg muted">{rankPngMsg}</p>
      {/if}
    </div>

    <div class="table-block">
      <div class="panel-head">
        <h4>Tabla de {title.toLowerCase()}</h4>
        <input
          type="search"
          placeholder="Buscar…"
          bind:value={query}
          aria-label={`Buscar en ${title}`}
        />
      </div>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>#</th>
              <th>Nombre</th>
              <th class="num">Población</th>
              <th class="num">% del ámbito</th>
              <th class="num">Variación desde inicio</th>
            </tr>
          </thead>
          <tbody>
            {#each filteredEntries as e, i (e.key)}
              <tr>
                <td class="muted">{i + 1}</td>
                <td>
                  <span>{e.name}</span>
                  <span class="muted key">{e.key}</span>
                </td>
                <td class="num">{formatNumber(e.latest)}</td>
                <td class="num">{e.share !== null ? formatPercent(e.share) : "—"}</td>
                <td class={`num ${changeClass(e)}`}>{changeText(e)}</td>
              </tr>
            {:else}
              <tr>
                <td colspan="5" class="muted">Sin resultados.</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if entries.length > 12}
        <button class="secondary more" onclick={() => (showAll = !showAll)}>
          {showAll ? "Mostrar menos" : `Mostrar todos (${entries.length})`}
        </button>
      {/if}
    </div>
  {/if}
</section>

<style>
  .breakdown-panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.75rem 0.9rem;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
    min-width: 0;
  }
  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.6rem;
    flex-wrap: wrap;
  }
  .title-wrap {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  h3 {
    margin: 0;
    font-size: 0.98rem;
  }
  h4 {
    margin: 0;
    font-size: 0.84rem;
    color: var(--accent-2);
  }
  .small {
    font-size: 0.78rem;
  }
  .empty {
    margin: 0;
    padding: 0.4rem 0;
  }
  .lines-label {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.78rem;
  }
  .lines-label select {
    padding: 0.2rem 0.4rem;
    font-size: 0.78rem;
  }
  .chart-block {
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
  .rank-head {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }
  .rank-head h4 {
    margin-right: auto;
  }
  .rank-png {
    padding: 0.18rem 0.5rem;
    font-size: 0.74rem;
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
    font-size: 0.72rem;
    padding: 0.18rem 0.5rem;
    border-radius: 0;
  }
  .mode-switch button.active {
    background: rgba(201, 162, 39, 0.22);
    color: #f0d780;
  }
  .table-block {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    min-width: 0;
  }
  .table-block input {
    max-width: 230px;
    padding: 0.3rem 0.5rem;
    font-size: 0.8rem;
  }
  .table-wrap {
    overflow: auto;
    max-height: 320px;
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  .key {
    font-size: 0.72rem;
    margin-left: 0.35rem;
  }
  .pos {
    color: #7fb38a;
  }
  .neg {
    color: #e78a7f;
  }
  .msg {
    font-size: 0.75rem;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .msg.error {
    color: #ffb4a8;
  }
  .more {
    align-self: flex-start;
  }
</style>

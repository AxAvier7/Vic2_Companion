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
  let limit = $state(8);
  let query = $state("");
  let showAll = $state(false);
  let pngBusy = $state(false);
  let pngMsg = $state("");
  let pngError = $state("");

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
      <h4>Ranking en la última fecha</h4>
      <EcoBarChart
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

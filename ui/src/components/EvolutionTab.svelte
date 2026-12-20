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
  import { settings } from "../lib/settings.svelte";
  import type {
    BreakdownSeries,
    EvolutionContext,
    ExportOption,
    FolderSaveOutcome,
    FolderScanReport,
    GameConfig,
    NumSeries,
  } from "../lib/types";
  import BreakdownSection from "./BreakdownSection.svelte";
  import EvolutionLineChart from "./EvolutionLineChart.svelte";
  import Flag from "./Flag.svelte";

  let {
    refreshKey = 0,
    onHistoryChanged,
  }: {
    refreshKey?: number;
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
    n.toLocaleString("es-ES", { maximumFractionDigits: 2 });
  const formatRate = (n: number) => formatPercent(n * 100);
  const formatInt = (n: number) => Math.round(n).toLocaleString("es-ES");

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
    if (last === null) return { text: "Sin datos", tone: "muted" };
    if (first === null || count < 2) return { text: "Primer dato", tone: "muted" };
    const delta = last - first;
    if (Math.abs(delta) < 1e-12) {
      return { text: "Sin cambios desde el inicio", tone: "muted" };
    }
    const pct =
      withPct && first !== 0 ? (delta / Math.abs(first)) * 100 : null;
    const sign = delta > 0 ? "+" : "−";
    const pctText =
      pct !== null
        ? ` (${pct > 0 ? "+" : "−"}${formatPercent(Math.abs(pct))})`
        : "";
    return {
      text: `${sign}${deltaFormatter(Math.abs(delta))}${pctText} desde el inicio`,
      tone: delta > 0 ? "pos" : "neg",
    };
  }

  let ctx = $state<EvolutionContext | null>(null);
  let loading = $state(false);
  let error = $state("");
  let notice = $state("");
  let evolutionRequest = 0;

  let selectedTag = $state("");
  let breakdown = $state<BreakdownSeries | null>(null);
  let breakdownLoading = $state(false);
  let breakdownError = $state("");
  let breakdownRequest = 0;

  let scanFolder = $state("");
  let scanning = $state(false);
  let scanError = $state("");
  let scanReport = $state<FolderScanReport | null>(null);
  let scanLive = $state<FolderSaveOutcome[]>([]);

  let exportOpen = $state(false);
  let exportBusy = $state("");
  let exportMessage = $state("");
  let exportError = $state("");

  let gdpChart = $state<ChartHandle | null>(null);
  let populationChart = $state<ChartHandle | null>(null);
  let armyChart = $state<ChartHandle | null>(null);
  let navyChart = $state<ChartHandle | null>(null);
  let pngBusy = $state("");
  let pngMessage = $state("");
  let pngError = $state("");

  const dates = $derived(ctx?.points.map((p) => p.gameDate) ?? []);
  const latestDate = $derived(
    ctx && ctx.points.length > 0 ? ctx.points[ctx.points.length - 1].gameDate : "",
  );
  const latestPoint = $derived(
    ctx && ctx.points.length > 0 ? ctx.points[ctx.points.length - 1] : null,
  );
  const legacyCount = $derived(
    ctx ? ctx.points.filter((p) => !p.hasEvolution).length : 0,
  );
  const selectedCountry = $derived(
    ctx && selectedTag
      ? (ctx.countries.find((c) => c.tag === selectedTag) ?? null)
      : null,
  );
  const scopeName = $derived(selectedCountry?.name || selectedTag || "Mundo");
  const scopeTitle = $derived(
    selectedTag ? `${scopeName} (${selectedTag})` : "Mundo",
  );

  interface ScopeSeries {
    isWorld: boolean;
    gdp: NumSeries;
    gdpPerCapita: NumSeries;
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
        gdpPerCapita: w.gdpPerCapita,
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
      gdpPerCapita: country.gdpPerCapita,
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
    add("PIB total", s.gdp, formatMoney, formatCompact);
    add("PIB per cápita", s.gdpPerCapita, formatPerCapita, formatCompact);
    if (s.gdpShare) {
      add("Cuota del PIB mundial", s.gdpShare, formatPercent, formatPercent, false);
    }
    add("Población", s.population, formatCompact, formatCompact);
    add("Exportaciones", s.exports, formatMoney, formatCompact);
    add("Importaciones", s.imports, formatMoney, formatCompact);
    add("Ingresos de oro", s.goldIncome, formatMoney, formatCompact);
    add("Alfabetización", s.literacy, formatRate, formatRate, false);
    add("Militancia", s.militancy, formatMetric, formatMetric);
    add("Conciencia", s.consciousness, formatMetric, formatMetric);
    add("Brigadas terrestres", s.armyBrigades, formatInt, formatInt);
    add("Fuerza militar (hombres)", s.armyStrength, formatCompact, formatCompact);
    add("Barcos de guerra", s.navyShips, formatInt, formatInt);
    add("Fuerza naval", s.navyStrength, formatMetric, formatMetric);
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

  const noEvolutionText =
    "Sin datos para estas fechas: los snapshots antiguos no incluyen sociedad o fuerzas armadas. Vuelve a analizar o escanea la carpeta para actualizarlos.";

  const gdpSeries = $derived(
    scope
      ? [{ label: scopeName, color: PALETTE[0], values: scope.gdp }]
      : [],
  );
  const gdpPerCapitaSeries = $derived(
    scope
      ? [{ label: scopeName, color: PALETTE[1], values: scope.gdpPerCapita }]
      : [],
  );
  const shareSeries = $derived(
    scope?.gdpShare
      ? [{ label: "Cuota mundial", color: PALETTE[3], values: scope.gdpShare }]
      : [],
  );
  const tradeSeries = $derived(
    scope
      ? [
          { label: "Exportaciones", color: PALETTE[1], values: scope.exports },
          { label: "Importaciones", color: PALETTE[2], values: scope.imports },
        ]
      : [],
  );
  const goldSeries = $derived(
    scope
      ? [{ label: "Ingresos de oro", color: PALETTE[0], values: scope.goldIncome }]
      : [],
  );
  const populationSeries = $derived(
    scope
      ? [{ label: "Población", color: PALETTE[0], values: scope.population }]
      : [],
  );
  const growthSeries = $derived([
    { label: "Crecimiento", color: PALETTE[4], values: populationGrowth },
  ]);
  const literacySeries = $derived([
    { label: "Alfabetización", color: PALETTE[3], values: literacyPercent },
  ]);
  const societySeries = $derived(
    scope
      ? [
          { label: "Militancia", color: PALETTE[2], values: scope.militancy },
          { label: "Conciencia", color: PALETTE[1], values: scope.consciousness },
        ]
      : [],
  );
  const armyBrigadesSeries = $derived(
    scope
      ? [{ label: "Brigadas", color: PALETTE[0], values: scope.armyBrigades }]
      : [],
  );
  const armyStrengthSeries = $derived(
    scope
      ? [{ label: "Fuerza militar", color: PALETTE[2], values: scope.armyStrength }]
      : [],
  );
  const navyShipsSeries = $derived(
    scope
      ? [{ label: "Barcos", color: PALETTE[1], values: scope.navyShips }]
      : [],
  );
  const navyStrengthSeries = $derived(
    scope
      ? [{ label: "Fuerza naval", color: PALETTE[3], values: scope.navyStrength }]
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
          secondary: share !== null ? `${formatPercent(share)} mundial` : "",
        });
      } else if (metric === "population") {
        const value = country.population[index];
        if (!finite(value) || value <= 0) continue;
        const share = worldValue > 0 ? (value / worldValue) * 100 : null;
        rows.push({
          tag: country.tag,
          name,
          value,
          valueText: `${formatCompact(value)} hab.`,
          secondary: share !== null ? `${formatPercent(share)} mundial` : "",
        });
      } else if (metric === "army") {
        const value = country.armyStrength[index];
        if (!finite(value) || value <= 0) continue;
        const brigades = country.armyBrigades[index];
        rows.push({
          tag: country.tag,
          name,
          value,
          valueText: `${formatCompact(value)} hombres`,
          secondary: finite(brigades) ? `${formatInt(brigades)} brigadas` : "",
        });
      } else {
        const value = country.navyStrength[index];
        if (!finite(value) || value <= 0) continue;
        const ships = country.navyShips[index];
        rows.push({
          tag: country.tag,
          name,
          value,
          valueText: `${formatMetric(value)} fuerza`,
          secondary: finite(ships) ? `${formatInt(ships)} barcos` : "",
        });
      }
    }
    rows.sort((a, b) => b.value - a.value || a.name.localeCompare(b.name));
    return rows.slice(0, 12);
  }

  const gdpRanking = $derived(buildRanking("gdp"));
  const populationRanking = $derived(buildRanking("population"));
  const armyRanking = $derived(buildRanking("army"));
  const navyRanking = $derived(buildRanking("navy"));

  const rankings = $derived([
    { key: "gdp", title: "PIB", rows: gdpRanking },
    { key: "population", title: "Población", rows: populationRanking },
    { key: "army", title: "Fuerza militar", rows: armyRanking },
    { key: "navy", title: "Fuerza naval", rows: navyRanking },
  ]);

  function rankWidth(value: number, rows: RankRow[]): string {
    const max = rows[0]?.value ?? 0;
    if (!(value > 0) || !(max > 0)) return "0%";
    return `${Math.max(3, Math.min(100, (value / max) * 100))}%`;
  }

  const exportOptions = $derived.by((): ExportOption[] => {
    const scopeLabel = selectedTag ? ` (${selectedTag})` : " (mundo)";
    return [
      { kind: "evolution-json", label: "JSON completo", ext: "json", filter: "JSON" },
      { kind: "evolution-world-csv", label: "CSV mundo", ext: "csv", filter: "CSV" },
      { kind: "evolution-countries-csv", label: "CSV países", ext: "csv", filter: "CSV" },
      {
        kind: "evolution-cultures-csv",
        label: `CSV culturas${scopeLabel}`,
        ext: "csv",
        filter: "CSV",
      },
      {
        kind: "evolution-religions-csv",
        label: `CSV religiones${scopeLabel}`,
        ext: "csv",
        filter: "CSV",
      },
      {
        kind: "evolution-pop-types-csv",
        label: `CSV tipos POP${scopeLabel}`,
        ext: "csv",
        filter: "CSV",
      },
    ];
  });

  const scanOutcomes = $derived(scanReport ? scanReport.snapshots : scanLive);

  const configSummary = $derived.by(() => {
    const game = settings.gameDir.trim();
    const mods = settings.modPaths
      .map((p) => p.trim())
      .filter(Boolean)
      .map((p) => p.split(/[\\/]/).pop() || p);
    const gameText = game ? game.split(/[\\/]/).pop() || game : "automática";
    const modText = mods.length > 0 ? mods.join(", ") : "ninguno";
    return `Configuración activa de Ajustes · Juego: ${gameText} · Mods: ${modText}`;
  });

  function statusLabel(status: string): string {
    switch (status) {
      case "created":
        return "nuevo";
      case "updated":
        return "actualizado";
      case "unchanged":
        return "sin cambios";
      case "error":
        return "error";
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
        name: "Mundo",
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

  async function pickScanFolder() {
    if (!isTauri()) return;
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({
        directory: true,
        multiple: false,
        title: "Elegir carpeta con saves de Victoria II (.v2)",
      });
      if (typeof picked === "string" && picked.trim()) scanFolder = picked;
    } catch {
      // Dialog cancelled or unavailable.
    }
  }

  async function scanSavesFolder() {
    if (!isTauri()) {
      scanError = "El escaneo de carpetas solo está disponible en la app de escritorio.";
      return;
    }
    const folder = scanFolder.trim();
    if (!folder) {
      scanError = "Elige una carpeta que contenga archivos .v2.";
      return;
    }
    scanError = "";
    notice = "";
    scanReport = null;
    scanLive = [];
    scanning = true;
    try {
      const config: GameConfig = {
        gameDir: settings.gameDir.trim(),
        modPaths: settings.modPaths.map((p) => p.trim()).filter(Boolean),
      };
      const report = await invoke<FolderScanReport>("scan_saves_folder", {
        folder,
        config,
      });
      scanReport = report;
      scanFolder = report.folder || folder;
      notice = `Carpeta analizada: ${report.files} archivos .v2 · ${report.created} nuevos · ${report.updated} actualizados · ${report.unchanged} sin cambios · ${report.failed} errores.`;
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
      exportMessage = `Exportado ${result.path} (${formatBytes(result.bytes)})`;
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
      pngError = "La gráfica aún no está lista.";
      return;
    }
    pngBusy = key;
    try {
      const path = await pickExportPath(
        exportFileName(prefix, latestDate || "timeline", "png"),
        "png",
        "Imagen PNG",
      );
      if (!path) return;
      const result = await savePngDataUrl(dataUrl, path);
      pngMessage = `PNG exportado: ${result.path}`;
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

<div class="evolution">
  <div class="head-row">
    <div>
      <h2>Evolución</h2>
      <p class="muted small">
        Series temporales por fecha de juego construidas con los snapshots del historial: economía,
        población, culturas y etnias, religiones, ejército y marina, por país y para el mundo.
      </p>
    </div>
    <div class="head-actions">
      <button
        class="secondary"
        onclick={() => void loadEvolution()}
        disabled={loading || !desktop}
      >
        {loading ? "Cargando…" : "Actualizar"}
      </button>
    </div>
  </div>

  {#if !desktop}
    <div class="empty-panel panel">
      <p class="muted">
        La evolución, el análisis de carpetas de saves y la exportación están disponibles en la app
        de escritorio (Tauri).
      </p>
    </div>
  {:else}
    <section class="panel scan-panel">
      <div class="panel-head">
        <h3>Analizar carpeta de saves</h3>
        <span class="muted small">añade fechas al historial automáticamente</span>
      </div>
      <p class="muted small">
        Analiza todos los archivos <code>.v2</code> que haya directamente en la carpeta y registra
        cada uno como snapshot ordenado por fecha de juego. Los errores de un archivo no detienen el
        resto.
      </p>
      <div class="scan-row">
        <input
          type="search"
          placeholder="C:\...\Documents\Paradox Interactive\Victoria II\save games"
          bind:value={scanFolder}
          disabled={scanning}
          aria-label="Carpeta de saves a analizar"
          onkeydown={(e) => {
            if (e.key === "Enter") void scanSavesFolder();
          }}
        />
        <button class="secondary" onclick={() => void pickScanFolder()} disabled={scanning}>
          …
        </button>
        <button
          class="primary"
          onclick={() => void scanSavesFolder()}
          disabled={scanning || !scanFolder.trim()}
        >
          {scanning ? "Analizando…" : "Analizar carpeta"}
        </button>
      </div>
      <p class="muted small config-note">{configSummary}</p>
      {#if scanError}
        <p class="banner error">{scanError}</p>
      {/if}
      {#if scanning && scanOutcomes.length === 0}
        <p class="scan-progress"><span class="dot"></span> Leyendo saves de la carpeta…</p>
      {/if}
      {#if scanOutcomes.length > 0}
        <div class="scan-results">
          {#if scanning}
            <p class="scan-progress">
              <span class="dot"></span> Procesados {scanOutcomes.length} archivos…
            </p>
          {:else if scanReport}
            <p class="muted small">
              {scanReport.files} archivos · {scanReport.created} nuevos · {scanReport.updated}
              actualizados · {scanReport.unchanged} sin cambios · {scanReport.failed} errores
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
        <p class="muted">Cargando la evolución del historial…</p>
      </div>
    {:else if ctx && ctx.points.length === 0}
      <div class="empty-panel panel">
        <h3>Sin snapshots con economía en el historial</h3>
        <p class="muted small">
          Carga saves con la app o pulsa «Analizar carpeta» para poblar la línea temporal. Cada
          fecha de juego con análisis económico se convierte en un punto de las series.
        </p>
        {#if ctx.skippedSnapshots > 0}
          <p class="muted small">
            {ctx.skippedSnapshots} snapshot(s) del historial no tienen análisis económico y se han
            omitido.
          </p>
        {/if}
      </div>
    {:else if ctx}
      <section class="panel selector-panel">
        <div class="selector-row">
          <label class="scope-select">
            <span class="muted small">Ámbito</span>
            <select bind:value={selectedTag} aria-label="Ámbito de la evolución">
              <option value="">Mundo (todos los países)</option>
              {#each ctx.countries as c (c.tag)}
                <option value={c.tag}>{c.name || c.tag} ({c.tag})</option>
              {/each}
            </select>
          </label>
          {#if selectedTag}
            <span class="selected-country">
              <Flag tag={selectedTag} width={26} />
              <strong>{scopeName}</strong>
              <span class="muted small">{selectedTag}</span>
            </span>
          {:else}
            <span class="selected-country">
              <strong>Mundo</strong>
              <span class="muted small">todos los países</span>
            </span>
          {/if}
          <div class="export-menu">
            <button
              class="secondary"
              onclick={() => (exportOpen = !exportOpen)}
              disabled={exportBusy !== ""}
              aria-haspopup="menu"
              aria-expanded={exportOpen}
              title="Exportar la evolución a JSON o CSV"
            >
              {exportBusy ? "Exportando…" : "Exportar ▾"}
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
          {ctx.points.length} fecha(s) de juego ({ctx.points[0].gameDate} → {ctx.points[
            ctx.points.length - 1
          ].gameDate}) · {ctx.countries.length} países con datos
          {#if latestPoint}
            · último snapshot: {latestPoint.playerName || latestPoint.player} ({latestPoint.player}){latestPoint.mods.length > 0
              ? ` · mods: ${latestPoint.mods.join(", ")}`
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
              {ctx.skippedSnapshots} snapshot(s) sin economía omitidos.
            {/if}
            {#if ctx.mergedDuplicates > 0}
              {ctx.mergedDuplicates} snapshot(s) duplicados en la misma fecha combinados.
            {/if}
          </p>
        {/if}
      </section>

      {#if legacyCount > 0}
        <p class="banner warn">
          {legacyCount} de {ctx.points.length} fechas son snapshots antiguos sin datos de sociedad,
          culturas, religiones o fuerzas armadas. Vuelve a analizar esos saves o escanea su carpeta
          para actualizarlos y completar las gráficas.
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
            <h3>Economía</h3>
            <span class="muted small">{scopeTitle} · libras esterlinas (£)</span>
          </div>
          <div class="chart-grid">
            <div class="chart-block">
              <div class="chart-head">
                <h4>PIB total (£)</h4>
                <button
                  class="secondary"
                  onclick={() =>
                    void exportChartPng(
                      "gdp",
                      gdpChart,
                      `PIB total · ${scopeTitle} · ${latestDate}`,
                      "vic2-evolucion-pib",
                    )}
                  disabled={pngBusy !== ""}
                  title="Exportar esta gráfica como PNG"
                >
                  {pngBusy === "gdp" ? "Exportando…" : "PNG"}
                </button>
              </div>
              <EvolutionLineChart
                bind:this={gdpChart}
                dates={dates}
                series={gdpSeries}
                formatter={formatCompact}
                title={`PIB total · ${scopeTitle}`}
                ariaLabel="Evolución del PIB total"
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>PIB per cápita (£ por habitante)</h4>
              <EvolutionLineChart
                dates={dates}
                series={gdpPerCapitaSeries}
                formatter={formatCompact}
                title={`PIB per cápita · ${scopeTitle}`}
                ariaLabel="Evolución del PIB per cápita"
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>Comercio exterior (£)</h4>
              <EvolutionLineChart
                dates={dates}
                series={tradeSeries}
                formatter={formatCompact}
                title={`Exportaciones e importaciones · ${scopeTitle}`}
                ariaLabel="Evolución de exportaciones e importaciones"
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>Ingresos de oro (£)</h4>
              <EvolutionLineChart
                dates={dates}
                series={goldSeries}
                formatter={formatCompact}
                title={`Ingresos de oro · ${scopeTitle}`}
                ariaLabel="Evolución de los ingresos de oro"
                emptyText={noEvolutionText}
              />
            </div>
            {#if scope.gdpShare}
              <div class="chart-block">
                <h4>Cuota del PIB mundial (%)</h4>
                <EvolutionLineChart
                  dates={dates}
                  series={shareSeries}
                  formatter={formatPercent}
                  title={`Cuota del PIB mundial · ${scopeTitle}`}
                  ariaLabel="Evolución de la cuota mundial del PIB"
                  emptyText={noEvolutionText}
                />
              </div>
            {/if}
          </div>
        </section>

        <section class="group">
          <div class="group-head">
            <h3>Población y sociedad</h3>
            <span class="muted small">{scopeTitle}</span>
          </div>
          <div class="chart-grid">
            <div class="chart-block">
              <div class="chart-head">
                <h4>Población total</h4>
                <button
                  class="secondary"
                  onclick={() =>
                    void exportChartPng(
                      "population",
                      populationChart,
                      `Población · ${scopeTitle} · ${latestDate}`,
                      "vic2-evolucion-poblacion",
                    )}
                  disabled={pngBusy !== ""}
                  title="Exportar esta gráfica como PNG"
                >
                  {pngBusy === "population" ? "Exportando…" : "PNG"}
                </button>
              </div>
              <EvolutionLineChart
                bind:this={populationChart}
                dates={dates}
                series={populationSeries}
                formatter={formatCompact}
                title={`Población · ${scopeTitle}`}
                ariaLabel="Evolución de la población"
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>Crecimiento de la población (%)</h4>
              <EvolutionLineChart
                dates={dates}
                series={growthSeries}
                formatter={formatPercent}
                title={`Crecimiento de la población · ${scopeTitle}`}
                ariaLabel="Crecimiento de la población entre fechas"
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>Alfabetización (%)</h4>
              <EvolutionLineChart
                dates={dates}
                series={literacySeries}
                formatter={formatPercent}
                title={`Alfabetización · ${scopeTitle}`}
                ariaLabel="Evolución de la alfabetización"
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>Militancia y conciencia (0–10)</h4>
              <EvolutionLineChart
                dates={dates}
                series={societySeries}
                formatter={formatMetric}
                title={`Militancia y conciencia · ${scopeTitle}`}
                ariaLabel="Evolución de militancia y conciencia"
                emptyText={noEvolutionText}
              />
            </div>
          </div>
        </section>

        <section class="group">
          <div class="group-head">
            <h3>Ejército y marina</h3>
            <span class="muted small">{scopeTitle}</span>
          </div>
          <div class="chart-grid">
            <div class="chart-block">
              <h4>Brigadas terrestres</h4>
              <EvolutionLineChart
                dates={dates}
                series={armyBrigadesSeries}
                formatter={formatInt}
                title={`Brigadas terrestres · ${scopeTitle}`}
                ariaLabel="Evolución de las brigadas terrestres"
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <div class="chart-head">
                <h4>Fuerza militar (hombres)</h4>
                <button
                  class="secondary"
                  onclick={() =>
                    void exportChartPng(
                      "army",
                      armyChart,
                      `Fuerza militar · ${scopeTitle} · ${latestDate}`,
                      "vic2-evolucion-ejercito",
                    )}
                  disabled={pngBusy !== ""}
                  title="Exportar esta gráfica como PNG"
                >
                  {pngBusy === "army" ? "Exportando…" : "PNG"}
                </button>
              </div>
              <EvolutionLineChart
                bind:this={armyChart}
                dates={dates}
                series={armyStrengthSeries}
                formatter={formatCompact}
                title={`Fuerza militar · ${scopeTitle}`}
                ariaLabel="Evolución de la fuerza militar"
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <h4>Barcos de guerra</h4>
              <EvolutionLineChart
                dates={dates}
                series={navyShipsSeries}
                formatter={formatInt}
                title={`Barcos de guerra · ${scopeTitle}`}
                ariaLabel="Evolución de los barcos de guerra"
                emptyText={noEvolutionText}
              />
            </div>
            <div class="chart-block">
              <div class="chart-head">
                <h4>Fuerza naval</h4>
                <button
                  class="secondary"
                  onclick={() =>
                    void exportChartPng(
                      "navy",
                      navyChart,
                      `Fuerza naval · ${scopeTitle} · ${latestDate}`,
                      "vic2-evolucion-marina",
                    )}
                  disabled={pngBusy !== ""}
                  title="Exportar esta gráfica como PNG"
                >
                  {pngBusy === "navy" ? "Exportando…" : "PNG"}
                </button>
              </div>
              <EvolutionLineChart
                bind:this={navyChart}
                dates={dates}
                series={navyStrengthSeries}
                formatter={formatMetric}
                title={`Fuerza naval · ${scopeTitle}`}
                ariaLabel="Evolución de la fuerza naval"
                emptyText={noEvolutionText}
              />
            </div>
          </div>
          <p class="muted small formula-note">
            Brigadas = regimientos del ejército (suma de <code>count</code>) · fuerza militar =
            hombres (<code>strength × count × 1000</code>) · barcos = unidades navales · fuerza
            naval = <code>strength × count / 100</code>.
          </p>
        </section>
      {/if}

      {#if breakdownError}
        <p class="banner error">{breakdownError}</p>
      {/if}
      {#if breakdownLoading}
        <div class="panel loading-panel">
          <p class="muted small">Cargando el desglose de población de {scopeTitle}…</p>
        </div>
      {:else if breakdown}
        <BreakdownSection
          title="Tipos de POP"
          dates={dates}
          values={breakdownPopTypes}
          population={breakdownPopulation}
          names={ctx.popTypeNames}
          scopeLabel={scopeTitle}
          gameDate={latestDate}
          prefix="vic2-evolucion-pop-types"
        />
        <BreakdownSection
          title="Culturas y etnias"
          dates={dates}
          values={breakdownCultures}
          population={breakdownPopulation}
          names={ctx.cultureNames}
          scopeLabel={scopeTitle}
          gameDate={latestDate}
          prefix="vic2-evolucion-culturas"
        />
        <BreakdownSection
          title="Religiones"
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
          <h3>Comparación mundial</h3>
          <span class="muted small">Última fecha: {latestDate}</span>
        </div>
        <p class="muted small">
          Mayores países en la última fecha del timeline. Pulsa un país para ver su evolución
          individual (bandera y series por fecha).
        </p>
        <div class="rank-grid">
          {#each rankings as rank (rank.key)}
            <div class="rank-panel">
              <div class="panel-head">
                <h4>{rank.title}</h4>
                <span class="muted small">Top {rank.rows.length}</span>
              </div>
              {#if rank.rows.length === 0}
                <p class="muted small empty-rank">Sin datos en la última fecha.</p>
              {:else}
                <div class="rank-list">
                  {#each rank.rows as row, index (row.tag)}
                    <button
                      class="rank-row"
                      class:selected={row.tag === selectedTag}
                      onclick={() => (selectedTag = row.tag)}
                      title={`Ver evolución de ${row.name}`}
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
  }
  .scope-select select {
    min-width: 220px;
    max-width: 360px;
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
</style>

<script lang="ts">
  import { untrack } from "svelte";
  import uPlot from "uplot";
  import "uplot/dist/uPlot.min.css";
  import { formatCompact, shortLabel } from "../lib/economy";
  import { t } from "../lib/i18n.svelte";
  import Flag from "./Flag.svelte";

  let {
    categories,
    values,
    fullLabels,
    flagTags,
    height = 220,
    color = "#c9a227",
    formatter = formatCompact,
    ariaLabel = "",
    emptyText = "",
  }: {
    categories: string[];
    values: number[];
    /** Full labels shown in the hover row (axis labels stay shortened). */
    fullLabels?: string[];
    /** Optional country tag per bar to show its flag in the hover row. */
    flagTags?: string[];
    height?: number;
    color?: string;
    formatter?: (n: number) => string;
    ariaLabel?: string;
    emptyText?: string;
  } = $props();

  const chartAriaLabel = $derived(ariaLabel || t("economy.chart.barAria"));
  const chartEmptyText = $derived(emptyText || t("economy.chart.empty"));

  let holder: HTMLDivElement | undefined = $state();
  let hover = $state<{ label: string; value: string; tag: string } | null>(null);
  let chart: uPlot | null = null;

  function makeData(): uPlot.AlignedData {
    const n = categories.length;
    const xs: number[] = [];
    const ys: number[] = [];
    for (let i = 0; i < n; i++) {
      xs.push(i);
      const v = values[i] ?? 0;
      ys.push(Number.isFinite(v) && v > 0 ? v : 0);
    }
    return [xs, ys] as uPlot.AlignedData;
  }

  function buildOptions(width: number): uPlot.Options {
    const many = categories.length > 6;
    return {
      width,
      height,
      legend: { show: false },
      cursor: { show: true },
      scales: {
        x: {
          time: false,
          range: (_u, min, max) => [min - 0.6, max + 0.6],
        },
        y: {
          range: (_u, _min, max) => [0, max > 0 ? max * 1.08 : 1],
        },
      },
      axes: [
        {
          stroke: "#9aa2b1",
          font: "11px 'Segoe UI', system-ui, sans-serif",
          size: many ? 70 : 34,
          rotate: many ? -28 : 0,
          gap: 6,
          grid: { show: false },
          ticks: { show: false },
          // Read the props lazily so relabelling with the same bar count
          // redraws correctly without rebuilding the chart.
          splits: () => categories.map((_, i) => i),
          values: (_u, splits) =>
            splits.map((v) => {
              const i = Math.round(v);
              return i >= 0 && i < categories.length && Math.abs(v - i) < 0.01
                ? shortLabel(categories[i], 10)
                : "";
            }),
        },
        {
          stroke: "#9aa2b1",
          font: "11px 'Segoe UI', system-ui, sans-serif",
          size: 64,
          grid: { stroke: "rgba(154, 162, 177, 0.16)", width: 1 },
          ticks: { stroke: "rgba(154, 162, 177, 0.35)", width: 1 },
          values: (_u, splits) => splits.map((v) => formatter(v)),
        },
      ],
      series: [
        {},
        {
          label: chartAriaLabel,
          stroke: color,
          fill: color,
          paths: uPlot.paths?.bars
            ? uPlot.paths.bars({
                size: [0.62, 42],
                gap: 3,
                radius: 0.12,
              })
            : undefined,
          points: { show: false },
        },
      ],
      hooks: {
        setCursor: [
          (self) => {
            const idx = self.cursor.idx;
            if (idx == null || idx < 0 || idx >= categories.length) {
              if (hover) hover = null;
              return;
            }
            const next = {
              label: fullLabels?.[idx] ?? categories[idx],
              value: formatter(values[idx] ?? 0),
              tag: flagTags?.[idx] ?? "",
            };
            if (
              !hover ||
              hover.label !== next.label ||
              hover.value !== next.value ||
              hover.tag !== next.tag
            ) {
              hover = next;
            }
          },
        ],
      },
    };
  }

  // (Re)build uPlot when the plot element appears or the number of bars
  // changes. The plot element is only rendered for non-empty data, so this
  // also covers charts that start empty and receive data later.
  $effect(() => {
    const el = holder;
    const barCount = categories.length;
    if (!el || barCount === 0) {
      chart = null;
      return;
    }
    const initial = untrack(() => ({
      data: makeData(),
      opts: buildOptions(Math.max(240, Math.floor(el.clientWidth || 520))),
    }));
    const instance = new uPlot(initial.opts, initial.data, el);
    chart = instance;
    const observer = new ResizeObserver((entries) => {
      const w = Math.floor(entries[0]?.contentRect.width ?? 0);
      if (w > 0) instance.setSize({ width: w, height });
    });
    observer.observe(el);
    return () => {
      observer.disconnect();
      if (chart === instance) chart = null;
      instance.destroy();
    };
  });

  // Push new values/labels into the existing chart without recreating it.
  $effect(() => {
    const barCount = categories.length;
    const nextValues = values;
    if (!chart || barCount === 0) return;
    untrack(() => {
      chart?.setData(makeData(), true);
      hover = null;
    });
    void nextValues;
  });

  /** Renders the current chart onto a dark PNG (with an optional title). */
  export function pngDataUrl(title = ""): string | null {
    const source = chart?.ctx?.canvas;
    if (!source || !source.width || !source.height) return null;
    const cssWidth = holder?.clientWidth || source.width;
    const scale = source.width / Math.max(1, cssWidth);
    const titleHeight = title ? Math.round(34 * scale) : 0;
    const out = document.createElement("canvas");
    out.width = source.width;
    out.height = source.height + titleHeight;
    const ctx = out.getContext("2d");
    if (!ctx) return null;
    ctx.fillStyle = "#1d2027";
    ctx.fillRect(0, 0, out.width, out.height);
    if (title) {
      ctx.fillStyle = "#e6e8ee";
      ctx.font = `600 ${Math.round(14 * scale)}px "Segoe UI", system-ui, sans-serif`;
      ctx.textBaseline = "middle";
      ctx.fillText(title, Math.round(14 * scale), Math.round(titleHeight / 2));
    }
    ctx.drawImage(source, 0, titleHeight);
    return out.toDataURL("image/png");
  }
</script>

<div class="chart-box" aria-label={chartAriaLabel}>
  {#if categories.length === 0}
    <p class="muted empty">{chartEmptyText}</p>
  {:else}
    <div class="hover-row">
      {#if hover}
        <span class="hover-label">
          {#if hover.tag}
            <Flag tag={hover.tag} />
          {/if}
          <span class="hover-text">{hover.label}</span>
        </span>
        <strong>{hover.value}</strong>
      {:else}
        <span class="muted">{t("economy.chart.barHint")}</span>
      {/if}
    </div>
    <div class="plot" bind:this={holder}></div>
  {/if}
</div>

<style>
  .chart-box {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    width: 100%;
    min-width: 0;
  }
  .plot {
    width: 100%;
    min-width: 0;
  }
  .empty {
    padding: 1rem 0;
    font-size: 0.82rem;
  }
  .hover-row {
    min-height: 1.2rem;
    font-size: 0.78rem;
    display: flex;
    justify-content: space-between;
    gap: 0.5rem;
    align-items: baseline;
  }
  .hover-label {
    color: var(--accent-2);
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    min-width: 0;
  }
  .hover-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  :global(.u-legend) {
    display: none;
  }
</style>

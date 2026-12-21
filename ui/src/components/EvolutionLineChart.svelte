<script lang="ts">
  import { untrack } from "svelte";
  import uPlot from "uplot";
  import "uplot/dist/uPlot.min.css";
  import type { NumSeries } from "../lib/types";
  import { formatCompact } from "../lib/economy";
  import { localeTag, t } from "../lib/i18n.svelte";

  export interface LineSeries {
    label: string;
    color: string;
    values: NumSeries;
  }

  let {
    dates,
    series,
    height = 230,
    formatter = formatCompact,
    title = "",
    ariaLabel = "",
    emptyText = "",
    zeroBaseline = true,
  }: {
    dates: string[];
    series: LineSeries[];
    height?: number;
    formatter?: (n: number) => string;
    title?: string;
    ariaLabel?: string;
    emptyText?: string;
    /** Keep 0 in the Y axis for magnitudes such as GDP or population. */
    zeroBaseline?: boolean;
  } = $props();

  const chartTitle = $derived(title || t("evolution.chart.defaultTitle"));
  const chartAriaLabel = $derived(ariaLabel || t("evolution.chart.defaultAria"));
  const chartEmptyText = $derived(emptyText || t("evolution.chart.empty"));

  let holder: HTMLDivElement | undefined = $state();
  let hover = $state<{ date: string; rows: Array<{ label: string; color: string; value: string }> } | null>(null);
  let chart: uPlot | null = null;

  const hasData = $derived(
    dates.length > 0 &&
      series.some((s) => s.values.some((v) => v !== null && Number.isFinite(v))),
  );
  const signature = $derived(
    `${localeTag()}|${dates.length}|${series.map((s) => `${s.label}~${s.color}`).join("|")}`,
  );

  function shortDate(date: string): string {
    const parts = date.split(".");
    if (parts.length >= 2) return `${parts[0]}.${parts[1].padStart(2, "0")}`;
    return date;
  }

  function buildData(): uPlot.AlignedData {
    const n = dates.length;
    const xs: number[] = [];
    for (let i = 0; i < n; i++) xs.push(i);
    const cols: Array<Array<number | null>> = series.map((s) => {
      const col: Array<number | null> = [];
      for (let i = 0; i < n; i++) {
        const v = s.values[i];
        col.push(v !== null && v !== undefined && Number.isFinite(v) ? v : null);
      }
      return col;
    });
    return [xs, ...cols] as uPlot.AlignedData;
  }

  function tickIndices(count: number): number[] {
    if (count <= 1) return [0];
    if (count <= 8) return Array.from({ length: count }, (_, i) => i);
    const step = Math.ceil(count / 7);
    const out: number[] = [];
    for (let i = 0; i < count; i += step) out.push(i);
    if (out[out.length - 1] !== count - 1) out.push(count - 1);
    return out;
  }

  function buildOptions(width: number): uPlot.Options {
    const count = dates.length;
    const ticks = tickIndices(count);
    return {
      width,
      height,
      legend: { show: false },
      cursor: { show: true, points: { show: true } },
      scales: {
        x: {
          time: false,
          range: (_u, min, max) => {
            if (min === max) return [min - 0.5, max + 0.5];
            return [min - 0.2, max + 0.2];
          },
        },
        y: {
          range: (_u, min, max) => {
            const lo = Number.isFinite(min) ? min : 0;
            const hi = Number.isFinite(max) ? max : 1;
            if (zeroBaseline) {
              const bottom = Math.min(0, lo);
              const top = hi > bottom ? hi * 1.08 : bottom + 1;
              return [bottom, top === 0 ? 1 : top];
            }
            const span = hi - lo || Math.abs(hi) || 1;
            return [lo - span * 0.08, hi + span * 0.08];
          },
        },
      },
      axes: [
        {
          stroke: "#9aa2b1",
          font: "11px 'Segoe UI', system-ui, sans-serif",
          size: 34,
          rotate: ticks.length > 6 ? -28 : 0,
          gap: 6,
          grid: { show: false },
          ticks: { show: false },
          splits: () => ticks,
          values: (_u, splits) =>
            splits.map((v) => {
              const i = Math.round(v);
              if (i < 0 || i >= count || Math.abs(v - i) > 0.01) return "";
              return shortDate(dates[i]);
            }),
        },
        {
          stroke: "#9aa2b1",
          font: "11px 'Segoe UI', system-ui, sans-serif",
          size: 64,
          grid: { stroke: "rgba(154, 162, 177, 0.16)", width: 1 },
          ticks: { stroke: "rgba(154, 162, 177, 0.35)", width: 1 },
          values: (_u, splits) =>
            splits.map((v) => (Number.isFinite(v) ? formatter(v) : "")),
        },
      ],
      series: [
        {},
        ...series.map((s) => ({
          label: s.label,
          stroke: s.color,
          width: 2,
          points: {
            show: count <= 12,
            size: 5,
            width: 1,
            fill: "#1d2027",
            stroke: s.color,
          },
        })),
      ],
      hooks: {
        setCursor: [
          (self) => {
            const idx = self.cursor.idx;
            if (idx == null || idx < 0 || idx >= count) {
              if (hover) hover = null;
              return;
            }
            const next = {
              date: dates[idx],
              rows: series.map((s) => {
                const value = s.values[idx];
                return {
                  label: s.label,
                  color: s.color,
                  value:
                    value !== null && value !== undefined && Number.isFinite(value)
                      ? formatter(value)
                      : "—",
                };
              }),
            };
            const same =
              hover !== null &&
              hover.date === next.date &&
              hover.rows.length === next.rows.length &&
              hover.rows.every(
                (row, i) =>
                  row.label === next.rows[i].label &&
                  row.value === next.rows[i].value,
              );
            if (!same) hover = next;
          },
        ],
      },
    };
  }

  // Build a chart when the plot element appears or the shape (dates/series)
  // changes. The plot element is only rendered while there is data.
  $effect(() => {
    const el = holder;
    const sig = signature;
    const ok = hasData;
    if (!el || !ok || !sig) {
      chart = null;
      return;
    }
    const initial = untrack(() => ({
      data: buildData(),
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

  // Push new values into the existing chart without recreating it.
  $effect(() => {
    const sig = signature;
    if (!chart || !sig) return;
    const next = buildData();
    untrack(() => {
      chart?.setData(next, true);
      hover = null;
    });
  });

  /** Renders the current chart onto a dark PNG (with an optional title). */
  export function pngDataUrl(imageTitle = ""): string | null {
    const source = chart?.ctx?.canvas;
    if (!source || !source.width || !source.height) return null;
    const cssWidth = holder?.clientWidth || source.width;
    const scale = source.width / Math.max(1, cssWidth);
    const titleHeight = imageTitle ? Math.round(34 * scale) : 0;
    const out = document.createElement("canvas");
    out.width = source.width;
    out.height = source.height + titleHeight;
    const ctx = out.getContext("2d");
    if (!ctx) return null;
    ctx.fillStyle = "#1d2027";
    ctx.fillRect(0, 0, out.width, out.height);
    if (imageTitle) {
      ctx.fillStyle = "#e6e8ee";
      ctx.font = `600 ${Math.round(14 * scale)}px "Segoe UI", system-ui, sans-serif`;
      ctx.textBaseline = "middle";
      ctx.fillText(imageTitle, Math.round(14 * scale), Math.round(titleHeight / 2));
    }
    ctx.drawImage(source, 0, titleHeight);
    return out.toDataURL("image/png");
  }
</script>

<div class="line-box" aria-label={chartAriaLabel} title={chartTitle}>
  {#if !hasData}
    <p class="muted empty">{chartEmptyText}</p>
  {:else}
    <div class="legend" aria-hidden="true">
      {#each series as s (s.label)}
        <span class="legend-item">
          <span class="swatch" style={`background:${s.color}`}></span>
          <span class="legend-label">{s.label}</span>
        </span>
      {/each}
    </div>
    <div class="hover-row">
      {#if hover}
        <span class="hover-date">{hover.date}</span>
        <span class="hover-values">
          {#each hover.rows as row (row.label)}
            <span class="hover-value">
              <span class="swatch" style={`background:${row.color}`}></span>
              <span class="muted">{row.label}:</span>
              <strong>{row.value}</strong>
            </span>
          {/each}
        </span>
      {:else}
        <span class="muted">{t("evolution.chart.hoverHint")}</span>
      {/if}
    </div>
    <div class="plot" bind:this={holder}></div>
  {/if}
</div>

<style>
  .line-box {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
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
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem 0.65rem;
    font-size: 0.74rem;
    color: var(--muted);
  }
  .legend-item {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    min-width: 0;
  }
  .legend-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 160px;
  }
  .swatch {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    flex: none;
    display: inline-block;
  }
  .hover-row {
    min-height: 1.3rem;
    font-size: 0.76rem;
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
    flex-wrap: wrap;
  }
  .hover-date {
    color: var(--accent-2);
    font-weight: 600;
  }
  .hover-values {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 0.15rem 0.6rem;
  }
  .hover-value {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    white-space: nowrap;
  }
  :global(.u-legend) {
    display: none;
  }
</style>

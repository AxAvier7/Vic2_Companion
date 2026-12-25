<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import type { CompareMetric } from "../lib/types";

  let {
    metrics,
    labeler,
    formatter,
    emptyText = "",
  }: {
    metrics: CompareMetric[];
    labeler: (key: string) => string;
    formatter: (metric: CompareMetric, value: number) => string;
    emptyText?: string;
  } = $props();

  const chartEmptyText = $derived(emptyText || t("compare.bars.empty"));

  function width(value: number, max: number): string {
    if (!(max > 0) || !Number.isFinite(value)) return "0%";
    const ratio = Math.min(1, Math.abs(value) / max);
    if (value !== 0 && ratio < 0.02) return "2%";
    return `${ratio * 100}%`;
  }

  function maxOf(metric: CompareMetric): number {
    const a = Number.isFinite(metric.a) ? Math.abs(metric.a) : 0;
    const b = Number.isFinite(metric.b) ? Math.abs(metric.b) : 0;
    return Math.max(a, b);
  }

  function betterLabel(metric: CompareMetric): string {
    if (metric.better === "a") return t("compare.bars.a");
    if (metric.better === "b") return t("compare.bars.b");
    if (metric.better === "equal") return "=";
    return "";
  }
</script>

<div class="bars" role="img" aria-label={t("compare.bars.aria")}>
  {#if metrics.length === 0}
    <p class="muted empty">{chartEmptyText}</p>
  {:else}
    <div class="legend" aria-hidden="true">
      <span class="legend-item">
        <span class="swatch a"></span>
        {t("compare.bars.a")}
      </span>
      <span class="legend-item">
        <span class="swatch b"></span>
        {t("compare.bars.b")}
      </span>
    </div>
    <div class="rows">
      {#each metrics as metric (metric.key)}
        {@const max = maxOf(metric)}
        <div class="bar-row">
          <span class="bar-label" title={labeler(metric.key)}>{labeler(metric.key)}</span>
          <div class="bar-track">
            <div class="bar-line">
              <span class="bar-fill a" style={`width:${width(metric.a, max)}`}></span>
              <span class="bar-value">{formatter(metric, metric.a)}</span>
            </div>
            <div class="bar-line">
              <span class="bar-fill b" style={`width:${width(metric.b, max)}`}></span>
              <span class="bar-value">{formatter(metric, metric.b)}</span>
            </div>
          </div>
          <span class={`better ${metric.better}`}>{betterLabel(metric)}</span>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .bars {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    min-width: 0;
  }
  .empty {
    margin: 0;
    padding: 0.6rem 0;
    font-size: 0.82rem;
  }
  .legend {
    display: flex;
    gap: 0.8rem;
    font-size: 0.75rem;
    color: var(--muted);
  }
  .legend-item {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
  }
  .swatch {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    display: inline-block;
  }
  .swatch.a,
  .bar-fill.a {
    background: var(--accent-2);
  }
  .swatch.b,
  .bar-fill.b {
    background: var(--accent);
  }
  .rows {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 0.45rem 1.2rem;
  }
  .bar-row {
    display: grid;
    grid-template-columns: minmax(110px, 1.1fr) minmax(90px, 1.4fr) 1.4rem;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.78rem;
  }
  .bar-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
  }
  .bar-track {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    min-width: 0;
  }
  .bar-line {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    min-width: 0;
  }
  .bar-fill {
    display: block;
    height: 7px;
    border-radius: 2px;
    flex: none;
    min-width: 0;
  }
  .bar-value {
    font-size: 0.7rem;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .better {
    font-weight: 700;
    font-size: 0.74rem;
    text-align: center;
  }
  .better.a {
    color: var(--accent-2);
  }
  .better.b {
    color: var(--accent);
  }
  .better.equal,
  .better.none {
    color: var(--muted);
  }
</style>

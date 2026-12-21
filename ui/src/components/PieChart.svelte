<script lang="ts">
  import { untrack } from "svelte";
  import { formatCompact, formatPercent } from "../lib/economy";
  import { t } from "../lib/i18n.svelte";

  interface PieItem {
    label: string;
    value: number;
    color?: string;
    detail?: string;
  }

  interface Slice {
    label: string;
    value: number;
    color: string;
    detail: string;
    share: number;
  }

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
    items,
    height = 220,
    valueFormatter = formatCompact,
    ariaLabel = "",
    emptyText = "",
    onselect,
  }: {
    items: PieItem[];
    height?: number;
    valueFormatter?: (n: number) => string;
    ariaLabel?: string;
    emptyText?: string;
    /** Called when a legend row is clicked (if provided). */
    onselect?: (index: number) => void;
  } = $props();

  const chartAriaLabel = $derived(ariaLabel || t("economy.chart.pieAria"));
  const chartEmptyText = $derived(emptyText || t("economy.chart.empty"));

  let canvasEl: HTMLCanvasElement | undefined = $state();
  let wrapEl: HTMLDivElement | undefined = $state();
  let hoverIndex = $state<number | null>(null);
  let geometry = { cx: 0, cy: 0, r: 0 };

  const slices = $derived.by((): Slice[] => {
    const valid = items.filter(
      (item) => Number.isFinite(item.value) && item.value > 0,
    );
    const total = valid.reduce((sum, item) => sum + item.value, 0);
    if (!(total > 0)) return [];
    return valid.map((item, index) => ({
      label: item.label,
      value: item.value,
      color: item.color ?? PALETTE[index % PALETTE.length],
      detail: item.detail ?? "",
      share: (item.value / total) * 100,
    }));
  });

  const activeSlice = $derived(
    hoverIndex !== null ? (slices[hoverIndex] ?? null) : null,
  );

  function draw(
    canvas: HTMLCanvasElement,
    data: Slice[],
    hover: number | null,
  ) {
    const dpr = Math.max(1, Math.min(2.5, window.devicePixelRatio || 1));
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(140, Math.round(rect.width || 320));
    const h = Math.max(120, Math.round(height));
    const pixelW = Math.round(w * dpr);
    const pixelH = Math.round(h * dpr);
    if (canvas.width !== pixelW || canvas.height !== pixelH) {
      canvas.width = pixelW;
      canvas.height = pixelH;
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    const cx = w / 2;
    const cy = h / 2;
    const r = Math.max(20, Math.min(w, h) / 2 - 14);
    geometry = { cx, cy, r };

    const total = data.reduce((sum, slice) => sum + slice.value, 0);
    if (!(total > 0)) return;

    let start = -Math.PI / 2;
    data.forEach((slice, index) => {
      const angle = (slice.value / total) * Math.PI * 2;
      const end = start + angle;
      const active = hover === index;
      const dimmed = hover !== null && !active;
      const offset = active ? 4 : 0;
      const mid = start + angle / 2;
      const ox = Math.cos(mid) * offset;
      const oy = Math.sin(mid) * offset;

      ctx.save();
      ctx.globalAlpha = dimmed ? 0.5 : 1;
      ctx.beginPath();
      if (data.length === 1) {
        ctx.arc(cx + ox, cy + oy, r, 0, Math.PI * 2);
      } else {
        ctx.moveTo(cx + ox, cy + oy);
        ctx.arc(cx + ox, cy + oy, r, start, end);
        ctx.closePath();
      }
      ctx.fillStyle = slice.color;
      ctx.fill();
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = "#1d2027";
      ctx.stroke();
      ctx.restore();

      const ratio = slice.value / total;
      if (ratio >= 0.07) {
        const lr = r * 0.62;
        const lx = cx + ox + Math.cos(mid) * lr;
        const ly = cy + oy + Math.sin(mid) * lr;
        const text = `${Math.round(ratio * 100)}%`;
        ctx.save();
        ctx.font = "600 11px 'Segoe UI', system-ui, sans-serif";
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        ctx.lineWidth = 3;
        ctx.strokeStyle = "rgba(12, 14, 18, 0.62)";
        ctx.strokeText(text, lx, ly);
        ctx.fillStyle = "#ffffff";
        ctx.fillText(text, lx, ly);
        ctx.restore();
      }
      start = end;
    });
  }

  function redraw() {
    const el = canvasEl;
    if (!el) return;
    untrack(() => draw(el, slices, hoverIndex));
  }

  $effect(() => {
    const el = canvasEl;
    if (!el) return;
    const data = slices;
    const hover = hoverIndex;
    void height;
    draw(el, data, hover);
  });

  $effect(() => {
    const el = wrapEl;
    if (!el) return;
    const observer = new ResizeObserver(() => redraw());
    observer.observe(el);
    return () => observer.disconnect();
  });

  function onMove(event: MouseEvent) {
    const el = canvasEl;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const x = event.clientX - rect.left;
    const y = event.clientY - rect.top;
    const dx = x - geometry.cx;
    const dy = y - geometry.cy;
    if (dx * dx + dy * dy > geometry.r * geometry.r) {
      hoverIndex = null;
      return;
    }
    const total = slices.reduce((sum, slice) => sum + slice.value, 0);
    if (!(total > 0)) return;
    let angle = Math.atan2(dy, dx) + Math.PI / 2;
    while (angle < 0) angle += Math.PI * 2;
    angle %= Math.PI * 2;
    let acc = 0;
    for (let i = 0; i < slices.length; i++) {
      const span = (slices[i].value / total) * Math.PI * 2;
      if (angle >= acc && angle < acc + span) {
        hoverIndex = i;
        return;
      }
      acc += span;
    }
    hoverIndex = slices.length - 1;
  }

  function fitText(
    ctx: CanvasRenderingContext2D,
    text: string,
    maxWidth: number,
  ): string {
    if (maxWidth <= 0) return "";
    if (ctx.measureText(text).width <= maxWidth) return text;
    let lo = 0;
    let hi = text.length;
    while (lo < hi) {
      const mid = Math.ceil((lo + hi) / 2);
      if (ctx.measureText(`${text.slice(0, mid)}…`).width <= maxWidth) {
        lo = mid;
      } else {
        hi = mid - 1;
      }
    }
    return `${text.slice(0, lo)}…`;
  }

  /** Renders the pie and its legend onto a dark PNG with an optional title. */
  export function pngDataUrl(imageTitle = ""): string | null {
    const data = slices;
    const total = data.reduce((sum, slice) => sum + slice.value, 0);
    if (data.length === 0 || !(total > 0)) return null;

    const scale = 2;
    const width = 720;
    const titleH = imageTitle ? 42 : 0;
    const rowH = 23;
    const pieSize = 270;
    const legendH = data.length * rowH + 8;
    const bodyH = Math.max(pieSize, legendH);
    const height = titleH + bodyH + 20;

    const out = document.createElement("canvas");
    out.width = Math.round(width * scale);
    out.height = Math.round(height * scale);
    const ctx = out.getContext("2d");
    if (!ctx) return null;
    ctx.scale(scale, scale);
    ctx.fillStyle = "#1d2027";
    ctx.fillRect(0, 0, width, height);

    if (imageTitle) {
      ctx.fillStyle = "#e6e8ee";
      ctx.font = "600 16px 'Segoe UI', system-ui, sans-serif";
      ctx.textBaseline = "middle";
      ctx.fillText(imageTitle, 16, 21);
    }

    const cx = 148;
    const cy = titleH + bodyH / 2;
    const r = Math.min(120, bodyH / 2 - 10);
    let start = -Math.PI / 2;
    for (const slice of data) {
      const angle = (slice.value / total) * Math.PI * 2;
      ctx.beginPath();
      ctx.moveTo(cx, cy);
      ctx.arc(cx, cy, r, start, start + angle);
      ctx.closePath();
      ctx.fillStyle = slice.color;
      ctx.fill();
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = "#1d2027";
      ctx.stroke();

      const ratio = slice.value / total;
      if (ratio >= 0.07) {
        const mid = start + angle / 2;
        const lx = cx + Math.cos(mid) * r * 0.62;
        const ly = cy + Math.sin(mid) * r * 0.62;
        const text = `${Math.round(ratio * 100)}%`;
        ctx.font = "600 11px 'Segoe UI', system-ui, sans-serif";
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        ctx.lineWidth = 3;
        ctx.strokeStyle = "rgba(12, 14, 18, 0.62)";
        ctx.strokeText(text, lx, ly);
        ctx.fillStyle = "#ffffff";
        ctx.fillText(text, lx, ly);
      }
      start += angle;
    }

    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    let y = titleH + 18;
    const legendX = 300;
    for (const slice of data) {
      ctx.fillStyle = slice.color;
      ctx.beginPath();
      ctx.arc(legendX + 5, y, 5, 0, Math.PI * 2);
      ctx.fill();

      const valueText = `${valueFormatter(slice.value)} · ${formatPercent(slice.share)}`;
      ctx.font = "12px 'Segoe UI', system-ui, sans-serif";
      const valueW = ctx.measureText(valueText).width;
      const label = fitText(
        ctx,
        `${slice.label}${slice.detail ? ` · ${slice.detail}` : ""}`,
        width - legendX - 18 - valueW - 18,
      );
      ctx.fillStyle = "#e6e8ee";
      ctx.fillText(label, legendX + 17, y);
      ctx.fillStyle = "#c9ced8";
      ctx.textAlign = "right";
      ctx.fillText(valueText, width - 16, y);
      ctx.textAlign = "left";
      y += rowH;
    }
    return out.toDataURL("image/png");
  }
</script>

<div class="pie-box" aria-label={chartAriaLabel}>
  {#if slices.length === 0}
    <p class="muted empty">{chartEmptyText}</p>
  {:else}
    <div class="hover-row">
      {#if activeSlice}
        <span class="hover-label">
          <span class="swatch" style={`background:${activeSlice.color}`}></span>
          <span>{activeSlice.label}</span>
          {#if activeSlice.detail}
            <span class="muted">· {activeSlice.detail}</span>
          {/if}
        </span>
        <strong>
          {valueFormatter(activeSlice.value)} · {formatPercent(activeSlice.share)}
        </strong>
      {:else}
        <span class="muted">
          {t("economy.chart.pieHint")}
        </span>
      {/if}
    </div>
    <div
      class="pie-stage"
      bind:this={wrapEl}
      style={`height:${height}px`}
      role="img"
      aria-label={chartAriaLabel}
    >
      <canvas
        bind:this={canvasEl}
        class="pie-canvas"
        style={`height:${height}px`}
        onmousemove={onMove}
        onmouseleave={() => (hoverIndex = null)}
      ></canvas>
    </div>
    <div class="legend-list">
      {#each slices as slice, index (index)}
        <button
          type="button"
          class="legend-row"
          class:active={hoverIndex === index}
          class:selectable={!!onselect}
          onmouseenter={() => (hoverIndex = index)}
          onmouseleave={() => (hoverIndex = null)}
          onfocus={() => (hoverIndex = index)}
          onblur={() => (hoverIndex = null)}
          onclick={() => onselect?.(index)}
          title={`${slice.label}${slice.detail ? ` · ${slice.detail}` : ""}`}
        >
          <span class="swatch" style={`background:${slice.color}`}></span>
          <span class="legend-label">
            {slice.label}
            {#if slice.detail}
              <span class="muted">· {slice.detail}</span>
            {/if}
          </span>
          <span class="legend-value">
            {valueFormatter(slice.value)}
            <span class="muted">{formatPercent(slice.share)}</span>
          </span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .pie-box {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    width: 100%;
    min-width: 0;
  }
  .pie-stage {
    width: 100%;
    min-width: 0;
  }
  .pie-canvas {
    display: block;
    width: 100%;
    min-width: 0;
  }
  .empty {
    padding: 1rem 0;
    font-size: 0.82rem;
    margin: 0;
  }
  .hover-row {
    min-height: 1.2rem;
    font-size: 0.78rem;
    display: flex;
    justify-content: space-between;
    gap: 0.5rem;
    align-items: baseline;
    flex-wrap: wrap;
  }
  .hover-label {
    color: var(--accent-2);
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    min-width: 0;
  }
  .swatch {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    flex: none;
    display: inline-block;
  }
  .legend-list {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 0.1rem 0.5rem;
    max-height: 190px;
    overflow: auto;
  }
  .legend-row {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    width: 100%;
    min-width: 0;
    padding: 0.15rem 0.25rem;
    border: 1px solid transparent;
    border-radius: 4px;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 0.74rem;
    text-align: left;
    cursor: default;
  }
  .legend-row:hover,
  .legend-row.active {
    background: var(--panel-2);
    border-color: var(--border);
  }
  .legend-row.selectable {
    cursor: pointer;
  }
  .legend-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .legend-value {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
</style>

<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { MapCountry, MapMetadata, MapProvince } from "../lib/types";
  import { formatNumber } from "../lib/format";
  import { t } from "../lib/i18n.svelte";
  import Flag from "./Flag.svelte";

  let {
    metadata,
    raster,
    selectedTag = "",
    onOpenCountry,
  }: {
    metadata: MapMetadata;
    raster: Uint16Array;
    selectedTag?: string;
    onOpenCountry?: (tag: string) => void;
  } = $props();

  const WATER: [number, number, number] = [47, 111, 159];
  const UNOWNED: [number, number, number] = [92, 96, 104];
  const SELECTED_TINT: [number, number, number] = [201, 162, 39];
  const SELECTED_MIX = 0.45;
  const MIN_ZOOM = 1;
  const MAX_ZOOM = 12;

  let wrap = $state<HTMLDivElement | null>(null);
  let canvas = $state<HTMLCanvasElement | null>(null);
  // Zoom and pan are stored in screen-normalized units so resizing the canvas
  // keeps the same visible region. A zoom of 1 shows the whole world.
  let zoom = $state(1);
  let panX = $state(0);
  let panY = $state(0);
  let dragging = $state(false);
  let dragMoved = false;
  let suppressClick = false;
  let dragStart = { clientX: 0, clientY: 0, panX: 0, panY: 0 };
  let paintedMetadata: MapMetadata | null = null;
  let tip = $state<{
    left: number;
    top: number;
    title: string;
    flagTag: string;
    owner: string;
    controller: string;
    population: string;
    water: boolean;
  } | null>(null);

  // Offscreen canvas at the raster resolution (province ids). The visible
  // canvas only scales this image, so resizing is cheap and the exported PNG
  // is always at full map resolution.
  let baseCanvas: HTMLCanvasElement | null = null;
  let imageData: ImageData | null = null;
  let imageWidth = 0;
  let imageHeight = 0;

  const provinceById = $derived.by(() => {
    const map = new Map<number, MapProvince>();
    for (const province of metadata.provinces) map.set(province.id, province);
    return map;
  });

  const countryByTag = $derived.by(() => {
    const map = new Map<string, MapCountry>();
    for (const country of metadata.countries) map.set(country.tag, country);
    return map;
  });

  function countryLabel(tag: string): string {
    if (!tag) return "—";
    const country = countryByTag.get(tag);
    if (!country) return tag;
    const name = country.name || tag;
    return name === tag ? tag : `${name} (${tag})`;
  }

  function blend(
    color: [number, number, number],
    tint: [number, number, number],
    amount: number,
  ): [number, number, number] {
    return [
      Math.round(color[0] + (tint[0] - color[0]) * amount),
      Math.round(color[1] + (tint[1] - color[1]) * amount),
      Math.round(color[2] + (tint[2] - color[2]) * amount),
    ];
  }

  function paintMap(meta: MapMetadata, ids: Uint16Array, selected: string): void {
    const width = meta.width;
    const height = meta.height;
    if (width <= 0 || height <= 0 || ids.length !== width * height) return;

    if (meta !== paintedMetadata) {
      paintedMetadata = meta;
      zoom = 1;
      panX = 0;
      panY = 0;
    }

    if (!baseCanvas) baseCanvas = document.createElement("canvas");
    if (baseCanvas.width !== width || baseCanvas.height !== height) {
      baseCanvas.width = width;
      baseCanvas.height = height;
    }
    const baseCtx = baseCanvas.getContext("2d");
    if (!baseCtx) return;

    if (!imageData || imageWidth !== width || imageHeight !== height) {
      imageData = new ImageData(width, height);
      imageWidth = width;
      imageHeight = height;
    }

    // Province id -> RGB lookup table (id 0 and unknown ids stay water).
    const table = new Uint8Array(65536 * 3);
    for (let id = 0; id < 65536; id++) {
      const offset = id * 3;
      table[offset] = WATER[0];
      table[offset + 1] = WATER[1];
      table[offset + 2] = WATER[2];
    }
    for (const province of meta.provinces) {
      if (province.id <= 0 || province.id > 65535) continue;
      let color: [number, number, number] = UNOWNED;
      if (province.owner) {
        const country = countryByTag.get(province.owner);
        if (country) color = country.color;
      }
      if (selected && province.owner === selected) {
        color = blend(color, SELECTED_TINT, SELECTED_MIX);
      }
      const offset = province.id * 3;
      table[offset] = color[0];
      table[offset + 1] = color[1];
      table[offset + 2] = color[2];
    }

    const data = imageData.data;
    for (let index = 0, pixel = 0; index < ids.length; index++, pixel += 4) {
      const offset = ids[index] * 3;
      data[pixel] = table[offset];
      data[pixel + 1] = table[offset + 1];
      data[pixel + 2] = table[offset + 2];
      data[pixel + 3] = 255;
    }
    baseCtx.putImageData(imageData, 0, 0);
    drawToScreen();
  }

  function drawToScreen(): void {
    if (!canvas || !baseCanvas || !baseCanvas.width || !baseCanvas.height) return;
    const cssWidth = Math.floor(canvas.clientWidth);
    const cssHeight = Math.floor(canvas.clientHeight);
    if (cssWidth <= 0 || cssHeight <= 0) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const width = Math.max(1, Math.round(cssWidth * dpr));
    const height = Math.max(1, Math.round(cssHeight * dpr));
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, cssWidth, cssHeight);
    ctx.imageSmoothingEnabled = zoom < 3;
    ctx.save();
    ctx.translate(panX * cssWidth, panY * cssHeight);
    ctx.scale(zoom, zoom);
    ctx.drawImage(baseCanvas, 0, 0, cssWidth, cssHeight);
    ctx.restore();
  }

  function clampPan(): void {
    const minPan = 1 - zoom;
    panX = Math.min(0, Math.max(minPan, panX));
    panY = Math.min(0, Math.max(minPan, panY));
  }

  function setZoom(next: number, anchorX = 0.5, anchorY = 0.5): void {
    const clamped = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, next));
    if (clamped === zoom) return;
    panX = anchorX - ((anchorX - panX) / zoom) * clamped;
    panY = anchorY - ((anchorY - panY) / zoom) * clamped;
    zoom = clamped;
    clampPan();
    drawToScreen();
  }

  export function resetZoom(): void {
    zoom = 1;
    panX = 0;
    panY = 0;
    tip = null;
    drawToScreen();
  }

  function onWheel(event: WheelEvent): void {
    if (!canvas) return;
    event.preventDefault();
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const delta =
      event.deltaMode === 1
        ? event.deltaY * 16
        : event.deltaMode === 2
          ? event.deltaY * rect.height
          : event.deltaY;
    const anchorX = (event.clientX - rect.left) / rect.width;
    const anchorY = (event.clientY - rect.top) / rect.height;
    setZoom(zoom * Math.exp(-delta * 0.0015), anchorX, anchorY);
    tip = null;
  }

  function hitTest(clientX: number, clientY: number): { id: number } | null {
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    const nx = (clientX - rect.left) / rect.width;
    const ny = (clientY - rect.top) / rect.height;
    const fx = (nx - panX) / zoom;
    const fy = (ny - panY) / zoom;
    if (fx < 0 || fy < 0 || fx >= 1 || fy >= 1) return null;
    const x = Math.min(metadata.width - 1, Math.floor(fx * metadata.width));
    const y = Math.min(metadata.height - 1, Math.floor(fy * metadata.height));
    return { id: raster[y * metadata.width + x] ?? 0 };
  }

  function updateTooltip(event: PointerEvent) {
    if (!wrap) return;
    const hit = hitTest(event.clientX, event.clientY);
    if (!hit) {
      tip = null;
      return;
    }
    const wrapRect = wrap.getBoundingClientRect();
    const relX = event.clientX - wrapRect.left;
    const relY = event.clientY - wrapRect.top;
    const tipWidth = 240;
    const tipHeight = 118;
    const left =
      relX + 14 + tipWidth > wrapRect.width
        ? Math.max(4, relX - 14 - tipWidth)
        : relX + 14;
    const top =
      relY + 14 + tipHeight > wrapRect.height
        ? Math.max(4, relY - 14 - tipHeight)
        : relY + 14;

    if (!hit.id) {
      tip = {
        left,
        top,
        title: t("map.tooltipWaterTitle"),
        flagTag: "",
        owner: "",
        controller: "",
        population: "",
        water: true,
      };
      return;
    }
    const province = provinceById.get(hit.id);
    if (!province) {
      tip = {
        left,
        top,
        title: t("map.unknownProvince", { id: hit.id }),
        flagTag: "",
        owner: "—",
        controller: "—",
        population: "0",
        water: false,
      };
      return;
    }
    tip = {
      left,
      top,
      title: province.name || t("map.unknownProvince", { id: hit.id }),
      flagTag: province.owner || province.controller || "",
      owner: province.owner ? countryLabel(province.owner) : t("map.unowned"),
      controller: province.controller ? countryLabel(province.controller) : "—",
      population: formatNumber(province.population),
      water: false,
    };
  }

  function onPointerDown(event: PointerEvent) {
    if (event.button !== 0 || !canvas || zoom <= MIN_ZOOM) return;
    dragging = true;
    dragMoved = false;
    dragStart = {
      clientX: event.clientX,
      clientY: event.clientY,
      panX,
      panY,
    };
    canvas.setPointerCapture(event.pointerId);
    tip = null;
  }

  function onPointerMove(event: PointerEvent) {
    if (dragging && canvas) {
      const rect = canvas.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;
      const dx = event.clientX - dragStart.clientX;
      const dy = event.clientY - dragStart.clientY;
      if (Math.abs(dx) + Math.abs(dy) > 3) dragMoved = true;
      if (dragMoved) {
        panX = dragStart.panX + dx / rect.width;
        panY = dragStart.panY + dy / rect.height;
        clampPan();
        drawToScreen();
      }
      return;
    }
    updateTooltip(event);
  }

  function onPointerUp(event: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    suppressClick = dragMoved;
    if (canvas?.hasPointerCapture(event.pointerId)) {
      canvas.releasePointerCapture(event.pointerId);
    }
    if (suppressClick) {
      window.setTimeout(() => {
        suppressClick = false;
      }, 0);
    }
  }

  function onClick(event: MouseEvent) {
    if (suppressClick) {
      suppressClick = false;
      return;
    }
    const hit = hitTest(event.clientX, event.clientY);
    if (!hit || !hit.id) return;
    const province = provinceById.get(hit.id);
    if (!province) return;
    const tag = province.owner || province.controller;
    if (tag) onOpenCountry?.(tag);
  }

  /** Full-resolution PNG of the political map (including the selected highlight). */
  export function pngDataUrl(imageTitle = ""): string | null {
    if (!baseCanvas || !baseCanvas.width || !baseCanvas.height) return null;
    const source = baseCanvas;
    const titleHeight = imageTitle
      ? Math.max(28, Math.round(source.width * 0.024))
      : 0;
    const out = document.createElement("canvas");
    out.width = source.width;
    out.height = source.height + titleHeight;
    const ctx = out.getContext("2d");
    if (!ctx) return null;
    ctx.fillStyle = "#1d2027";
    ctx.fillRect(0, 0, out.width, out.height);
    if (imageTitle && titleHeight > 0) {
      const fontSize = Math.max(14, Math.round(titleHeight * 0.55));
      ctx.fillStyle = "#e6e8ee";
      ctx.font = `600 ${fontSize}px "Segoe UI", system-ui, sans-serif`;
      ctx.textBaseline = "middle";
      ctx.fillText(imageTitle, Math.round(fontSize * 0.7), titleHeight / 2);
    }
    ctx.drawImage(source, 0, titleHeight);
    return out.toDataURL("image/png");
  }

  $effect(() => {
    const meta = metadata;
    const ids = raster;
    const selected = selectedTag;
    untrack(() => paintMap(meta, ids, selected));
  });

  onMount(() => {
    if (!wrap) return;
    const observer = new ResizeObserver(() => drawToScreen());
    observer.observe(wrap);
    const element = canvas;
    element?.addEventListener("wheel", onWheel, { passive: false });
    drawToScreen();
    return () => {
      observer.disconnect();
      element?.removeEventListener("wheel", onWheel);
    };
  });
</script>

<div class="world-map" bind:this={wrap}>
  <div
    class="canvas-wrap"
    style={`aspect-ratio: ${metadata.width} / ${metadata.height};`}
    role="img"
    aria-label={t("map.canvasAria")}
  >
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <canvas
      bind:this={canvas}
      tabindex="-1"
      class:zoomed={zoom > MIN_ZOOM}
      class:grabbing={dragging}
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={onPointerUp}
      onpointerleave={() => {
        if (!dragging) tip = null;
      }}
      onclick={onClick}
    ></canvas>
    <div class="zoom-controls">
      <button
        type="button"
        title={t("map.zoomOut")}
        aria-label={t("map.zoomOut")}
        onclick={() => setZoom(zoom / 1.5)}
        disabled={zoom <= MIN_ZOOM}>−</button
      >
      <button
        type="button"
        class="zoom-level"
        title={t("map.zoomReset")}
        aria-label={t("map.zoomReset")}
        onclick={resetZoom}>{Math.round(zoom * 100)}%</button
      >
      <button
        type="button"
        title={t("map.zoomIn")}
        aria-label={t("map.zoomIn")}
        onclick={() => setZoom(zoom * 1.5)}
        disabled={zoom >= MAX_ZOOM}>+</button
      >
    </div>
    {#if tip}
      <div class="tooltip" style={`left:${tip.left}px; top:${tip.top}px;`}>
        {#if tip.water}
          <strong>{tip.title}</strong>
          <div class="muted">{t("map.tooltipWaterBody")}</div>
        {:else}
          <div class="tip-head">
            {#if tip.flagTag}
              <Flag tag={tip.flagTag} width={30} />
            {/if}
            <strong>{tip.title}</strong>
          </div>
          <div><span class="muted">{t("map.tooltipOwner")}:</span> {tip.owner}</div>
          <div>
            <span class="muted">{t("map.tooltipController")}:</span>
            {tip.controller}
          </div>
          <div><span class="muted">{t("map.population")}:</span> {tip.population}</div>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .world-map {
    width: 100%;
  }
  .canvas-wrap {
    position: relative;
    width: 100%;
    background: #223040;
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    cursor: crosshair;
    touch-action: none;
  }
  canvas.zoomed {
    cursor: grab;
  }
  canvas.grabbing {
    cursor: grabbing;
  }
  .zoom-controls {
    position: absolute;
    right: 0.5rem;
    bottom: 0.5rem;
    z-index: 5;
    display: inline-flex;
    align-items: center;
    gap: 0.15rem;
    padding: 0.15rem;
    background: rgba(17, 19, 24, 0.88);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 3px 10px rgba(0, 0, 0, 0.3);
  }
  .zoom-controls button {
    border: none;
    border-radius: 4px;
    background: transparent;
    color: inherit;
    min-width: 1.55rem;
    height: 1.55rem;
    padding: 0 0.35rem;
    font-size: 0.85rem;
    line-height: 1;
    cursor: pointer;
  }
  .zoom-controls button:hover:not(:disabled) {
    background: var(--panel-2);
  }
  .zoom-controls button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .zoom-controls .zoom-level {
    min-width: 3.1rem;
    font-size: 0.75rem;
    font-variant-numeric: tabular-nums;
  }
  .tooltip {
    position: absolute;
    z-index: 10;
    pointer-events: none;
    background: rgba(17, 19, 24, 0.96);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.45rem 0.6rem;
    font-size: 0.78rem;
    line-height: 1.4;
    max-width: 240px;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.35);
  }
  .tip-head {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    margin-bottom: 0.25rem;
  }
  .tooltip strong {
    display: block;
  }
</style>

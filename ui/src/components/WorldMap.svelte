<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { MapCountry, MapMetadata, MapProvince } from "../lib/types";
  import { formatNumber } from "../lib/format";
  import { t } from "../lib/i18n.svelte";
  import {
    SELECTION_OUTLINE,
    SELECTION_OUTLINE_DARK,
    UNOWNED,
    WATER,
    blendColor,
    highlightCountryColor,
  } from "../lib/mapColors";
  import type { Rgb } from "../lib/mapColors";
  import type { MapThemeData, MapThemeTooltipRow } from "../lib/mapThemes";
  import Flag from "./Flag.svelte";

  let {
    metadata,
    raster,
    theme,
    selectedTag = "",
    onOpenCountry,
  }: {
    metadata: MapMetadata;
    raster: Uint16Array;
    theme: MapThemeData;
    selectedTag?: string;
    onOpenCountry?: (tag: string) => void;
  } = $props();

  const BORDER_DARK: Rgb = [18, 20, 26];
  const STATE_BORDER_DARK: Rgb = [28, 22, 18];
  const LITTLE_ENDIAN = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1;
  const MIN_ZOOM = 1;
  const MAX_ZOOM = 12;

  function packColor(color: Rgb): number {
    return LITTLE_ENDIAN
      ? (((255 << 24) | (color[2] << 16) | (color[1] << 8) | color[0]) >>> 0)
      : (((color[0] << 24) | (color[1] << 16) | (color[2] << 8) | 255) >>> 0);
  }

  const WATER32 = packColor(WATER);
  const SELECTION_OUTLINE32 = packColor(SELECTION_OUTLINE);
  const SELECTION_OUTLINE_DARK32 = packColor(SELECTION_OUTLINE_DARK);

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
    state: string;
    population: string;
    water: boolean;
    sea: boolean;
    rows: MapThemeTooltipRow[];
  } | null>(null);

  // Offscreen canvas at the native raster resolution. The visible canvas only
  // scales this image, so resizing is cheap and the exported PNG is always at
  // full map resolution.
  let baseCanvas: HTMLCanvasElement | null = null;
  let imageData: ImageData | null = null;
  let imageWidth = 0;
  let imageHeight = 0;

  interface GeoCache {
    metadata: MapMetadata;
    ids: Uint16Array;
    seaFlag: Uint8Array;
    ownerCode: Int32Array;
    stateCode: Int32Array;
    tagCode: Map<string, number>;
    borderMask: Uint8Array;
    tProv: number;
    tState: number;
    tCountry: number;
    tSelInner: number;
    tSelOuter: number;
  }

  interface Palettes {
    metadata: MapMetadata;
    theme: MapThemeData;
    base: Uint32Array;
    highlight: Uint32Array;
    hatch: Uint32Array;
    hatchFlag: Uint8Array;
    provinceBorder: Uint32Array;
    stateBorder: Uint32Array;
    countryBorder: Uint32Array;
  }

  let geo: GeoCache | null = null;
  let palettes: Palettes | null = null;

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

  const stateNameById = $derived.by(() => {
    const map = new Map<string, string>();
    for (const state of metadata.states) map.set(state.id, state.name || state.id);
    return map;
  });

  function countryLabel(tag: string): string {
    if (!tag) return "—";
    const country = countryByTag.get(tag);
    if (!country) return tag;
    const name = country.name || tag;
    return name === tag ? tag : `${name} (${tag})`;
  }

  function isLandNeighbor(ids: Uint16Array, seaFlag: Uint8Array, index: number): number {
    const other = ids[index];
    return other !== 0 && seaFlag[other] === 0 ? other : 0;
  }

  function differsProvince(
    ids: Uint16Array,
    seaFlag: Uint8Array,
    width: number,
    height: number,
    x: number,
    y: number,
    id: number,
    t: number,
  ): boolean {
    const index = y * width + x;
    if (x >= t) {
      const other = isLandNeighbor(ids, seaFlag, index - t);
      if (other !== 0 && other !== id) return true;
    }
    if (x + t < width) {
      const other = isLandNeighbor(ids, seaFlag, index + t);
      if (other !== 0 && other !== id) return true;
    }
    if (y >= t) {
      const other = isLandNeighbor(ids, seaFlag, index - t * width);
      if (other !== 0 && other !== id) return true;
    }
    if (y + t < height) {
      const other = isLandNeighbor(ids, seaFlag, index + t * width);
      if (other !== 0 && other !== id) return true;
    }
    return false;
  }

  function differsState(
    ids: Uint16Array,
    seaFlag: Uint8Array,
    stateCode: Int32Array,
    width: number,
    height: number,
    x: number,
    y: number,
    id: number,
    t: number,
  ): boolean {
    const index = y * width + x;
    const code = stateCode[id];
    if (x >= t) {
      const other = isLandNeighbor(ids, seaFlag, index - t);
      if (other !== 0 && stateCode[other] !== code) return true;
    }
    if (x + t < width) {
      const other = isLandNeighbor(ids, seaFlag, index + t);
      if (other !== 0 && stateCode[other] !== code) return true;
    }
    if (y >= t) {
      const other = isLandNeighbor(ids, seaFlag, index - t * width);
      if (other !== 0 && stateCode[other] !== code) return true;
    }
    if (y + t < height) {
      const other = isLandNeighbor(ids, seaFlag, index + t * width);
      if (other !== 0 && stateCode[other] !== code) return true;
    }
    return false;
  }

  function differsCountry(
    ids: Uint16Array,
    seaFlag: Uint8Array,
    ownerCode: Int32Array,
    width: number,
    height: number,
    x: number,
    y: number,
    id: number,
    t: number,
  ): boolean {
    const index = y * width + x;
    const code = ownerCode[id];
    if (x >= t) {
      const other = isLandNeighbor(ids, seaFlag, index - t);
      if (other !== 0 && ownerCode[other] !== code) return true;
    }
    if (x + t < width) {
      const other = isLandNeighbor(ids, seaFlag, index + t);
      if (other !== 0 && ownerCode[other] !== code) return true;
    }
    if (y >= t) {
      const other = isLandNeighbor(ids, seaFlag, index - t * width);
      if (other !== 0 && ownerCode[other] !== code) return true;
    }
    if (y + t < height) {
      const other = isLandNeighbor(ids, seaFlag, index + t * width);
      if (other !== 0 && ownerCode[other] !== code) return true;
    }
    return false;
  }

  function differsSelected(
    ids: Uint16Array,
    ownerCode: Int32Array,
    width: number,
    height: number,
    x: number,
    y: number,
    t: number,
    selectedCode: number,
  ): boolean {
    const index = y * width + x;
    if (x >= t && ownerCode[ids[index - t]] !== selectedCode) return true;
    if (x + t < width && ownerCode[ids[index + t]] !== selectedCode) return true;
    if (y >= t && ownerCode[ids[index - t * width]] !== selectedCode) return true;
    if (y + t < height && ownerCode[ids[index + t * width]] !== selectedCode) return true;
    return false;
  }

  function ensureGeo(meta: MapMetadata, ids: Uint16Array): GeoCache {
    const width = meta.width;
    const height = meta.height;
    const seaFlag = new Uint8Array(65536);
    const ownerCode = new Int32Array(65536);
    const stateCode = new Int32Array(65536);
    const tagCode = new Map<string, number>();
    const stateIndexById = new Map<string, number>();

    meta.countries.forEach((country, index) => {
      tagCode.set(country.tag, index + 1);
    });
    meta.states.forEach((state, index) => {
      const code = index + 1;
      stateIndexById.set(state.id, code);
      for (const provinceId of state.provinces) {
        if (provinceId > 0 && provinceId <= 65535) stateCode[provinceId] = code;
      }
    });
    for (const province of meta.provinces) {
      const id = province.id;
      if (id <= 0 || id > 65535) continue;
      if (province.sea) {
        seaFlag[id] = 1;
        ownerCode[id] = 0;
        stateCode[id] = 0;
        continue;
      }
      ownerCode[id] = province.owner ? (tagCode.get(province.owner) ?? 0) : 0;
      if (stateCode[id] === 0) {
        const stateCodeValue = province.state ? stateIndexById.get(province.state) : undefined;
        stateCode[id] = stateCodeValue ?? -id;
      }
    }

    const unit = Math.max(1, Math.round(width / 1400));
    const tProv = Math.max(1, unit);
    const tState = Math.max(1, Math.round(unit * 0.75));
    const tCountry = Math.max(1, unit);
    const tSelInner = Math.max(2, unit * 3);
    const tSelOuter = tSelInner + Math.max(1, unit);
    const borderMask = new Uint8Array(width * height);
    for (let y = 0; y < height; y++) {
      const row = y * width;
      for (let x = 0; x < width; x++) {
        const index = row + x;
        const id = ids[index];
        if (id === 0 || seaFlag[id] !== 0) continue;
        let mask = 0;
        if (differsProvince(ids, seaFlag, width, height, x, y, id, tProv)) mask |= 1;
        if (differsState(ids, seaFlag, stateCode, width, height, x, y, id, tState)) {
          mask |= 2;
        }
        if (differsCountry(ids, seaFlag, ownerCode, width, height, x, y, id, tCountry)) {
          mask |= 4;
        }
        borderMask[index] = mask;
      }
    }
    return {
      metadata: meta,
      ids,
      seaFlag,
      ownerCode,
      stateCode,
      tagCode,
      borderMask,
      tProv,
      tState,
      tCountry,
      tSelInner,
      tSelOuter,
    };
  }

  function buildPalettes(meta: MapMetadata, theme: MapThemeData): Palettes {
    const base = new Uint32Array(65536).fill(WATER32);
    const highlight = new Uint32Array(65536).fill(WATER32);
    const hatch = new Uint32Array(65536).fill(WATER32);
    const hatchFlag = new Uint8Array(65536);
    const provinceBorder = new Uint32Array(65536).fill(WATER32);
    const stateBorder = new Uint32Array(65536).fill(WATER32);
    const countryBorder = new Uint32Array(65536).fill(WATER32);
    const countries = new Map<string, MapCountry>();
    for (const country of meta.countries) countries.set(country.tag, country);

    for (const province of meta.provinces) {
      const id = province.id;
      if (id <= 0 || id > 65535 || province.sea) continue;
      let politicalColor: Rgb = UNOWNED;
      if (province.owner) {
        const country = countries.get(province.owner);
        if (country) politicalColor = country.color;
      }
      const color: Rgb =
        theme.provinceColors.get(id) ??
        (theme.countryColors.get(province.owner) as Rgb | undefined) ??
        politicalColor;
      base[id] = packColor(color);
      highlight[id] = packColor(highlightCountryColor(politicalColor));
      hatch[id] = packColor(blendColor(color, [255, 252, 240], 0.55));
      if (province.owner && theme.dependentTags.has(province.owner)) {
        hatchFlag[id] = 1;
      }
      provinceBorder[id] = packColor(blendColor(color, BORDER_DARK, 0.36));
      stateBorder[id] = packColor(blendColor(color, STATE_BORDER_DARK, 0.62));
      countryBorder[id] = packColor(blendColor(color, BORDER_DARK, 0.85));
    }
    return {
      metadata: meta,
      theme,
      base,
      highlight,
      hatch,
      hatchFlag,
      provinceBorder,
      stateBorder,
      countryBorder,
    };
  }

  function paintMap(
    meta: MapMetadata,
    ids: Uint16Array,
    selected: string,
    theme: MapThemeData,
  ): void {
    const width = meta.width;
    const height = meta.height;
    if (width <= 0 || height <= 0 || ids.length !== width * height) return;

    if (meta !== paintedMetadata) {
      paintedMetadata = meta;
      zoom = 1;
      panX = 0;
      panY = 0;
      tip = null;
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

    const cachedGeo =
      geo && geo.metadata === meta && geo.ids === ids ? geo : ensureGeo(meta, ids);
    geo = cachedGeo;
    if (
      !palettes ||
      palettes.metadata !== meta ||
      palettes.theme !== theme
    ) {
      palettes = buildPalettes(meta, theme);
    }
    const palette = palettes;
    const selectedCode = selected ? (cachedGeo.tagCode.get(selected) ?? 0) : 0;
    const isPolitical = theme.mode === "political";
    const showCountryBorders = theme.showCountryBorders;
    const unit = Math.max(1, Math.round(width / 1400));
    const dashPeriod = Math.max(6, unit * 12);
    const dashLength = Math.max(3, unit * 5);
    const hatchPeriod = Math.max(8, unit * 4);
    const hatchWidth = Math.max(3, unit);
    const out32 = new Uint32Array(imageData.data.buffer);
    const { seaFlag, ownerCode, borderMask, tSelInner, tSelOuter } = cachedGeo;
    const baseColors = palette.base;
    const highlightColors = palette.highlight;
    const hatchColors = palette.hatch;
    const hatchFlags = palette.hatchFlag;
    const provinceBorders = palette.provinceBorder;
    const stateBorders = palette.stateBorder;
    const countryBorders = palette.countryBorder;

    for (let y = 0; y < height; y++) {
      const row = y * width;
      for (let x = 0; x < width; x++) {
        const index = row + x;
        const id = ids[index];
        if (id === 0 || seaFlag[id] !== 0) {
          out32[index] = WATER32;
          continue;
        }
        let color = baseColors[id];
        if (hatchFlags[id] !== 0 && (x + y) % hatchPeriod < hatchWidth) {
          color = hatchColors[id];
        }
        if (selectedCode !== 0 && ownerCode[id] === selectedCode) {
          if (isPolitical) color = highlightColors[id];
          if (
            differsSelected(
              ids,
              ownerCode,
              width,
              height,
              x,
              y,
              tSelInner,
              selectedCode,
            )
          ) {
            color = SELECTION_OUTLINE32;
          } else if (
            differsSelected(
              ids,
              ownerCode,
              width,
              height,
              x,
              y,
              tSelOuter,
              selectedCode,
            )
          ) {
            color = SELECTION_OUTLINE_DARK32;
          }
        } else {
          const mask = borderMask[index];
          if (showCountryBorders) {
            if ((mask & 4) !== 0) color = countryBorders[id];
            else if ((mask & 2) !== 0) color = stateBorders[id];
            else if ((mask & 1) !== 0 && (x + y) % dashPeriod < dashLength) {
              color = provinceBorders[id];
            }
          } else if ((mask & 2) !== 0) {
            color = stateBorders[id];
          } else if ((mask & 1) !== 0 && (x + y) % dashPeriod < dashLength) {
            color = provinceBorders[id];
          }
        }
        out32[index] = color;
      }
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
    ctx.imageSmoothingEnabled = zoom < 6;
    if (ctx.imageSmoothingEnabled) ctx.imageSmoothingQuality = "high";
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
    const hitProvince = hit.id ? provinceById.get(hit.id) : undefined;
    const rows =
      hitProvince && !hitProvince.sea ? theme.provinceRows(hitProvince) : [];
    const tipWidth = 270;
    const tipHeight = 156 + rows.length * 22;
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
        state: "",
        population: "",
        water: true,
        sea: false,
        rows: [],
      };
      return;
    }
    const province = hitProvince;
    if (!province) {
      tip = {
        left,
        top,
        title: t("map.unknownProvince", { id: hit.id }),
        flagTag: "",
        owner: "—",
        controller: "—",
        state: "—",
        population: "0",
        water: false,
        sea: false,
        rows: [],
      };
      return;
    }
    if (province.sea) {
      tip = {
        left,
        top,
        title: province.name || t("map.tooltipWaterTitle"),
        flagTag: "",
        owner: "",
        controller: "",
        state: "",
        population: "",
        water: true,
        sea: true,
        rows: [],
      };
      return;
    }
    const stateName = province.state
      ? (stateNameById.get(province.state) ?? province.state)
      : t("map.noState");
    tip = {
      left,
      top,
      title: province.name || t("map.unknownProvince", { id: hit.id }),
      flagTag: province.owner || province.controller || "",
      owner: province.owner ? countryLabel(province.owner) : t("map.unowned"),
      controller: province.controller ? countryLabel(province.controller) : "—",
      state: stateName,
      population: formatNumber(province.population),
      water: false,
      sea: false,
      rows,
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
    if (!province || province.sea) return;
    const tag = province.owner || province.controller;
    if (tag) onOpenCountry?.(tag);
  }

  /** Full-resolution PNG of the active map view (including the selection outline). */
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
    const activeTheme = theme;
    untrack(() => paintMap(meta, ids, selected, activeTheme));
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
          <div class="muted">
            {tip.sea ? t("map.tooltipSeaBody") : t("map.tooltipWaterBody")}
          </div>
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
          <div><span class="muted">{t("map.state")}:</span> {tip.state}</div>
          <div><span class="muted">{t("map.population")}:</span> {tip.population}</div>
          {#if tip.rows.length > 0}
            <div class="tip-rows">
              {#each tip.rows as row, index (index)}
                <div>
                  <span class="muted">{row.label}:</span>
                  {row.value}
                </div>
              {/each}
            </div>
          {/if}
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
    max-width: 270px;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.35);
  }
  .tip-head {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    margin-bottom: 0.25rem;
  }
  .tip-rows {
    margin-top: 0.25rem;
    padding-top: 0.25rem;
    border-top: 1px solid var(--border);
  }
  .tooltip strong {
    display: block;
  }
</style>

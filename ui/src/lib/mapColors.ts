/** Shared colours and deterministic colour helpers for the world map. */
export type Rgb = [number, number, number];

export const WATER: Rgb = [47, 111, 159];
export const UNOWNED: Rgb = [92, 96, 104];
export const SELECTED_TINT: Rgb = [201, 162, 39];
export const SELECTED_MIX = 0.32;
export const SELECTION_OUTLINE: Rgb = [255, 216, 74];
export const SELECTION_OUTLINE_DARK: Rgb = [26, 24, 20];

export function blendColor(color: Rgb, tint: Rgb, amount: number): Rgb {
  return [
    Math.round(color[0] + (tint[0] - color[0]) * amount),
    Math.round(color[1] + (tint[1] - color[1]) * amount),
    Math.round(color[2] + (tint[2] - color[2]) * amount),
  ];
}

export function highlightCountryColor(color: Rgb): Rgb {
  return blendColor(color, SELECTED_TINT, SELECTED_MIX);
}

export function cssRgb(color: Rgb): string {
  return `rgb(${color[0]}, ${color[1]}, ${color[2]})`;
}

function fnv1a(input: string): number {
  let hash = 0x811c9dc5;
  for (let index = 0; index < input.length; index++) {
    hash ^= input.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193);
  }
  return hash >>> 0;
}

function hslToRgb(hue: number, saturation: number, lightness: number): Rgb {
  const chroma = (1 - Math.abs(2 * lightness - 1)) * saturation;
  const sector = (hue % 360) / 60;
  const x = chroma * (1 - Math.abs((sector % 2) - 1));
  let r1 = 0;
  let g1 = 0;
  let b1 = 0;
  if (sector < 1) {
    r1 = chroma;
    g1 = x;
  } else if (sector < 2) {
    r1 = x;
    g1 = chroma;
  } else if (sector < 3) {
    g1 = chroma;
    b1 = x;
  } else if (sector < 4) {
    g1 = x;
    b1 = chroma;
  } else if (sector < 5) {
    r1 = x;
    b1 = chroma;
  } else {
    r1 = chroma;
    b1 = x;
  }
  const m = lightness - chroma / 2;
  return [
    Math.round(Math.min(1, Math.max(0, r1 + m)) * 255),
    Math.round(Math.min(1, Math.max(0, g1 + m)) * 255),
    Math.round(Math.min(1, Math.max(0, b1 + m)) * 255),
  ];
}

/** Stable colour derived from a key, avoiding the water hue band. */
export function hashColor(key: string): Rgb {
  const hash = fnv1a(key);
  let hue = hash % 360;
  if (hue >= 190 && hue <= 230) hue = (hue + 80) % 360;
  const saturation = 0.5 + ((hash >>> 9) % 17) / 100;
  const lightness = 0.43 + ((hash >>> 17) % 15) / 100;
  return hslToRgb(hue, saturation, lightness);
}

export function provinceColor(id: number, name: string): Rgb {
  return hashColor(`province:${id}:${name}`);
}

export function stateColor(id: string, name: string): Rgb {
  return hashColor(`state:${id}:${name}`);
}

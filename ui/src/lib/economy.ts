import type { EconomyProduct } from "./types";

/** Compact Spanish number with K/M/B suffixes (matching the Java analyzer). */
export function formatCompact(n: number, digits?: number): string {
  if (!Number.isFinite(n)) return "-";
  const abs = Math.abs(n);
  const units: Array<[number, string]> = [
    [1e9, "B"],
    [1e6, "M"],
    [1e3, "K"],
  ];
  for (const [div, suffix] of units) {
    if (abs >= div) {
      const scaled = n / div;
      const d = digits ?? (Math.abs(scaled) < 100 ? 2 : 1);
      return `${scaled.toLocaleString("es-ES", { maximumFractionDigits: d })} ${suffix}`;
    }
  }
  const d = digits ?? (abs > 0 && abs < 10 ? 2 : abs < 100 ? 1 : 0);
  return n.toLocaleString("es-ES", { maximumFractionDigits: d });
}

export function formatMoney(n: number): string {
  if (!Number.isFinite(n)) return "-";
  return `${formatCompact(n)} £`;
}

export function formatPerCapita(n: number): string {
  if (!Number.isFinite(n)) return "-";
  return `${n.toLocaleString("es-ES", { minimumFractionDigits: 2, maximumFractionDigits: 2 })} £`;
}

export function formatPercent(n: number, digits = 1): string {
  if (!Number.isFinite(n)) return "-";
  return `${n.toLocaleString("es-ES", { maximumFractionDigits: digits })} %`;
}

export function formatPrice(n: number): string {
  if (!Number.isFinite(n)) return "-";
  return `${n.toLocaleString("es-ES", { minimumFractionDigits: 2, maximumFractionDigits: 2 })} £`;
}

export function categoryLabel(category: string): string {
  switch (category) {
    case "military_goods":
      return "Militares";
    case "raw_material_goods":
      return "Materias primas";
    case "industrial_goods":
      return "Industriales";
    case "consumer_goods":
      return "Consumo";
    default:
      return "Otros";
  }
}

export function productColor(product: Pick<EconomyProduct, "color">): string {
  const [r, g, b] = product.color;
  return `rgb(${r}, ${g}, ${b})`;
}

export function trendLabel(trend: EconomyProduct["trend"]): string {
  if (trend === "UP") return "▲ Sube";
  if (trend === "DOWN") return "▼ Baja";
  return "— Estable";
}

/** Truncates a label for chart axes. */
export function shortLabel(text: string, max = 12): string {
  if (text.length <= max) return text;
  return text.slice(0, max - 1).trimEnd() + "…";
}

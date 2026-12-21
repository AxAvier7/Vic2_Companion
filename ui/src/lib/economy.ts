import type { EconomyProduct } from "./types";
import { localeTag, t } from "./i18n.svelte";

function moneyText(value: string): string {
  if (value.startsWith("-")) {
    return `-${t("format.money", { value: value.slice(1) })}`;
  }
  return t("format.money", { value });
}

/** Compact number with K/M/B suffixes (matching the Java analyzer). */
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
      return `${scaled.toLocaleString(localeTag(), { maximumFractionDigits: d })} ${suffix}`;
    }
  }
  const d = digits ?? (abs > 0 && abs < 10 ? 2 : abs < 100 ? 1 : 0);
  return n.toLocaleString(localeTag(), { maximumFractionDigits: d });
}

export function formatMoney(n: number): string {
  if (!Number.isFinite(n)) return "-";
  return moneyText(formatCompact(n));
}

export function formatPerCapita(n: number): string {
  if (!Number.isFinite(n)) return "-";
  return moneyText(
    n.toLocaleString(localeTag(), { minimumFractionDigits: 2, maximumFractionDigits: 2 }),
  );
}

export function formatPercent(n: number, digits = 1): string {
  if (!Number.isFinite(n)) return "-";
  return t("format.percent", {
    value: n.toLocaleString(localeTag(), { maximumFractionDigits: digits }),
  });
}

export function formatPrice(n: number): string {
  if (!Number.isFinite(n)) return "-";
  return moneyText(
    n.toLocaleString(localeTag(), { minimumFractionDigits: 2, maximumFractionDigits: 2 }),
  );
}

export function categoryLabel(category: string): string {
  switch (category) {
    case "military_goods":
      return t("economy.cat.military");
    case "raw_material_goods":
      return t("economy.cat.rawMaterial");
    case "industrial_goods":
      return t("economy.cat.industrial");
    case "consumer_goods":
      return t("economy.cat.consumer");
    default:
      return t("economy.cat.other");
  }
}

export function productColor(product: Pick<EconomyProduct, "color">): string {
  const [r, g, b] = product.color;
  return `rgb(${r}, ${g}, ${b})`;
}

export function trendLabel(trend: EconomyProduct["trend"]): string {
  if (trend === "UP") return t("economy.trend.up");
  if (trend === "DOWN") return t("economy.trend.down");
  return t("economy.trend.stable");
}

/** Truncates a label for chart axes. */
export function shortLabel(text: string, max = 12): string {
  if (text.length <= max) return text;
  return text.slice(0, max - 1).trimEnd() + "…";
}

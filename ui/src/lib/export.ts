import { invoke, isTauri } from "./brief";
import { localeTag } from "./i18n.svelte";
import type { ExportResult } from "./types";

/** Opens the native save dialog and returns the chosen path, or null. */
export async function pickExportPath(
  defaultName: string,
  ext: string,
  filterName: string,
): Promise<string | null> {
  if (!isTauri()) return null;
  try {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const picked = await save({
      defaultPath: defaultName,
      filters: [{ name: filterName, extensions: [ext] }],
    });
    return typeof picked === "string" && picked.trim() ? picked : null;
  } catch {
    return null;
  }
}

export function exportFileName(prefix: string, gameDate: string, ext: string): string {
  const date = (gameDate || "save")
    .replace(/[^0-9A-Za-z]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return `${prefix}-${date || "save"}.${ext}`;
}

export async function exportAnalysis(kind: string, outputPath: string): Promise<ExportResult> {
  return invoke<ExportResult>("export_analysis_file", { kind, outputPath });
}

export async function exportSnapshot(id: string, outputPath: string): Promise<ExportResult> {
  return invoke<ExportResult>("export_snapshot_file", {
    id,
    kind: "snapshot-json",
    outputPath,
  });
}

export async function exportComparison(
  fromId: string,
  toId: string,
  kind: string,
  outputPath: string,
): Promise<ExportResult> {
  return invoke<ExportResult>("export_comparison_file", {
    fromId,
    toId,
    kind,
    outputPath,
  });
}

export async function exportCompareFile(
  snapshotA: string,
  snapshotB: string,
  tagA: string | null,
  tagB: string | null,
  kind: string,
  outputPath: string,
): Promise<ExportResult> {
  return invoke<ExportResult>("export_compare_file", {
    snapshotA,
    snapshotB,
    tagA: tagA || null,
    tagB: tagB || null,
    kind,
    outputPath,
  });
}

export async function exportEvolutionFile(
  kind: string,
  tag: string | null,
  outputPath: string,
): Promise<ExportResult> {
  return invoke<ExportResult>("export_evolution_file", {
    kind,
    tag: tag || null,
    outputPath,
  });
}

export async function savePngDataUrl(dataUrl: string, outputPath: string): Promise<ExportResult> {
  return invoke<ExportResult>("save_png_file", { outputPath, dataUrl });
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "-";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024)
    return `${(bytes / 1024).toLocaleString(localeTag(), { maximumFractionDigits: 1 })} KB`;
  return `${(bytes / (1024 * 1024)).toLocaleString(localeTag(), { maximumFractionDigits: 2 })} MB`;
}

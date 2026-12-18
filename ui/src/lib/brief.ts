import type { SaveSummary, War } from "./types";

/** True when running inside the Tauri shell (backend available). */
export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke: tauriInvoke } = await import("@tauri-apps/api/core");
  return tauriInvoke<T>(cmd, args);
}

export function flagUrl(tag: string): string {
  return `/flags/${tag}.png`;
}

export function sideLabel(side: "attacker" | "defender"): string {
  return side === "attacker" ? "Atacante" : "Defensor";
}

export function warSummary(w: War): string {
  return `${w.original_attacker || "?"} vs ${w.original_defender || "?"}`;
}

export type { SaveSummary };

import type { SaveSummary } from "./types";
import { settings } from "./settings.svelte";

/** True when running inside the Tauri shell (backend available). */
export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke: tauriInvoke } = await import("@tauri-apps/api/core");
  return tauriInvoke<T>(cmd, { ...(args ?? {}), locale: settings.language });
}

export function flagUrl(tag: string): string {
  return `/flags/${tag}.png`;
}

export type { SaveSummary };

import type { GameConfig } from "./types";

const KEY = "vic2-companion.config.v1";

function readConfig(): GameConfig {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return { gameDir: "", modPaths: [] };
    const parsed = JSON.parse(raw) as Partial<GameConfig>;
    return {
      gameDir: typeof parsed.gameDir === "string" ? parsed.gameDir : "",
      modPaths: Array.isArray(parsed.modPaths)
        ? parsed.modPaths.filter((p): p is string => typeof p === "string")
        : [],
    };
  } catch {
    return { gameDir: "", modPaths: [] };
  }
}

export const settings = $state<GameConfig>(readConfig());

export function persistSettings() {
  try {
    localStorage.setItem(
      KEY,
      JSON.stringify({ gameDir: settings.gameDir, modPaths: settings.modPaths }),
    );
  } catch {
    // Private mode or quota errors are not critical.
  }
}

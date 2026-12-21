import type { GameConfig } from "./types";

const KEY = "vic2-companion.config.v1";

export type Locale = "es" | "en";

export interface AppSettings extends GameConfig {
  language: Locale;
  historyEnabled: boolean;
  watchFolder: string;
  watchIntervalMs: number;
  watchAutoStart: boolean;
  autoLoadOnChange: boolean;
}

function readConfig(): AppSettings {
  const defaults: AppSettings = {
    gameDir: "",
    modPaths: [],
    language: "es",
    historyEnabled: true,
    watchFolder: "",
    watchIntervalMs: 2000,
    watchAutoStart: false,
    autoLoadOnChange: true,
  };
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return defaults;
    const parsed = JSON.parse(raw) as Partial<AppSettings>;
    const interval = Number(parsed.watchIntervalMs);
    return {
      gameDir: typeof parsed.gameDir === "string" ? parsed.gameDir : "",
      modPaths: Array.isArray(parsed.modPaths)
        ? parsed.modPaths.filter((p): p is string => typeof p === "string")
        : [],
      language:
        parsed.language === "es" || parsed.language === "en" ? parsed.language : defaults.language,
      historyEnabled:
        typeof parsed.historyEnabled === "boolean" ? parsed.historyEnabled : defaults.historyEnabled,
      watchFolder: typeof parsed.watchFolder === "string" ? parsed.watchFolder : "",
      watchIntervalMs: [1000, 2000, 5000].includes(interval) ? interval : defaults.watchIntervalMs,
      watchAutoStart:
        typeof parsed.watchAutoStart === "boolean"
          ? parsed.watchAutoStart
          : defaults.watchAutoStart,
      autoLoadOnChange:
        typeof parsed.autoLoadOnChange === "boolean"
          ? parsed.autoLoadOnChange
          : defaults.autoLoadOnChange,
    };
  } catch {
    return defaults;
  }
}

export const settings = $state<AppSettings>(readConfig());

export function persistSettings() {
  try {
    localStorage.setItem(
      KEY,
      JSON.stringify({
        gameDir: settings.gameDir,
        modPaths: settings.modPaths,
        language: settings.language,
        historyEnabled: settings.historyEnabled,
        watchFolder: settings.watchFolder,
        watchIntervalMs: settings.watchIntervalMs,
        watchAutoStart: settings.watchAutoStart,
        autoLoadOnChange: settings.autoLoadOnChange,
      }),
    );
  } catch {
    // Private mode or quota errors are not critical.
  }
}

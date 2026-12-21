import { invoke, isTauri } from "./brief";
import { t } from "./i18n.svelte";
import type { WatchEvent, WatchStatus } from "./types";

const IDLE: WatchStatus = {
  running: false,
  folder: "",
  intervalMs: 2000,
  lastEvent: null,
};

/** Shared watcher state so Ajustes and App stay in sync. */
export const watcher = $state<{ status: WatchStatus; busy: boolean; error: string }>({
  status: { ...IDLE },
  busy: false,
  error: "",
});

export async function refreshWatcher(): Promise<void> {
  if (!isTauri()) return;
  try {
    watcher.status = await invoke<WatchStatus>("watch_status");
    watcher.error = "";
  } catch (e) {
    watcher.error = String(e);
  }
}

export async function startWatcher(folder: string, intervalMs = 2000): Promise<boolean> {
  if (!isTauri()) {
    watcher.error = t("settings.history.desktopOnly");
    return false;
  }
  watcher.busy = true;
  watcher.error = "";
  try {
    watcher.status = await invoke<WatchStatus>("start_save_watch", {
      folder,
      intervalMs,
    });
    return true;
  } catch (e) {
    watcher.error = String(e);
    return false;
  } finally {
    watcher.busy = false;
  }
}

export async function stopWatcher(): Promise<void> {
  if (!isTauri()) return;
  watcher.busy = true;
  watcher.error = "";
  try {
    watcher.status = await invoke<WatchStatus>("stop_save_watch");
  } catch (e) {
    watcher.error = String(e);
  } finally {
    watcher.busy = false;
  }
}

export function noteWatcherEvent(event: WatchEvent) {
  watcher.status = { ...watcher.status, lastEvent: event };
}

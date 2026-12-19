import { invoke, isTauri } from "./brief";

/** tag -> data URL from the backend, or null when the backend has no flag. */
const cache = new Map<string, string | null>();
const pending = new Map<string, Promise<void>>();

// Bumped whenever a flag URL arrives so templates re-evaluate `flagSrc`.
let version = $state(0);
// Bumped only when the active mod set/save changes; mounted `<Flag>`
// components read this so they fetch again even when their tag is unchanged.
let epoch = $state(0);

function normalizeTag(tag: string): string {
  return tag.trim().toUpperCase();
}

/** Clears cached mod flags. Call after loading a save with new mods. */
export function resetFlagCache() {
  cache.clear();
  pending.clear();
  epoch++;
  version++;
}

/** Reactive reset token for components that need to refetch their tag. */
export function flagEpoch(): number {
  return epoch;
}

/**
 * Asks the backend for the mod/game flag of a tag (as a data URL). Results
 * (including "not found") are cached; when nothing is found the bundled
 * `/flags/TAG.png` is used.
 */
export async function loadFlag(tag: string): Promise<void> {
  const key = normalizeTag(tag);
  if (!key || !isTauri() || cache.has(key) || pending.has(key)) return;
  const requestEpoch = epoch;
  let request!: Promise<void>;
  request = (async () => {
    try {
      const url = await invoke<string | null>("get_flag", { tag: key });
      // Ignore responses from before a reset: they belong to another save/mod.
      if (requestEpoch !== epoch) return;
      cache.set(key, url ?? null);
      if (url) version++;
    } catch {
      if (requestEpoch === epoch) cache.set(key, null);
    } finally {
      if (pending.get(key) === request) pending.delete(key);
    }
  })();
  pending.set(key, request);
  await request;
}

/** Synchronous source for `<img src>`: mod flag if loaded, else bundled PNG. */
export function flagSrc(tag: string): string {
  // Read the reactive version so Svelte re-renders once flags are fetched.
  void version;
  const key = normalizeTag(tag);
  if (!key) return "";
  return cache.get(key) ?? `/flags/${key}.png`;
}

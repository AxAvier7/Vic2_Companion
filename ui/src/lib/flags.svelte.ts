import { invoke, isTauri } from "./brief";

const cache = new Map<string, string>();
const pending = new Map<string, Promise<void>>();

// Bumped whenever a new flag arrives so templates re-evaluate `flagSrc`.
let version = $state(0);

/** Clears cached mod flags. Call before/after loading a save with new mods. */
export function resetFlagCache() {
  cache.clear();
  pending.clear();
  version++;
}

/**
 * Asks the backend for the mod/game flag of a tag (as a data URL). Results
 * are cached; when nothing is found the bundled `/flags/TAG.png` is used.
 */
export async function loadFlag(tag: string): Promise<void> {
  if (!tag || !isTauri() || cache.has(tag) || pending.has("tag:" + tag)) return;
  const request = invoke<string | null>("get_flag", { tag })
    .then((url) => {
      if (url) cache.set(tag, url);
    })
    .catch(() => {})
    .finally(() => {
      pending.delete("tag:" + tag);
      version++;
    });
  pending.set("tag:" + tag, request);
  await request;
}

/** Synchronous source for `<img src>`: mod flag if loaded, else bundled PNG. */
export function flagSrc(tag: string): string {
  // Read the reactive version so Svelte re-renders once flags are fetched.
  void version;
  return cache.get(tag) ?? `/flags/${tag}.png`;
}

import { invoke, isTauri } from "./brief";

/** product name -> data URL from the backend, or null when no icon exists. */
const cache = new Map<string, string | null>();
const pending = new Map<string, Promise<void>>();

// Bumped whenever an icon URL arrives so templates re-evaluate `productIconSrc`.
let version = $state(0);
// Bumped when the save/mod set changes; mounted `<ProductIcon>` components
// read this so they fetch again even when their product name is unchanged.
let epoch = $state(0);

function normalizeName(name: string): string {
  return name.trim().toLowerCase();
}

/** Clears cached mod icons. Call after loading a save with new mods. */
export function resetProductIconCache() {
  cache.clear();
  pending.clear();
  epoch++;
  version++;
}

/** Reactive reset token for components that need to refetch their product. */
export function productIconEpoch(): number {
  return epoch;
}

/**
 * Asks the backend for the icon of a product (as a data URL) extracted from
 * the active mods/game sprite sheet. Results (including "not found") are
 * cached; without an icon the UI keeps the coloured swatch fallback.
 */
export async function loadProductIcon(name: string): Promise<void> {
  const key = normalizeName(name);
  if (!key || !isTauri() || cache.has(key) || pending.has(key)) return;
  const requestEpoch = epoch;
  let request!: Promise<void>;
  request = (async () => {
    try {
      const url = await invoke<string | null>("get_product_icon", { name: key });
      // Ignore responses from before a reset: they belong to another mod set.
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

/** Synchronous source for `<img src>`: backend icon if loaded, else empty. */
export function productIconSrc(name: string): string {
  // Read the reactive version so Svelte re-renders once icons are fetched.
  void version;
  const key = normalizeName(name);
  if (!key) return "";
  return cache.get(key) ?? "";
}

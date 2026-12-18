<script lang="ts">
  import { onMount } from "svelte";
  import type { GameConfig, WarContext } from "./lib/types";
  import { invoke, isTauri } from "./lib/brief";
  import { resetFlagCache } from "./lib/flags.svelte";
  import { persistSettings, settings } from "./lib/settings.svelte";
  import Flag from "./components/Flag.svelte";
  import OverviewTab from "./components/OverviewTab.svelte";
  import SettingsTab from "./components/SettingsTab.svelte";
  import WarsTab from "./components/WarsTab.svelte";

  type Tab = "overview" | "wars" | "economy" | "settings";

  const LAST_SAVE_KEY = "vic2-companion.lastSave";

  let tab: Tab = $state("overview");
  let savePath = $state("");
  let loading = $state(false);
  let error = $state("");
  let info = $state("");
  let context: WarContext | null = $state(null);
  let elapsedMs = $state(0);
  let version = $state("");

  // Persist settings and the last used save path.
  $effect(() => {
    // Read the reactive fields so the effect reruns on any change.
    void settings.gameDir;
    void settings.modPaths;
    persistSettings();
  });

  onMount(() => {
    try {
      savePath = localStorage.getItem(LAST_SAVE_KEY) ?? "";
    } catch {
      // ignore storage errors
    }
    if (isTauri()) {
      invoke<string>("app_version")
        .then((v) => (version = v))
        .catch(() => {});
    }
  });

  function currentConfig(): GameConfig {
    return {
      gameDir: settings.gameDir.trim(),
      modPaths: settings.modPaths.map((p) => p.trim()).filter(Boolean),
    };
  }

  async function loadSave() {
    error = "";
    info = "";
    const path = savePath.trim();
    if (!path) {
      error = "Introduce la ruta de un archivo .v2";
      return;
    }
    loading = true;
    try {
      if (!isTauri()) {
        error =
          "Backend Tauri no disponible: ejecuta la app con `npm run tauri dev` o abre el ejecutable.";
        return;
      }
      const started = performance.now();
      resetFlagCache();
      const loaded = await invoke<WarContext>("load_save", {
        path,
        config: currentConfig(),
      });
      context = loaded;
      elapsedMs = performance.now() - started;
      try {
        localStorage.setItem(LAST_SAVE_KEY, path);
      } catch {
        // ignore storage errors
      }
      const modLabel =
        loaded.mods.length > 0 ? ` · mods: ${loaded.mods.join(", ")}` : "";
      info = `Cargado: ${loaded.wars.length} guerras · ${
        Object.keys(loaded.countries).length
      } países en ${Math.round(elapsedMs)} ms${modLabel}`;
    } catch (e) {
      error = String(e);
      context = null;
    } finally {
      loading = false;
    }
  }

  function pickFile() {
    if (!isTauri()) return;
    import("@tauri-apps/plugin-dialog")
      .then(({ open }) =>
        open({ multiple: false, filters: [{ name: "Victoria II Save", extensions: ["v2"] }] }),
      )
      .then((p) => {
        if (typeof p === "string") {
          savePath = p;
          void loadSave();
        }
      })
      .catch(() => {});
  }
</script>

<main>
  <header>
    <div class="brand">
      <span class="brand-mark">V2</span>
      <div>
        <h1>Victoria II Companion {#if version}<small class="muted">v{version}</small>{/if}</h1>
        <p class="muted">Guerras + economía en un solo lugar</p>
      </div>
    </div>
    <div class="loader">
      <input
        type="search"
        bind:value={savePath}
        placeholder="Ruta al savegame (.v2)"
        onkeydown={(e) => {
          if (e.key === "Enter") void loadSave();
        }}
      />
      <button onclick={pickFile} title="Elegir archivo">…</button>
      <button class="primary" onclick={loadSave} disabled={loading}>
        {loading ? "Leyendo…" : "Leer save"}
      </button>
    </div>
  </header>

  {#if error}
    <div class="banner error">{error}</div>
  {/if}
  {#if info}
    <div class="banner">{info}</div>
  {/if}

  <nav>
    <button class:active={tab === "overview"} onclick={() => (tab = "overview")}>Resumen</button>
    <button class:active={tab === "wars"} onclick={() => (tab = "wars")}>Guerras</button>
    <button class:active={tab === "economy"} onclick={() => (tab = "economy")}>Economía</button>
    <button class:active={tab === "settings"} onclick={() => (tab = "settings")}>Ajustes</button>
    {#if context}
      <span class="context-hint muted">
        <Flag tag={context.metadata.player} />
        {context.metadata.date}
      </span>
    {/if}
  </nav>

  <section class="content">
    {#if tab === "overview"}
      {#if context}
        <OverviewTab {context} onOpenWars={() => (tab = "wars")} />
      {:else}
        <div class="empty">
          <h2>Sin savegame cargado</h2>
          <p class="muted">
            Selecciona un archivo de Victoria II (.v2) y pulsa «Leer save». Si juegas con un mod,
            configura su carpeta en «Ajustes» para ver nombres y banderas correctos.
          </p>
        </div>
      {/if}
    {:else if tab === "wars"}
      {#if context}
        <WarsTab {context} />
      {:else}
        <div class="empty">
          <h2>Guerras</h2>
          <p class="muted">Carga un savegame para ver sus guerras, batallas y objetivos.</p>
        </div>
      {/if}
    {:else if tab === "economy"}
      <div class="empty">
        <h2>Economía</h2>
        <p class="muted">
          Módulo en construcción (Fase 2): mercado mundial, países, productos, PIB y gráficas.
        </p>
      </div>
    {:else}
      <SettingsTab {context} />
    {/if}
  </section>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 0.9rem 1.1rem 0;
    gap: 0.7rem;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 0.7rem;
  }
  .brand-mark {
    display: grid;
    place-items: center;
    width: 2.4rem;
    height: 2.4rem;
    border-radius: 8px;
    background: var(--accent);
    color: #1a1600;
    font-weight: 800;
  }
  h1 {
    font-size: 1.15rem;
    margin: 0;
  }
  h1 small {
    font-size: 0.68rem;
    font-weight: 400;
    margin-left: 0.25rem;
  }
  h2 {
    margin: 0 0 0.4rem;
    font-size: 1.1rem;
  }
  .brand p {
    margin: 0;
    font-size: 0.78rem;
  }
  .loader {
    display: flex;
    gap: 0.4rem;
    flex: 1;
    justify-content: flex-end;
    min-width: 320px;
  }
  .loader input {
    flex: 1;
    max-width: 520px;
  }
  .banner {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.45rem 0.7rem;
    font-size: 0.85rem;
  }
  .banner.error {
    border-color: var(--danger);
    color: #ffb4a8;
  }
  nav {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    border-bottom: 1px solid var(--border);
  }
  nav button {
    border: none;
    background: transparent;
    border-bottom: 2px solid transparent;
    border-radius: 0;
    padding: 0.5rem 0.9rem;
    color: var(--muted);
  }
  nav button.active {
    color: var(--text);
    border-bottom-color: var(--accent);
  }
  .context-hint {
    margin-left: auto;
    font-size: 0.78rem;
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding-bottom: 1rem;
  }
  .empty {
    display: grid;
    place-content: center;
    text-align: center;
    height: 60%;
    gap: 0.3rem;
    padding: 0 1rem;
  }
</style>

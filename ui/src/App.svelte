<script lang="ts">
  import { onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import type {
    EconomyContext,
    GameConfig,
    RecordOutcome,
    WarContext,
    WatchEvent,
  } from "./lib/types";
  import { invoke, isTauri } from "./lib/brief";
  import { resetFlagCache } from "./lib/flags.svelte";
  import { t } from "./lib/i18n.svelte";
  import { persistViewPrefs, prefs } from "./lib/prefs.svelte";
  import { resetProductIconCache } from "./lib/productIcons.svelte";
  import { persistSettings, settings } from "./lib/settings.svelte";
  import { noteWatcherEvent, refreshWatcher, startWatcher } from "./lib/watcher.svelte";
  import CompareTab from "./components/CompareTab.svelte";
  import CountryTab from "./components/CountryTab.svelte";
  import EconomyTab from "./components/EconomyTab.svelte";
  import EvolutionTab from "./components/EvolutionTab.svelte";
  import Flag from "./components/Flag.svelte";
  import HistoryTab from "./components/HistoryTab.svelte";
  import MapTab from "./components/MapTab.svelte";
  import OverviewTab from "./components/OverviewTab.svelte";
  import SettingsTab from "./components/SettingsTab.svelte";
  import WarsTab from "./components/WarsTab.svelte";

  type Tab =
    | "overview"
    | "country"
    | "wars"
    | "economy"
    | "map"
    | "history"
    | "compare"
    | "evolution"
    | "settings";

  const MAX_TAB_HISTORY = 50;
  const LAST_SAVE_KEY = "vic2-companion.lastSave";

  let tab: Tab = $state(prefs.app.tab);
  let evolutionVisited = $state(false);
  let compareVisited = $state(false);
  let mapVisited = $state(false);
  let tabHistory: Tab[] = [];
  let countryTag = $state("");
  let evolutionJump = $state(0);
  let compareJump = $state(0);

  $effect(() => {
    if (tab === "evolution") evolutionVisited = true;
    if (tab === "compare") compareVisited = true;
    if (tab === "map") mapVisited = true;
  });

  $effect(() => {
    prefs.app.tab = tab;
    persistViewPrefs();
  });

  function selectTab(next: Tab) {
    if (next === tab) return;
    tabHistory.push(tab);
    if (tabHistory.length > MAX_TAB_HISTORY) tabHistory.shift();
    tab = next;
  }

  function openCountry(nextTag: string) {
    if (nextTag) countryTag = nextTag;
    selectTab("country");
  }

  function openEconomy(nextTag: string) {
    if (nextTag) countryTag = nextTag;
    selectTab("economy");
  }

  function openHistory(nextTag: string) {
    if (nextTag) countryTag = nextTag;
    selectTab("history");
  }

  function openEvolution(nextTag: string) {
    if (nextTag) countryTag = nextTag;
    evolutionJump += 1;
    selectTab("evolution");
  }

  function openCompare(nextTag: string) {
    if (nextTag) countryTag = nextTag;
    compareJump += 1;
    selectTab("compare");
  }

  function isEditableTarget(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    const tag = target.tagName.toLowerCase();
    return (
      tag === "input" ||
      tag === "textarea" ||
      tag === "select" ||
      target.isContentEditable
    );
  }

  function goBackTab(): boolean {
    const previous = tabHistory.pop();
    if (previous) {
      tab = previous;
      return true;
    }
    if (tab !== "overview") {
      tab = "overview";
      return true;
    }
    return false;
  }

  function onWindowKeydown(event: KeyboardEvent) {
    if (event.defaultPrevented) return;
    if (event.key !== "Escape" && event.key !== "Backspace") return;
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    // Let text fields handle Backspace/Escape normally; only navigate when no
    // editable control has focus.
    if (isEditableTarget(event.target)) return;
    if (goBackTab()) event.preventDefault();
  }

  let savePath = $state("");
  let loading = $state(false);
  let error = $state("");
  let info = $state("");
  let context: WarContext | null = $state(null);
  let elapsedMs = $state(0);
  let version = $state("");

  // Economy analysis is independent from the war report and loads in the
  // background so the UI stays usable while the save is scanned.
  let economy: EconomyContext | null = $state(null);
  let economyLoading = $state(false);
  let economyError = $state("");
  let economyElapsedMs = $state(0);
  let economyRequest = 0;
  let saveRequest = 0;
  let loadedPath = $state("");
  let saveVersion = $state(0);
  let historyVersion = $state(0);
  let pendingWatchPath: string | null = null;
  let unlistenWatch: UnlistenFn | null = null;

  // Persist settings and the last used save path.
  $effect(() => {
    // Read the reactive fields so the effect reruns on any change.
    void settings.gameDir;
    void settings.modPaths;
    void settings.language;
    void settings.historyEnabled;
    void settings.watchFolder;
    void settings.watchIntervalMs;
    void settings.watchAutoStart;
    void settings.autoLoadOnChange;
    persistSettings();
  });

  $effect(() => {
    document.documentElement.lang = settings.language;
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
      void (async () => {
        await refreshWatcher();
        try {
          unlistenWatch = await listen<WatchEvent>("save-changed", (event) =>
            onSaveChanged(event.payload),
          );
        } catch {
          // Event listening is only possible in the Tauri shell.
        }
        if (settings.watchAutoStart && settings.watchFolder.trim()) {
          await startWatcher(settings.watchFolder.trim(), settings.watchIntervalMs);
        }
      })();
    }
    return () => {
      unlistenWatch?.();
      unlistenWatch = null;
    };
  });

  function onSaveChanged(event: WatchEvent) {
    noteWatcherEvent(event);
    if (!settings.autoLoadOnChange) {
      info = t("app.newSaveDetected", { path: event.path });
      return;
    }
    if (loading) {
      pendingWatchPath = event.path;
      return;
    }
    savePath = event.path;
    void loadSave();
  }

  /** Saves the current analysis to the persistent history (deduplicated by backend). */
  async function recordSnapshot(path: string) {
    if (!isTauri() || !settings.historyEnabled) return;
    try {
      await invoke<RecordOutcome>("record_snapshot", { path });
      historyVersion++;
    } catch (e) {
      console.warn("Could not save the snapshot to history", e);
    }
  }

  function currentConfig(): GameConfig {
    return {
      gameDir: settings.gameDir.trim(),
      modPaths: settings.modPaths.map((p) => p.trim()).filter(Boolean),
    };
  }

  async function loadEconomy(path: string, config: GameConfig) {
    const req = ++economyRequest;
    economy = null;
    economyError = "";
    economyLoading = true;
    try {
      const started = performance.now();
      const loaded = await invoke<EconomyContext>("load_economy", { path, config });
      if (req !== economyRequest) return;
      economy = loaded;
      economyElapsedMs = performance.now() - started;
    } catch (e) {
      if (req === economyRequest) {
        economyError = String(e);
        economy = null;
        economyElapsedMs = 0;
      }
    } finally {
      if (req === economyRequest) {
        economyLoading = false;
        // Record/upgrade the history snapshot once the economy pass settles
        // (even if it failed, a war-only snapshot is still useful).
        if (context && savePath.trim() === path) void recordSnapshot(path);
      }
    }
  }

  async function loadSave() {
    error = "";
    info = "";
    const path = savePath.trim();
    if (!path) {
      error = t("app.noPath");
      return;
    }
    const saveReq = ++saveRequest;
    loading = true;
    economyRequest++;
    economy = null;
    economyError = "";
    economyElapsedMs = 0;
    economyLoading = false;
    countryTag = "";
    try {
      if (!isTauri()) {
        error = t("app.noBackend");
        return;
      }
      const started = performance.now();
      const config = currentConfig();
      const loaded = await invoke<WarContext>("load_save", {
        path,
        config,
      });
      // A newer save was requested while this one was loading: ignore it.
      if (saveReq !== saveRequest) return;
      // The backend flag and product icon providers are now the ones for this
      // save. Reset after the invoke so old tags/goods do not refetch from the
      // previous mods.
      resetFlagCache();
      resetProductIconCache();
      context = loaded;
      loadedPath = path;
      saveVersion += 1;
      elapsedMs = performance.now() - started;
      try {
        localStorage.setItem(LAST_SAVE_KEY, path);
      } catch {
        // ignore storage errors
      }
      const modLabel =
        loaded.mods.length > 0 ? t("app.loadedMods", { mods: loaded.mods.join(", ") }) : "";
      info =
        t("app.loaded", {
          wars: loaded.wars.length,
          countries: Object.keys(loaded.countries).length,
          ms: Math.round(elapsedMs),
        }) + modLabel;
      // Kick off the economy pass without blocking the war report.
      void loadEconomy(path, config);
    } catch (e) {
      if (saveReq === saveRequest) {
        error = String(e);
        context = null;
        economy = null;
        economyLoading = false;
      }
    } finally {
      if (saveReq === saveRequest) {
        loading = false;
        const pending = pendingWatchPath;
        if (pending) {
          pendingWatchPath = null;
          savePath = pending;
          void loadSave();
        }
      }
    }
  }

  function pickFile() {
    if (!isTauri()) return;
    import("@tauri-apps/plugin-dialog")
      .then(({ open }) =>
        open({ multiple: false, filters: [{ name: t("app.saveFilter"), extensions: ["v2"] }] }),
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

<svelte:window onkeydown={onWindowKeydown} />

<main>
  <header>
    <div class="brand">
      <span class="brand-mark">V2</span>
      <div>
        <h1>Victoria II Companion {#if version}<small class="muted">v{version}</small>{/if}</h1>
      </div>
    </div>
    <div class="loader">
      <input
        type="search"
        bind:value={savePath}
        placeholder={t("app.savePathPlaceholder")}
        onkeydown={(e) => {
          if (e.key === "Enter") void loadSave();
        }}
      />
      <button onclick={pickFile} title={t("app.pickFile")}>…</button>
      <button class="primary" onclick={loadSave} disabled={loading}>
        {loading ? t("app.reading") : t("app.readSave")}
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
    <button class:active={tab === "overview"} onclick={() => selectTab("overview")}>
      {t("app.tab.overview")}
    </button>
    <button class:active={tab === "country"} onclick={() => selectTab("country")}>
      {t("app.tab.country")}
    </button>
    <button class:active={tab === "wars"} onclick={() => selectTab("wars")}>
      {t("app.tab.wars")}
    </button>
    <button class:active={tab === "economy"} onclick={() => selectTab("economy")}>
      {t("app.tab.economy")}
    </button>
    <button class:active={tab === "map"} onclick={() => selectTab("map")}>
      {t("app.tab.map")}
    </button>
    <button class:active={tab === "history"} onclick={() => selectTab("history")}>
      {t("app.tab.history")}
    </button>
    <button class:active={tab === "compare"} onclick={() => selectTab("compare")}>
      {t("app.tab.compare")}
    </button>
    <button class:active={tab === "evolution"} onclick={() => selectTab("evolution")}>
      {t("app.tab.evolution")}
    </button>
    <button class:active={tab === "settings"} onclick={() => selectTab("settings")}>
      {t("app.tab.settings")}
    </button>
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
        <OverviewTab
          {context}
          onOpenWars={() => selectTab("wars")}
          onOpenCountry={openCountry}
        />
      {:else}
        <div class="empty">
          <h2>{t("app.noSaveTitle")}</h2>
          <p class="muted">{t("app.noSaveBody")}</p>
        </div>
      {/if}
    {:else if tab === "country"}
      {#if context}
        <CountryTab
          {context}
          {economy}
          {economyLoading}
          {economyError}
          tag={countryTag}
          onSelectTag={(next) => (countryTag = next)}
          onOpenEvolution={openEvolution}
          onOpenHistory={openHistory}
          onOpenCompare={openCompare}
          onOpenEconomy={openEconomy}
          onOpenWars={() => selectTab("wars")}
          onAnalyzeEconomy={() => void loadEconomy(savePath.trim(), currentConfig())}
        />
      {:else}
        <div class="empty">
          <h2>{t("app.countryTitle")}</h2>
          <p class="muted">{t("app.countryBody")}</p>
        </div>
      {/if}
    {:else if tab === "wars"}
      {#if context}
        <WarsTab {context} onOpenCountry={openCountry} />
      {:else}
        <div class="empty">
          <h2>{t("app.warsTitle")}</h2>
          <p class="muted">{t("app.warsBody")}</p>
        </div>
      {/if}
    {:else if tab === "economy"}
      {#if economy}
        <EconomyTab
          {economy}
          elapsedMs={economyElapsedMs}
          initialTag={countryTag}
          onOpenCountry={openCountry}
        />
      {:else if economyLoading}
        <div class="empty">
          <h2>{t("app.economyLoadingTitle")}</h2>
          <p class="muted">{t("app.economyLoadingBody")}</p>
        </div>
      {:else if economyError}
        <div class="empty">
          <h2>{t("app.economyErrorTitle")}</h2>
          <p class="banner error">{economyError}</p>
          <div>
            <button
              class="primary"
              onclick={() => void loadEconomy(savePath.trim(), currentConfig())}
            >
              {t("app.retry")}
            </button>
          </div>
        </div>
      {:else if context}
        <div class="empty">
          <h2>{t("app.economyTitle")}</h2>
          <p class="muted">{t("app.economyNotAnalyzed")}</p>
          <div>
            <button
              class="primary"
              onclick={() => void loadEconomy(savePath.trim(), currentConfig())}
            >
              {t("app.analyzeEconomy")}
            </button>
          </div>
        </div>
      {:else}
        <div class="empty">
          <h2>{t("app.economyTitle")}</h2>
          <p class="muted">{t("app.economyBody")}</p>
        </div>
      {/if}
    {:else if tab === "map"}
      {#if !context}
        <div class="empty">
          <h2>{t("app.mapTitle")}</h2>
          <p class="muted">{t("app.mapBody")}</p>
        </div>
      {/if}
    {:else if tab === "history"}
      <HistoryTab refreshKey={historyVersion} initialCountryTag={countryTag} />
    {:else if tab === "settings"}
      <SettingsTab {context} />
    {/if}
    {#if context && (mapVisited || tab === "map")}
      <div hidden={tab !== "map"}>
        <MapTab
          savePath={loadedPath}
          saveKey={saveVersion}
          config={currentConfig()}
          {economy}
          {economyLoading}
          {economyError}
          onRetryEconomy={() => void loadEconomy(loadedPath.trim(), currentConfig())}
          onOpenCountry={openCountry}
        />
      </div>
    {/if}
    {#if compareVisited || tab === "compare"}
      <div hidden={tab !== "compare"}>
        <CompareTab
          refreshKey={historyVersion}
          initialCountryTag={countryTag}
          initialCountryKey={compareJump}
        />
      </div>
    {/if}
    {#if evolutionVisited || tab === "evolution"}
      <div hidden={tab !== "evolution"}>
        <EvolutionTab
          refreshKey={historyVersion}
          initialTag={countryTag}
          initialTagKey={evolutionJump}
          onHistoryChanged={() => {
            historyVersion += 1;
          }}
        />
      </div>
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

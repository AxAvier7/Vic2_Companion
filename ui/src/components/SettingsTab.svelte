<script lang="ts">
  import type { WarContext } from "../lib/types";
  import { isTauri } from "../lib/brief";
  import { LOCALES, localeTag, t } from "../lib/i18n.svelte";
  import { settings } from "../lib/settings.svelte";
  import { startWatcher, stopWatcher, watcher } from "../lib/watcher.svelte";

  let { context }: { context: WarContext | null } = $props();

  const named = $derived(
    context
      ? Object.values(context.countries).filter((c) => c.name && c.name !== c.tag).length
      : 0,
  );
  const withFlag = $derived(
    context ? Object.values(context.countries).filter((c) => c.has_flag).length : 0,
  );

  async function pickDirectories(title: string): Promise<string[]> {
    if (!isTauri()) return [];
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({ directory: true, multiple: true, title });
      if (!picked) return [];
      return Array.isArray(picked) ? picked : [picked];
    } catch {
      return [];
    }
  }

  async function pickGameDir() {
    const picked = await pickDirectories(t("settings.game.pickGameTitle"));
    if (picked[0]) settings.gameDir = picked[0];
  }

  async function addModDir() {
    const picked = await pickDirectories(t("settings.game.pickModTitle"));
    for (const path of picked) {
      if (path && !settings.modPaths.includes(path)) {
        settings.modPaths.push(path);
      }
    }
  }

  function addModPath() {
    settings.modPaths.push("");
  }

  function removeMod(index: number) {
    settings.modPaths.splice(index, 1);
  }

  function moveMod(index: number, delta: number) {
    const target = index + delta;
    if (target < 0 || target >= settings.modPaths.length) return;
    const [moved] = settings.modPaths.splice(index, 1);
    settings.modPaths.splice(target, 0, moved);
  }

  function reset() {
    settings.gameDir = "";
    settings.modPaths = [];
  }

  async function pickSaveFolder() {
    const picked = await pickDirectories(t("settings.history.pickTitle"));
    if (picked[0]) settings.watchFolder = picked[0];
  }

  async function toggleWatch() {
    if (watcher.status.running) {
      await stopWatcher();
      return;
    }
    const folder = settings.watchFolder.trim();
    if (!folder) {
      watcher.error = t("settings.history.noFolder");
      return;
    }
    if (await startWatcher(folder, settings.watchIntervalMs)) {
      settings.watchFolder = folder;
    }
  }

  function formatEventTime(ms: number): string {
    try {
      return new Date(ms).toLocaleTimeString(localeTag(), {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      });
    } catch {
      return "";
    }
  }
</script>

<div class="settings">
  <section class="panel">
    <h2>{t("settings.language.title")}</h2>
    <p class="muted intro">{t("settings.language.intro")}</p>
    <label for="language">{t("settings.language.label")}</label>
    <select id="language" bind:value={settings.language} class="language-select">
      {#each LOCALES as locale (locale.value)}
        <option value={locale.value}>{locale.label}</option>
      {/each}
    </select>
    <p class="hint muted">{t("settings.language.hint")}</p>
  </section>

  <section class="panel">
    <h2>{t("settings.game.title")}</h2>
    <p class="muted intro">{t("settings.game.intro")}</p>

    <label for="game-dir">{t("settings.game.dirLabel")}</label>
    <div class="path-row">
      <input
        id="game-dir"
        type="text"
        placeholder="C:\Program Files (x86)\Steam\steamapps\common\Victoria II"
        bind:value={settings.gameDir}
      />
      <button class="secondary" onclick={pickGameDir} disabled={!isTauri()}>
        {t("settings.game.pick")}
      </button>
    </div>
    <p class="hint muted">
      {t("settings.game.dirHintBefore")}
      <code>&lt;juego&gt;\mod\&lt;mod&gt;</code>{t("settings.game.dirHintAfter")}
    </p>

    <span class="field-label">{t("settings.game.modsLabel")}</span>
    {#each settings.modPaths as _path, i (i)}
      <div class="path-row">
        <span class="priority" title={t("settings.game.priority", { n: i + 1 })}>{i + 1}</span>
        <input
          type="text"
          placeholder="D:\...\mod\GFM  (o la carpeta mod que contiene varios mods)"
          bind:value={settings.modPaths[i]}
          aria-label={t("settings.game.modPathAria", { n: i + 1 })}
        />
        <button
          class="secondary icon"
          onclick={() => moveMod(i, -1)}
          disabled={i === 0}
          title={t("settings.game.moveUp")}
          aria-label={t("settings.game.moveUp")}
        >
          ↑
        </button>
        <button
          class="secondary icon"
          onclick={() => moveMod(i, 1)}
          disabled={i === settings.modPaths.length - 1}
          title={t("settings.game.moveDown")}
          aria-label={t("settings.game.moveDown")}
        >
          ↓
        </button>
        <button
          class="secondary danger icon"
          onclick={() => removeMod(i)}
          title={t("settings.game.remove")}
          aria-label={t("settings.game.removeMod")}
        >
          ✕
        </button>
      </div>
    {/each}
    <div class="actions">
      <button class="secondary" onclick={addModDir} disabled={!isTauri()}>
        {t("settings.game.addModDir")}
      </button>
      <button class="secondary" onclick={addModPath}>{t("settings.game.addModPath")}</button>
      <button class="secondary" onclick={reset}>{t("settings.game.reset")}</button>
    </div>
    <p class="hint muted">
      {t("settings.game.orderHintBefore")} <code>;</code>
      {t("settings.game.orderHintMiddle")} <code>.mod</code>{t("settings.game.orderHintAfter")}
    </p>
    <p class="hint muted">
      {t("settings.game.detectHintBefore")}
      <code>save games</code>{t("settings.game.detectHintAfter")}
    </p>
  </section>

  <section class="panel">
    <h2>{t("settings.history.title")}</h2>
    <p class="muted intro">
      {t("settings.history.introBefore")}
      <strong>{t("app.tab.history")}</strong>
      {t("settings.history.introAfter")}
    </p>
    <label class="check">
      <input type="checkbox" bind:checked={settings.historyEnabled} />
      <span>{t("settings.history.snapshotLabel")}</span>
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={settings.autoLoadOnChange} />
      <span>{t("settings.history.autoReloadLabel")}</span>
    </label>

    <span class="field-label">{t("settings.history.folderLabel")}</span>
    <div class="path-row">
      <input
        type="text"
        placeholder="C:\Users\...\Documents\Paradox Interactive\Victoria II\save games"
        bind:value={settings.watchFolder}
        aria-label={t("settings.history.folderAria")}
      />
      <button class="secondary" onclick={pickSaveFolder} disabled={!isTauri()}>
        {t("settings.history.pick")}
      </button>
    </div>
    <div class="watch-row">
      <label class="inline">
        {t("settings.history.every")}
        <select
          bind:value={settings.watchIntervalMs}
          disabled={watcher.status.running}
          aria-label={t("settings.history.intervalAria")}
        >
          <option value={1000}>1 s</option>
          <option value={2000}>2 s</option>
          <option value={5000}>5 s</option>
        </select>
      </label>
      <label class="check inline">
        <input type="checkbox" bind:checked={settings.watchAutoStart} />
        <span>{t("settings.history.autoStart")}</span>
      </label>
      <button
        class={watcher.status.running ? "secondary danger" : "primary"}
        onclick={() => void toggleWatch()}
        disabled={watcher.busy || (!watcher.status.running && !settings.watchFolder.trim())}
      >
        {watcher.busy
          ? "…"
          : watcher.status.running
            ? t("settings.history.stop")
            : t("settings.history.start")}
      </button>
    </div>
    <div class="watch-status" class:on={watcher.status.running}>
      <span class="dot"></span>
      {#if watcher.status.running}
        <span>
          {t("settings.history.watchingBefore")}
          <code>{watcher.status.folder}</code>
          {t("settings.history.watchingAfter", {
            seconds: watcher.status.intervalMs / 1000,
          })}
        </span>
      {:else}
        <span class="muted">{t("settings.history.stopped")}</span>
      {/if}
    </div>
    {#if watcher.status.lastEvent}
      <p class="hint muted">
        {t("settings.history.lastDetected")}
        <code title={watcher.status.lastEvent.path}>{watcher.status.lastEvent.path}</code> ·
        {formatEventTime(watcher.status.lastEvent.detectedAtMs)}
      </p>
    {/if}
    {#if watcher.error}
      <p class="warn">{watcher.error}</p>
    {/if}
    <p class="hint muted">
      {t("settings.history.watcherHintBefore")}
      <code>.v2</code>{t("settings.history.watcherHintAfter")}
    </p>
  </section>

  {#if context}
    <section class="panel">
      <h2>{t("settings.lastLoad.title")}</h2>
      <dl class="facts">
        <div>
          <dt>{t("settings.lastLoad.activeMods")}</dt>
          <dd>
            {context.mods.length > 0 ? context.mods.join(", ") : t("settings.lastLoad.none")}
          </dd>
        </div>
        <div>
          <dt>{t("settings.lastLoad.detectedMod")}</dt>
          <dd>{context.save_mod || t("settings.lastLoad.noneVanilla")}</dd>
        </div>
        <div>
          <dt>{t("settings.lastLoad.named")}</dt>
          <dd>
            {t("settings.lastLoad.of", {
              value: named,
              total: Object.keys(context.countries).length,
            })}
          </dd>
        </div>
        <div>
          <dt>{t("settings.lastLoad.flags")}</dt>
          <dd>
            {t("settings.lastLoad.of", {
              value: withFlag,
              total: Object.keys(context.countries).length,
            })}
          </dd>
        </div>
      </dl>
      {#if context.save_mod && context.mods.length === 0 && !settings.gameDir && settings.modPaths.filter((p) => p.trim()).length === 0}
        <p class="warn">
          {t("settings.lastLoad.missingModBefore")}
          <strong>{context.save_mod}</strong>{t("settings.lastLoad.missingModAfter")}
        </p>
      {/if}
    </section>
  {/if}

  <section class="panel">
    <h2>{t("settings.credits.title")}</h2>
    <p class="muted intro">{t("settings.credits.intro")}</p>
    <ul class="credits">
      <li>
        <strong>VickyWarAnalyzer</strong> — {t("settings.credits.wars")}:
        <a
          href="https://github.com/TKasekamp/VickyWarAnalyzer"
          target="_blank"
          rel="noreferrer">github.com/TKasekamp/VickyWarAnalyzer</a
        >. {t("settings.credits.warsLicense")}
      </li>
      <li>
        <strong>vic2_economy_analyzer</strong> — {t("settings.credits.economy")}:
        <a
          href="https://github.com/aekrylov/vic2_economy_analyzer"
          target="_blank"
          rel="noreferrer">github.com/aekrylov/vic2_economy_analyzer</a
        >. {t("settings.credits.economyLicense")}
      </li>
    </ul>
    <p class="hint muted">
      {t("settings.credits.licenseBefore")} <code>MIT OR BSD-3-Clause</code
      >{t("settings.credits.licenseAfter")}
    </p>
  </section>
</div>

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
    max-width: 900px;
  }
  .language-select {
    max-width: 240px;
  }
  .panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.85rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .panel h2 {
    margin: 0 0 0.2rem;
    font-size: 1rem;
  }
  .intro {
    margin: 0 0 0.4rem;
    font-size: 0.83rem;
  }
  label,
  .field-label {
    font-size: 0.8rem;
    color: var(--accent-2);
    margin-top: 0.35rem;
  }
  .path-row {
    display: flex;
    gap: 0.4rem;
    align-items: center;
  }
  .path-row input {
    flex: 1;
    font-size: 0.82rem;
  }
  .priority {
    display: grid;
    place-items: center;
    width: 1.35rem;
    height: 1.35rem;
    flex: none;
    border-radius: 50%;
    background: var(--panel-2);
    border: 1px solid var(--border);
    font-size: 0.72rem;
    color: var(--muted);
  }
  .icon {
    padding: 0.25rem 0.45rem;
    line-height: 1;
  }
  .hint {
    font-size: 0.76rem;
    margin: 0.1rem 0 0.35rem;
  }
  code {
    background: var(--panel-2);
    border-radius: 3px;
    padding: 0.05rem 0.25rem;
    font-size: 0.74rem;
  }
  .actions {
    display: flex;
    gap: 0.4rem;
    flex-wrap: wrap;
    margin-top: 0.25rem;
  }
  .facts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 0.5rem;
    margin: 0;
  }
  .facts div {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.45rem 0.6rem;
  }
  dt {
    font-size: 0.72rem;
    color: var(--muted);
  }
  dd {
    margin: 0.15rem 0 0;
    font-size: 0.85rem;
  }
  .warn {
    background: rgba(201, 162, 39, 0.12);
    border: 1px solid rgba(201, 162, 39, 0.4);
    border-radius: 6px;
    padding: 0.5rem 0.65rem;
    font-size: 0.82rem;
    margin: 0.4rem 0 0;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.83rem;
    margin-top: 0.15rem;
  }
  .check input {
    accent-color: var(--accent);
  }
  .check.inline {
    margin-top: 0;
    flex-direction: row;
  }
  .watch-row {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-top: 0.25rem;
  }
  .watch-row label.inline {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.82rem;
    color: var(--text);
    margin-top: 0;
  }
  .watch-row select {
    padding: 0.3rem 0.45rem;
    font-size: 0.8rem;
  }
  .watch-status {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.82rem;
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.4rem 0.55rem;
    margin-top: 0.3rem;
    overflow-wrap: anywhere;
  }
  .dot {
    width: 0.55rem;
    height: 0.55rem;
    border-radius: 50%;
    background: var(--muted);
    flex: none;
  }
  .watch-status.on .dot {
    background: #7ec48a;
    box-shadow: 0 0 6px rgba(126, 196, 138, 0.7);
  }
  .credits {
    margin: 0.15rem 0;
    padding-left: 1.1rem;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    font-size: 0.82rem;
    line-height: 1.4;
  }
  .credits a {
    color: var(--accent-2);
    overflow-wrap: anywhere;
  }
  .credits a:hover {
    text-decoration: underline;
  }
</style>

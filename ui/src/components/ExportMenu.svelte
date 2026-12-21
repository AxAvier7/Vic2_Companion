<script lang="ts">
  import { isTauri } from "../lib/brief";
  import {
    exportAnalysis,
    exportFileName,
    formatBytes,
    pickExportPath,
  } from "../lib/export";
  import { t } from "../lib/i18n.svelte";
  import type { ExportOption, ExportResult } from "../lib/types";

  let {
    prefix,
    gameDate = "",
    options,
    onExported,
  }: {
    prefix: string;
    gameDate?: string;
    options: ExportOption[];
    onExported?: (result: ExportResult) => void;
  } = $props();

  let busy = $state(false);
  let message = $state("");
  let error = $state("");
  let open = $state(false);

  async function run(option: ExportOption) {
    open = false;
    message = "";
    error = "";
    if (!isTauri()) {
      error = t("export.desktopOnly");
      return;
    }
    const name = exportFileName(`${prefix}-${option.kind}`, gameDate, option.ext);
    const path = await pickExportPath(name, option.ext, option.filter);
    if (!path) return;
    busy = true;
    try {
      const result = await exportAnalysis(option.kind, path);
      message = t("export.done", { path: result.path, size: formatBytes(result.bytes) });
      onExported?.(result);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<span class="export-wrap">
  <span class="menu-anchor">
    <button
      class="secondary"
      onclick={() => (open = !open)}
      disabled={busy}
      aria-haspopup="menu"
      aria-expanded={open}
      title={t("export.title")}
    >
      {busy ? t("export.exporting") : t("export.button")}
    </button>
    {#if open}
      <span class="menu" role="menu">
        {#each options as option (option.kind)}
          <button role="menuitem" onclick={() => void run(option)}>
            {option.label}
            <small class="muted">.{option.ext}</small>
          </button>
        {/each}
      </span>
    {/if}
  </span>
  {#if error}
    <span class="msg error" role="alert">{error}</span>
  {:else if message}
    <span class="msg muted" role="status" title={message}>{message}</span>
  {/if}
</span>

<style>
  .export-wrap {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }
  .menu-anchor {
    position: relative;
    display: inline-block;
  }
  .menu {
    position: absolute;
    right: 0;
    top: calc(100% + 0.25rem);
    z-index: 20;
    min-width: 220px;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    padding: 0.3rem;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 10px 26px rgba(0, 0, 0, 0.45);
  }
  .menu button {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.6rem;
    border: none;
    background: transparent;
    text-align: left;
    font-size: 0.82rem;
    padding: 0.4rem 0.5rem;
    border-radius: 5px;
    white-space: nowrap;
  }
  .menu button:hover {
    background: var(--panel-2);
  }
  .msg {
    font-size: 0.76rem;
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .msg.error {
    color: #ffb4a8;
    white-space: normal;
  }
</style>

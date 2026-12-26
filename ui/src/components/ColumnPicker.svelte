<script lang="ts">
  import { t } from "../lib/i18n.svelte";

  export interface ColumnOption {
    key: string;
    label: string;
  }

  let {
    columns,
    hidden,
    ontoggle,
  }: {
    columns: ColumnOption[];
    hidden: string[];
    ontoggle: (key: string) => void;
  } = $props();

  const visibleCount = $derived(columns.length - hidden.length);
</script>

<details class="column-picker">
  <summary title={t("prefs.columnsHint")}>
    {t("prefs.columns")}
    <small class="muted">{visibleCount}/{columns.length}</small>
  </summary>
  <div class="column-menu">
    <p class="muted">{t("prefs.columnsHint")}</p>
    {#each columns as column (column.key)}
      <label>
        <input
          type="checkbox"
          checked={!hidden.includes(column.key)}
          disabled={!hidden.includes(column.key) && visibleCount <= 1}
          onchange={() => ontoggle(column.key)}
        />
        <span>{column.label}</span>
      </label>
    {/each}
  </div>
</details>

<style>
  .column-picker {
    position: relative;
    display: inline-block;
  }
  summary {
    list-style: none;
    cursor: pointer;
    user-select: none;
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--panel-2);
    padding: 0.4rem 0.65rem;
    font-size: 0.82rem;
    white-space: nowrap;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary::after {
    content: "▾";
    color: var(--muted);
    font-size: 0.72rem;
  }
  summary:hover,
  .column-picker[open] summary {
    border-color: var(--accent);
  }
  summary small {
    font-size: 0.7rem;
    font-variant-numeric: tabular-nums;
  }
  .column-menu {
    position: absolute;
    right: 0;
    top: calc(100% + 0.3rem);
    z-index: 30;
    min-width: 210px;
    max-height: 330px;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 0.28rem;
    padding: 0.5rem 0.6rem;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 10px 26px rgba(0, 0, 0, 0.4);
  }
  .column-menu p {
    margin: 0 0 0.15rem;
    font-size: 0.72rem;
    white-space: nowrap;
  }
  .column-menu label {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.8rem;
    white-space: nowrap;
    cursor: pointer;
  }
  .column-menu input[type="checkbox"] {
    margin: 0;
    accent-color: var(--accent);
  }
</style>

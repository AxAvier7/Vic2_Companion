<script lang="ts">
  import type { WarContext } from "../lib/types";
  import { countryName, formatNumber, prettyId } from "../lib/format";
  import { t } from "../lib/i18n.svelte";
  import Flag from "./Flag.svelte";

  let {
    context,
    onOpenWars,
    onOpenCountry,
  }: {
    context: WarContext;
    onOpenWars?: () => void;
    onOpenCountry?: (tag: string) => void;
  } = $props();

  const activeWars = $derived(context.wars.filter((w) => w.active));
  const totalBattles = $derived(context.wars.reduce((n, w) => n + w.battles.length, 0));
  const totalLosses = $derived(
    context.wars.reduce(
      (n, w) => n + w.battles.reduce((m, b) => m + b.total_losses, 0),
      0,
    ),
  );
  const playerName = $derived(countryName(context, context.metadata.player));
  const playerInfo = $derived(context.countries[context.metadata.player]);
  const topWars = $derived(
    [...context.wars]
      .map((w) => ({
        war: w,
        losses: w.battles.reduce((n, b) => n + b.total_losses, 0),
      }))
      .filter((entry) => entry.losses > 0)
      .sort((a, b) => b.losses - a.losses)
      .slice(0, 6),
  );
  const topLosses = $derived(topWars.length > 0 ? topWars[0].losses : 1);
</script>

<div class="overview">
  <div class="cards">
    <div class="card">
      <span class="muted">{t("overview.date")}</span>
      <strong>{context.metadata.date || "—"}</strong>
    </div>
    <div class="card">
      <span class="muted">{t("overview.startDate")}</span>
      <strong>{context.metadata.start_date || "—"}</strong>
    </div>
    <div class="card">
      <span class="muted">{t("overview.playerCountry")}</span>
      <strong class="with-flag">
        <Flag tag={context.metadata.player} width={27} />
        <span>
          {playerName}
          <small class="muted">{context.metadata.player}</small>
        </span>
      </strong>
      {#if playerInfo?.government}
        <small class="muted">{prettyId(playerInfo.government)}</small>
      {/if}
      {#if onOpenCountry && context.metadata.player}
        <button
          class="secondary profile-link"
          onclick={() => onOpenCountry(context.metadata.player)}
        >
          {t("country.openProfile")} →
        </button>
      {/if}
    </div>
    <div class="card">
      <span class="muted">{t("overview.warsActive")}</span>
      <strong>{context.wars.length} ({activeWars.length})</strong>
    </div>
    <div class="card">
      <span class="muted">{t("overview.battles")}</span>
      <strong>{formatNumber(totalBattles)}</strong>
    </div>
    <div class="card">
      <span class="muted">{t("overview.battleLosses")}</span>
      <strong>{formatNumber(totalLosses)}</strong>
    </div>
    <div class="card">
      <span class="muted">{t("overview.countries")}</span>
      <strong>{Object.keys(context.countries).length}</strong>
    </div>
  </div>

  {#if context.mods.length > 0 || context.save_mod}
    <div class="mods">
      <span class="muted">{t("overview.activeMods")}</span>
      {#if context.mods.length > 0}
        {#each context.mods as mod}
          <span class="pill">{mod}</span>
        {/each}
      {:else}
        <span class="pill">{t("overview.noModLocalisation")}</span>
      {/if}
      {#if context.save_mod}
        <span class="muted">· {t("overview.saveFrom")} <strong>{context.save_mod}</strong></span>
      {/if}
    </div>
  {/if}

  <div class="columns">
    <section class="panel">
      <div class="panel-head">
        <h2>{t("overview.activeWars")}</h2>
        {#if onOpenWars}
          <button class="link" onclick={onOpenWars}>{t("overview.viewAll")}</button>
        {/if}
      </div>
      {#each activeWars as war}
        <div class="row">
          <div>
            <strong>{war.name}</strong>
            <div class="muted small">
              {war.start_date} · {prettyId(war.casus_belli)}
            </div>
          </div>
          <div class="tag">
            {#if onOpenCountry}
              <button
                class="tag-link"
                onclick={() => onOpenCountry(war.original_attacker)}
                title={t("country.openProfileAria", {
                  country: countryName(context, war.original_attacker),
                })}
              >
                <Flag tag={war.original_attacker} />
                {countryName(context, war.original_attacker)}
              </button>
            {:else}
              <Flag tag={war.original_attacker} />
              {countryName(context, war.original_attacker)}
            {/if}
            <span class="muted">vs</span>
            {#if onOpenCountry}
              <button
                class="tag-link"
                onclick={() => onOpenCountry(war.original_defender)}
                title={t("country.openProfileAria", {
                  country: countryName(context, war.original_defender),
                })}
              >
                <Flag tag={war.original_defender} />
                {countryName(context, war.original_defender)}
              </button>
            {:else}
              <Flag tag={war.original_defender} />
              {countryName(context, war.original_defender)}
            {/if}
          </div>
        </div>
      {:else}
        <p class="muted">{t("overview.noActiveWars")}</p>
      {/each}
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>{t("overview.topLossWars")}</h2>
        {#if onOpenWars}
          <button class="link" onclick={onOpenWars}>{t("overview.viewAll")}</button>
        {/if}
      </div>
      {#each topWars as { war, losses }}
        <div class="bar-row">
          <div class="bar-label">
            <span class="tag war-label" title={war.name}>
              {#if war.original_attacker}
                <Flag tag={war.original_attacker} />
              {/if}
              {#if war.original_defender}
                <Flag tag={war.original_defender} />
              {/if}
              <span class="war-name">{war.name}</span>
            </span>
            <span class="muted">{formatNumber(losses)}</span>
          </div>
          <div class="bar">
            <span style={`width:${Math.max(2, (losses / topLosses) * 100)}%`}></span>
          </div>
        </div>
      {:else}
        <p class="muted">{t("overview.noLossBattles")}</p>
      {/each}
    </section>
  </div>
</div>

<style>
  .overview {
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(165px, 1fr));
    gap: 0.6rem;
  }
  .card {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.7rem 0.8rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .card strong {
    font-size: 1.05rem;
  }
  .with-flag {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .with-flag small {
    display: block;
    font-size: 0.7rem;
    font-weight: 400;
  }
  .profile-link {
    align-self: flex-start;
    margin-top: 0.15rem;
  }
  .tag-link {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    border: none;
    background: transparent;
    padding: 0;
    font-size: inherit;
    color: var(--accent-2);
  }
  .tag-link:hover {
    text-decoration: underline;
  }
  .mods {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
    font-size: 0.82rem;
  }
  .pill {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 0.1rem 0.55rem;
    font-size: 0.76rem;
  }
  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 0.8rem;
  }
  .panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.75rem 0.9rem;
  }
  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.4rem;
  }
  .panel-head h2 {
    margin: 0;
    font-size: 0.98rem;
  }
  .link {
    border: none;
    background: transparent;
    color: var(--accent-2);
    padding: 0;
    font-size: 0.8rem;
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.6rem;
    flex-wrap: wrap;
    padding: 0.45rem 0;
    border-top: 1px solid var(--border);
    font-size: 0.82rem;
  }
  .row .tag {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
  }
  .small {
    font-size: 0.74rem;
  }
  .bar-row {
    padding: 0.35rem 0;
  }
  .bar-label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.8rem;
    margin-bottom: 0.2rem;
  }
  .war-label {
    min-width: 0;
  }
  .war-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar {
    height: 6px;
    border-radius: 3px;
    background: var(--panel-2);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: linear-gradient(90deg, var(--accent), var(--accent-2));
    border-radius: 3px;
  }
</style>

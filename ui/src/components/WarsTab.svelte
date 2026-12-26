<script lang="ts">
  import { untrack } from "svelte";
  import type { ExportOption } from "../lib/types";
  import type { Battle, BattleSide, War, WarContext, WarGoal } from "../lib/types";
  import { countryName, formatNumber, prettyId, warLosses, warSideOf } from "../lib/format";
  import { localeTag, t } from "../lib/i18n.svelte";
  import {
    persistViewPrefs,
    prefs,
    toggleHiddenColumn,
    WAR_COLUMN_KEYS,
  } from "../lib/prefs.svelte";
  import ColumnPicker from "./ColumnPicker.svelte";
  import ExportMenu from "./ExportMenu.svelte";
  import Flag from "./Flag.svelte";
  import ResetViewButton from "./ResetViewButton.svelte";

  let {
    context,
    onOpenCountry,
  }: {
    context: WarContext;
    onOpenCountry?: (tag: string) => void;
  } = $props();

  const exportOptions = $derived.by((): ExportOption[] => [
    { kind: "wars-json", label: t("wars.exportFullJson"), ext: "json", filter: "JSON" },
    { kind: "wars-csv", label: t("wars.exportWarsCsv"), ext: "csv", filter: "CSV" },
    { kind: "battles-csv", label: t("wars.exportBattlesCsv"), ext: "csv", filter: "CSV" },
    { kind: "countries-csv", label: t("wars.exportCountriesCsv"), ext: "csv", filter: "CSV" },
  ]);

  let query = $state(prefs.wars.query);
  let status = $state<"all" | "active" | "past">(prefs.wars.status);
  let sortBy = $state<"date_desc" | "date_asc" | "losses" | "battles" | "name">(
    prefs.wars.sortBy,
  );
  let selectedWarKey = $state(prefs.wars.selectedWarKey);
  let selectedBattle = $state<Battle | null>(null);
  let hiddenColumns = $state<string[]>([...prefs.wars.hiddenColumns]);

  const columnOptions = $derived([
    { key: "war", label: t("wars.colWar") },
    { key: "attacker", label: t("wars.attacker") },
    { key: "defender", label: t("wars.defender") },
    { key: "cb", label: t("wars.colCb") },
    { key: "start", label: t("wars.colStart") },
    { key: "end", label: t("wars.colEnd") },
    { key: "battles", label: t("wars.colBattles") },
    { key: "losses", label: t("wars.colLosses") },
  ]);

  function warKey(war: War): string {
    return [
      war.name,
      war.start_date || "",
      war.original_attacker,
      war.original_defender,
    ].join("|");
  }

  const selectedWar = $derived(
    selectedWarKey
      ? (context.wars.find((war) => warKey(war) === selectedWarKey) ?? null)
      : null,
  );

  $effect(() => {
    void context;
    untrack(() => {
      selectedBattle = null;
    });
  });

  $effect(() => {
    prefs.wars.query = query;
    prefs.wars.status = status;
    prefs.wars.sortBy = sortBy;
    prefs.wars.selectedWarKey = selectedWarKey;
    prefs.wars.hiddenColumns = [...hiddenColumns];
    persistViewPrefs();
  });

  function toggleColumn(key: string) {
    hiddenColumns = toggleHiddenColumn(hiddenColumns, key, WAR_COLUMN_KEYS);
  }

  function resetView() {
    query = "";
    status = "all";
    sortBy = "date_desc";
    selectedWarKey = "";
    selectedBattle = null;
    hiddenColumns = [];
  }

  function totalLosses(war: War): number {
    return war.battles.reduce((n, b) => n + b.total_losses, 0);
  }

  const filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const list = context.wars.filter((w) => {
      if (status === "active" && !w.active) return false;
      if (status === "past" && w.active) return false;
      if (!q) return true;
      const haystack = [
        w.name,
        w.casus_belli,
        w.original_attacker,
        w.original_defender,
        countryName(context, w.original_attacker),
        countryName(context, w.original_defender),
        ...w.joined_countries.map((c) => `${c.tag} ${countryName(context, c.tag)}`),
      ]
        .join(" ")
        .toLowerCase();
      return haystack.includes(q);
    });

    const comparators: Record<string, (a: War, b: War) => number> = {
      date_desc: (a, b) =>
        (b.start_date || "").localeCompare(a.start_date || "", undefined, { numeric: true }),
      date_asc: (a, b) =>
        (a.start_date || "").localeCompare(b.start_date || "", undefined, { numeric: true }),
      losses: (a, b) => totalLosses(b) - totalLosses(a),
      battles: (a, b) => b.battles.length - a.battles.length,
      name: (a, b) => a.name.localeCompare(b.name, localeTag()),
    };
    return [...list].sort(comparators[sortBy]);
  });

  function selectWar(war: War) {
    selectedWarKey = warKey(war);
    selectedBattle = null;
  }

  const losses = $derived(selectedWar ? warLosses(selectedWar) : null);

  const participants = $derived.by(() => {
    if (!selectedWar) return { attackers: [], defenders: [] };
    return {
      attackers: selectedWar.joined_countries.filter((c) => c.side === "attacker"),
      defenders: selectedWar.joined_countries.filter((c) => c.side === "defender"),
    };
  });

  const wargoals = $derived.by(() => {
    const w = selectedWar;
    if (!w) return { original: null as WarGoal | null, list: [] as WarGoal[] };
    const orig = w.original_wargoal;
    const hasOrig =
      !!orig.casus_belli ||
      !!orig.actor ||
      !!orig.receiver ||
      !!orig.country ||
      orig.state_province_id !== 0;
    return { original: hasOrig ? orig : null, list: w.war_goals };
  });

  function unitsOf(side: BattleSide) {
    return side.units.filter((u) => u.count > 0).sort((a, b) => b.count - a.count);
  }

  function troopCount(side: BattleSide): number {
    return side.units.reduce((n, u) => n + Math.max(0, u.count), 0);
  }

  function sideLabelForTag(war: War, tag: string): string {
    const side = warSideOf(war, tag);
    return side === "attacker"
      ? t("wars.attacker")
      : side === "defender"
        ? t("wars.defender")
        : "-";
  }

  function openCountry(event: MouseEvent, tag: string) {
    event.stopPropagation();
    if (tag && onOpenCountry) onOpenCountry(tag);
  }
</script>

<div class="wars">
  <div class="toolbar">
    <input
      type="search"
      placeholder={t("wars.searchPlaceholder")}
      bind:value={query}
      aria-label={t("wars.searchAria")}
    />
    <div class="segmented" role="group" aria-label={t("wars.filterAria")}>
      <button class:active={status === "all"} onclick={() => (status = "all")}>
        {t("wars.statusAll")}
      </button>
      <button class:active={status === "active"} onclick={() => (status = "active")}>
        {t("wars.statusActive")}
      </button>
      <button class:active={status === "past"} onclick={() => (status = "past")}>
        {t("wars.statusPast")}
      </button>
    </div>
    <select bind:value={sortBy} aria-label={t("wars.sortAria")}>
      <option value="date_desc">{t("wars.sortDateDesc")}</option>
      <option value="date_asc">{t("wars.sortDateAsc")}</option>
      <option value="losses">{t("wars.sortLosses")}</option>
      <option value="battles">{t("wars.sortBattles")}</option>
      <option value="name">{t("wars.sortName")}</option>
    </select>
    <span class="muted count">
      {t("wars.count", { shown: filtered.length, total: context.wars.length })}
    </span>
    <ColumnPicker columns={columnOptions} hidden={hiddenColumns} ontoggle={toggleColumn} />
    <ResetViewButton onreset={resetView} />
    <ExportMenu prefix="vic2-guerras" gameDate={context.metadata.date} options={exportOptions} />
  </div>

  <div class="table-wrap">
    <table>
      <thead>
        <tr>
          <th class:col-hidden={hiddenColumns.includes("war")}>{t("wars.colWar")}</th>
          <th class:col-hidden={hiddenColumns.includes("attacker")}>{t("wars.attacker")}</th>
          <th class:col-hidden={hiddenColumns.includes("defender")}>{t("wars.defender")}</th>
          <th class:col-hidden={hiddenColumns.includes("cb")}>{t("wars.colCb")}</th>
          <th class:col-hidden={hiddenColumns.includes("start")}>{t("wars.colStart")}</th>
          <th class:col-hidden={hiddenColumns.includes("end")}>{t("wars.colEnd")}</th>
          <th class="num" class:col-hidden={hiddenColumns.includes("battles")}>{t("wars.colBattles")}</th>
          <th class="num" class:col-hidden={hiddenColumns.includes("losses")}>{t("wars.colLosses")}</th>
        </tr>
      </thead>
      <tbody>
        {#each filtered as war}
          <tr class:selected={selectedWar === war} onclick={() => selectWar(war)}>
            <td class:col-hidden={hiddenColumns.includes("war")}>
              <span class="badge" class:active={war.active}>
                {war.active ? t("wars.active") : t("wars.past")}
              </span>
              {war.name}
            </td>
            <td class:col-hidden={hiddenColumns.includes("attacker")}>
              <span class="tag" title={war.original_attacker}>
                <Flag tag={war.original_attacker} />
                {#if onOpenCountry}
                  <button
                    class="tag-link"
                    onclick={(event) => openCountry(event, war.original_attacker)}
                  >
                    {countryName(context, war.original_attacker)}
                  </button>
                {:else}
                  {countryName(context, war.original_attacker)}
                {/if}
              </span>
            </td>
            <td class:col-hidden={hiddenColumns.includes("defender")}>
              <span class="tag" title={war.original_defender}>
                <Flag tag={war.original_defender} />
                {#if onOpenCountry}
                  <button
                    class="tag-link"
                    onclick={(event) => openCountry(event, war.original_defender)}
                  >
                    {countryName(context, war.original_defender)}
                  </button>
                {:else}
                  {countryName(context, war.original_defender)}
                {/if}
              </span>
            </td>
            <td class:col-hidden={hiddenColumns.includes("cb")} title={war.casus_belli}>{prettyId(war.casus_belli)}</td>
            <td class:col-hidden={hiddenColumns.includes("start")}>{war.start_date || "-"}</td>
            <td class:col-hidden={hiddenColumns.includes("end")}>{war.end_date || "-"}</td>
            <td class="num" class:col-hidden={hiddenColumns.includes("battles")}>{war.battles.length}</td>
            <td class="num" class:col-hidden={hiddenColumns.includes("losses")}>{formatNumber(totalLosses(war))}</td>
          </tr>
        {:else}
          <tr>
            <td colspan="8" class="muted pad">{t("wars.noMatch")}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>

  {#if selectedWar}
    {@const war = selectedWar}
    <section class="detail">
      <div class="detail-head">
        <div>
          <h2>{war.name}</h2>
          <p class="muted">
            <span class="tag">
              <Flag tag={war.original_attacker} />
              {#if onOpenCountry}
                <button
                  class="tag-link"
                  onclick={(event) => openCountry(event, war.original_attacker)}
                >
                  {countryName(context, war.original_attacker)}
                </button>
              {:else}
                {countryName(context, war.original_attacker)}
              {/if}
            </span>
            <span class="arrow">vs</span>
            <span class="tag">
              <Flag tag={war.original_defender} />
              {#if onOpenCountry}
                <button
                  class="tag-link"
                  onclick={(event) => openCountry(event, war.original_defender)}
                >
                  {countryName(context, war.original_defender)}
                </button>
              {:else}
                {countryName(context, war.original_defender)}
              {/if}
            </span>
          </p>
        </div>
        <div class="head-meta">
          <span class="badge" class:active={war.active}>
            {war.active ? t("wars.active") : t("wars.past")}
          </span>
          <span>
            {war.start_date || "—"} → {war.end_date || (war.active ? t("wars.ongoing") : "—")}
          </span>
        </div>
      </div>

      {#if losses}
        <div class="stat-row">
          <div class="stat">
            <span class="muted">{t("wars.lossAttackerLand")}</span>
            <strong>{formatNumber(losses.attackerLand)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("wars.lossAttackerNaval")}</span>
            <strong>{formatNumber(losses.attackerNaval)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("wars.lossDefenderLand")}</span>
            <strong>{formatNumber(losses.defenderLand)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("wars.lossDefenderNaval")}</span>
            <strong>{formatNumber(losses.defenderNaval)}</strong>
          </div>
          <div class="stat accent">
            <span class="muted">{t("wars.totalLosses")}</span>
            <strong>{formatNumber(losses.total)}</strong>
          </div>
        </div>
      {/if}

      <div class="detail-grid">
        <div>
          <h3>{t("wars.participants")}</h3>
          <div class="sides">
            <div>
              <h4>{t("wars.attackers", { n: participants.attackers.length })}</h4>
              <ul class="participants">
                {#each participants.attackers as c}
                  <li>
                    <span class="tag">
                      <Flag tag={c.tag} />
                      {#if onOpenCountry}
                        <button
                          class="tag-link"
                          onclick={(event) => openCountry(event, c.tag)}
                        >
                          {countryName(context, c.tag)}
                        </button>
                      {:else}
                        {countryName(context, c.tag)}
                      {/if}
                    </span>
                    <span class="muted">{c.start_date} → {c.end_date || "…"}</span>
                  </li>
                {:else}
                  <li class="muted">{t("wars.noData")}</li>
                {/each}
              </ul>
            </div>
            <div>
              <h4>{t("wars.defenders", { n: participants.defenders.length })}</h4>
              <ul class="participants">
                {#each participants.defenders as c}
                  <li>
                    <span class="tag">
                      <Flag tag={c.tag} />
                      {#if onOpenCountry}
                        <button
                          class="tag-link"
                          onclick={(event) => openCountry(event, c.tag)}
                        >
                          {countryName(context, c.tag)}
                        </button>
                      {:else}
                        {countryName(context, c.tag)}
                      {/if}
                    </span>
                    <span class="muted">{c.start_date} → {c.end_date || "…"}</span>
                  </li>
                {:else}
                  <li class="muted">{t("wars.noData")}</li>
                {/each}
              </ul>
            </div>
          </div>
        </div>

        <div>
          <h3>{t("wars.warGoals")}</h3>
          {#if wargoals.original}
            <div class="goal original">
              <div class="goal-head">
                <strong>{prettyId(wargoals.original.casus_belli)}</strong>
                <span class="muted">{t("wars.originalCb")}</span>
              </div>
              <div class="muted goal-line">
                <span class="tag" title={wargoals.original.actor}>
                  {#if wargoals.original.actor}
                    <Flag tag={wargoals.original.actor} />
                  {/if}
                  {countryName(context, wargoals.original.actor)}
                </span>
                <span class="arrow">→</span>
                <span class="tag" title={wargoals.original.receiver}>
                  {#if wargoals.original.receiver}
                    <Flag tag={wargoals.original.receiver} />
                  {/if}
                  {countryName(context, wargoals.original.receiver)}
                </span>
                {#if wargoals.original.state_province_id}
                  <span>· {t("wars.province", { id: wargoals.original.state_province_id })}</span>
                {/if}
              </div>
            </div>
          {/if}
          {#each wargoals.list as goal}
            <div class="goal">
              <div class="goal-head">
                <strong title={goal.casus_belli}>{prettyId(goal.casus_belli)}</strong>
                {#if goal.fulfilled}<span class="fulfilled">{t("wars.fulfilled")}</span>{/if}
                {#if goal.date}<span class="muted">{goal.date}</span>{/if}
              </div>
              <div class="muted goal-line">
                <span class="tag" title={goal.actor}>
                  {#if goal.actor}
                    <Flag tag={goal.actor} />
                  {/if}
                  {countryName(context, goal.actor)}
                </span>
                <span class="arrow">→</span>
                <span class="tag" title={goal.receiver}>
                  {#if goal.receiver}
                    <Flag tag={goal.receiver} />
                  {/if}
                  {countryName(context, goal.receiver)}
                </span>
                {#if goal.state_province_id}
                  <span>· {t("wars.province", { id: goal.state_province_id })}</span>
                {/if}
                {#if goal.country}
                  <span class="tag" title={goal.country}>
                    <Flag tag={goal.country} />
                    {countryName(context, goal.country)}
                  </span>
                {/if}
                {#if goal.score || goal.change}
                  <span>
                    · {t("wars.score", {
                      score: goal.score.toFixed(1),
                      change: `${goal.change >= 0 ? "+" : ""}${goal.change.toFixed(1)}`,
                    })}
                  </span>
                {/if}
              </div>
            </div>
          {:else}
            {#if !wargoals.original}
              <p class="muted">{t("wars.noGoals")}</p>
            {/if}
          {/each}
        </div>
      </div>

      <h3>{t("wars.battles", { n: war.battles.length })}</h3>
      {#if war.battles.length > 0}
        <div class="battle-table">
          <table>
            <thead>
              <tr>
                <th>{t("wars.colDate")}</th>
                <th>{t("wars.colBattle")}</th>
                <th>{t("wars.colType")}</th>
                <th>{t("wars.colResult")}</th>
                <th>{t("wars.attacker")}</th>
                <th>{t("wars.defender")}</th>
                <th class="num">{t("wars.totalLosses")}</th>
              </tr>
            </thead>
            <tbody>
              {#each war.battles as battle}
                <tr
                  class:selected={selectedBattle === battle}
                  onclick={() => (selectedBattle = battle)}
                >
                  <td>{battle.date || "—"}</td>
                  <td>{battle.name || t("wars.unnamed")}</td>
                  <td>{battle.battle_type === "naval" ? t("wars.naval") : t("wars.land")}</td>
                  <td>
                    {battle.result === "yes"
                      ? t("wars.attackerVictory")
                      : battle.result === "no"
                        ? t("wars.defenderVictory")
                        : "—"}
                  </td>
                  <td>
                    <span class="tag" title={battle.attacker.country}>
                      <Flag tag={battle.attacker.country} />
                      {#if onOpenCountry}
                        <button
                          class="tag-link"
                          onclick={(event) => openCountry(event, battle.attacker.country)}
                        >
                          {countryName(context, battle.attacker.country)}
                        </button>
                      {:else}
                        {countryName(context, battle.attacker.country)}
                      {/if}
                      ({formatNumber(battle.attacker.losses)})
                    </span>
                  </td>
                  <td>
                    <span class="tag" title={battle.defender.country}>
                      <Flag tag={battle.defender.country} />
                      {#if onOpenCountry}
                        <button
                          class="tag-link"
                          onclick={(event) => openCountry(event, battle.defender.country)}
                        >
                          {countryName(context, battle.defender.country)}
                        </button>
                      {:else}
                        {countryName(context, battle.defender.country)}
                      {/if}
                      ({formatNumber(battle.defender.losses)})
                    </span>
                  </td>
                  <td class="num">{formatNumber(battle.total_losses)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if selectedBattle}
          {@const b = selectedBattle}
          <div class="battle-detail">
            <div class="battle-detail-head">
              <strong>{b.name || t("wars.unnamed")}</strong>
              <span class="muted">
                {b.date} · {b.battle_type === "naval" ? t("wars.naval") : t("wars.land")} ·
                {t("wars.province", { id: b.location })}
              </span>
            </div>
            <div class="battle-sides">
              {#each [{ role: t("wars.attackerInBattle"), side: b.attacker, warRole: sideLabelForTag(war, b.attacker.country) }, { role: t("wars.defenderInBattle"), side: b.defender, warRole: sideLabelForTag(war, b.defender.country) }] as entry}
                <div class="battle-side">
                  <h4>
                    <Flag tag={entry.side.country} />
                    {#if onOpenCountry && entry.side.country}
                      <button
                        class="tag-link"
                        onclick={(event) => openCountry(event, entry.side.country)}
                      >
                        {countryName(context, entry.side.country)}
                      </button>
                    {:else}
                      {countryName(context, entry.side.country)}
                    {/if}
                    <span class="muted">{t("wars.roleInWar", { role: entry.warRole })}</span>
                  </h4>
                  <p class="muted">
                    {t("wars.battleStats", {
                      leader: entry.side.leader || "—",
                      troops: formatNumber(troopCount(entry.side)),
                      losses: formatNumber(entry.side.losses),
                    })}
                  </p>
                  <ul class="units">
                    {#each unitsOf(entry.side) as unit}
                      <li>
                        <span>{prettyId(unit.unit_type)}</span>
                        <span class="muted">{formatNumber(unit.count)}</span>
                      </li>
                    {:else}
                      <li class="muted">{t("wars.noUnits")}</li>
                    {/each}
                  </ul>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      {:else}
        <p class="muted">{t("wars.noBattles")}</p>
      {/if}
    </section>
  {/if}
</div>

<style>
  .wars {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }
  .toolbar {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    flex-wrap: wrap;
  }
  .toolbar input[type="search"] {
    flex: 1;
    min-width: 200px;
    max-width: 420px;
  }
  .segmented {
    display: inline-flex;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
  }
  .segmented button {
    border: none;
    border-radius: 0;
    background: var(--panel);
    padding: 0.35rem 0.65rem;
    font-size: 0.8rem;
  }
  .segmented button.active {
    background: var(--accent);
    color: #1a1600;
  }
  .toolbar select {
    width: auto;
  }
  .count {
    font-size: 0.8rem;
    margin-left: auto;
  }
  .table-wrap {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: auto;
    max-height: 38vh;
  }
  .detail {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.8rem 0.9rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .detail-head {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .detail-head h2 {
    margin: 0 0 0.25rem;
  }
  .detail-head p {
    margin: 0;
    font-size: 0.85rem;
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }
  .arrow {
    color: var(--muted);
  }
  .head-meta {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.85rem;
  }
  .stat-row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: 0.5rem;
    margin: 0.35rem 0 0.2rem;
  }
  .stat {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.45rem 0.6rem;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }
  .stat strong {
    font-size: 1rem;
  }
  .stat.accent {
    border-color: var(--accent);
  }
  .detail-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 1rem;
  }
  .sides {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.75rem;
  }
  h4 {
    margin: 0 0 0.35rem;
    font-size: 0.82rem;
    color: var(--text);
  }
  .participants {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 0.82rem;
  }
  .participants li {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
  }
  .participants .muted {
    font-size: 0.74rem;
  }
  .tag-link {
    display: inline-flex;
    align-items: center;
    border: none;
    background: transparent;
    padding: 0;
    font-size: inherit;
    color: var(--accent-2);
  }
  .tag-link:hover {
    border-color: transparent;
    text-decoration: underline;
  }
  .goal {
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.4rem 0.55rem;
    margin-bottom: 0.4rem;
    font-size: 0.82rem;
  }
  .goal.original {
    border-color: var(--accent);
  }
  .goal-head {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .goal-line {
    font-size: 0.76rem;
    margin-top: 0.15rem;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.15rem 0.35rem;
  }
  .goal-line .tag {
    color: var(--text);
  }
  .fulfilled {
    font-size: 0.68rem;
    background: rgba(112, 186, 120, 0.2);
    color: #9fe0a8;
    padding: 0.05rem 0.35rem;
    border-radius: 4px;
  }
  .battle-table {
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: auto;
    max-height: 34vh;
  }
  .battle-table table {
    font-size: 0.8rem;
  }
  .battle-detail {
    margin-top: 0.55rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.6rem 0.7rem;
    background: var(--panel-2);
  }
  .battle-detail-head {
    display: flex;
    gap: 0.6rem;
    align-items: baseline;
    flex-wrap: wrap;
    margin-bottom: 0.5rem;
    font-size: 0.85rem;
  }
  .battle-sides {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 0.8rem;
  }
  .battle-side {
    font-size: 0.8rem;
  }
  .battle-side h4 {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .battle-side h4 .muted {
    font-weight: 400;
    font-size: 0.74rem;
  }
  .battle-side p {
    margin: 0 0 0.35rem;
  }
  .units {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 0.15rem 0.6rem;
  }
  .units li {
    display: flex;
    justify-content: space-between;
    gap: 0.4rem;
    border-bottom: 1px dashed var(--border);
    padding: 0.1rem 0;
  }
</style>

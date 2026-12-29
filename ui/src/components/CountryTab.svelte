<script lang="ts">
  import type {
    EconomyContext,
    EconomyCountry,
    War,
    WarContext,
  } from "../lib/types";
  import {
    formatCompact,
    formatMoney,
    formatPerCapita,
    formatPercent,
    productColor,
  } from "../lib/economy";
  import {
    countryName,
    formatNumber,
    prettyId,
    warSideOf,
  } from "../lib/format";
  import { localeTag, popTypeLabel, t } from "../lib/i18n.svelte";
  import { persistViewPrefs, prefs } from "../lib/prefs.svelte";
  import Flag from "./Flag.svelte";
  import ProductIcon from "./ProductIcon.svelte";
  import ResetViewButton from "./ResetViewButton.svelte";

  let {
    context,
    economy,
    economyLoading = false,
    economyError = "",
    tag = "",
    onSelectTag,
    onOpenEvolution,
    onOpenHistory,
    onOpenCompare,
    onOpenEconomy,
    onOpenWars,
    onAnalyzeEconomy,
  }: {
    context: WarContext;
    economy: EconomyContext | null;
    economyLoading?: boolean;
    economyError?: string;
    tag?: string;
    onSelectTag?: (tag: string) => void;
    onOpenEvolution?: (tag: string) => void;
    onOpenHistory?: (tag: string) => void;
    onOpenCompare?: (tag: string) => void;
    onOpenEconomy?: (tag: string) => void;
    onOpenWars?: () => void;
    onAnalyzeEconomy?: () => void;
  } = $props();

  interface CountryOption {
    tag: string;
    name: string;
    rank: number | null;
  }

  interface BreakdownEntry {
    key: string;
    label: string;
    value: number;
    share: number;
  }

  interface TypeEntry {
    key: string;
    label: string;
    count: number;
    share: number;
  }

  interface SectorRow {
    key: string;
    display: string;
    color: string;
    valueAdded: number;
    valueAddedReal: number;
    sold: number;
  }

  interface CountryWarRow {
    war: War;
    side: "attacker" | "defender" | null;
    original: boolean;
    losses: number;
    ownBattles: number;
  }

  let query = $state(prefs.country.query);
  let selected = $state(prefs.country.selectedTag);
  let appliedPropTag = "";

  const economyByTag = $derived(
    new Map<string, EconomyCountry>((economy?.countries ?? []).map((c) => [c.tag, c])),
  );

  const options = $derived.by((): CountryOption[] => {
    const tags = new Set<string>();
    for (const c of economy?.countries ?? []) tags.add(c.tag);
    for (const countryTag of Object.keys(context.countries)) tags.add(countryTag);
    for (const war of context.wars) {
      if (war.original_attacker) tags.add(war.original_attacker);
      if (war.original_defender) tags.add(war.original_defender);
      for (const joined of war.joined_countries) {
        if (joined.tag) tags.add(joined.tag);
      }
      for (const battle of war.battles) {
        if (battle.attacker.country) tags.add(battle.attacker.country);
        if (battle.defender.country) tags.add(battle.defender.country);
      }
    }
    const list = [...tags]
      .filter((countryTag) => countryTag.length > 0)
      .map((countryTag) => {
        const eco = economyByTag.get(countryTag);
        return {
          tag: countryTag,
          name: eco?.name || context.countries[countryTag]?.name || countryTag,
          rank: eco?.rank ?? null,
        };
      });
    list.sort((a, b) => {
      if (a.rank !== null && b.rank !== null) {
        return a.rank - b.rank || a.tag.localeCompare(b.tag);
      }
      if (a.rank !== null) return -1;
      if (b.rank !== null) return 1;
      return a.name.localeCompare(b.name, localeTag()) || a.tag.localeCompare(b.tag);
    });
    return list;
  });

  $effect(() => {
    const preferred = tag.trim();
    if (preferred && preferred !== appliedPropTag) {
      appliedPropTag = preferred;
      if (options.some((option) => option.tag === preferred)) {
        selected = preferred;
      }
    }
  });

  $effect(() => {
    if (options.length === 0) {
      if (selected) selected = "";
      return;
    }
    if (options.some((option) => option.tag === selected)) return;
    const player = context.metadata.player;
    selected = options.some((option) => option.tag === player)
      ? player
      : options[0].tag;
  });

  $effect(() => {
    prefs.country.query = query;
    prefs.country.selectedTag = selected;
    persistViewPrefs();
  });

  function resetView() {
    query = "";
    const player = context.metadata.player;
    const fallback = options.some((option) => option.tag === player)
      ? player
      : (options[0]?.tag ?? "");
    selected = fallback;
    if (fallback) onSelectTag?.(fallback);
  }

  function matchesQuery(option: CountryOption, q: string): boolean {
    const eco = economyByTag.get(option.tag);
    return [
      option.tag,
      option.name,
      eco?.government ?? "",
      eco?.capital ?? "",
      context.countries[option.tag]?.government ?? "",
    ]
      .join(" ")
      .toLowerCase()
      .includes(q);
  }

  const filteredOptions = $derived.by((): CountryOption[] => {
    const q = query.trim().toLowerCase();
    if (!q) return options;
    return options.filter(
      (option) => option.tag === selected || matchesQuery(option, q),
    );
  });

  const matchCount = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return options.length;
    return options.filter((option) => matchesQuery(option, q)).length;
  });

  const searchEmpty = $derived(query.trim().length > 0 && matchCount === 0);

  function choose(nextTag: string) {
    if (!nextTag) return;
    selected = nextTag;
    query = "";
    onSelectTag?.(nextTag);
  }

  function chooseMaybe(nextTag: string | null | undefined) {
    if (nextTag) choose(nextTag);
  }

  function onSelectChange(event: Event) {
    choose((event.currentTarget as HTMLSelectElement).value);
  }

  const selectedOption = $derived(
    options.find((option) => option.tag === selected) ?? null,
  );
  const eco = $derived(economyByTag.get(selected) ?? null);
  const warInfo = $derived(context.countries[selected] ?? null);
  const displayName = $derived(eco?.name || warInfo?.name || selected);
  const government = $derived(eco?.government || warInfo?.government || "");
  const rankTotal = $derived(economy?.countries.length ?? options.length);

  function labelForTag(countryTag: string | null | undefined): string {
    if (!countryTag) return "—";
    return (
      economyByTag.get(countryTag)?.name ||
      context.countries[countryTag]?.name ||
      countryTag
    );
  }

  function breakdownEntries(
    record: Record<string, number> | undefined,
    labeler: (key: string) => string,
    total: number,
  ): BreakdownEntry[] {
    if (!record) return [];
    const sum = Object.values(record).reduce(
      (acc, value) => acc + Math.max(0, value),
      0,
    );
    const denominator = total > 0 ? total : sum;
    return Object.entries(record)
      .filter(([, value]) => value > 0)
      .map(([key, value]) => ({
        key,
        label: labeler(key),
        value,
        share: denominator > 0 ? (value / denominator) * 100 : 0,
      }))
      .sort(
        (a, b) =>
          b.value - a.value || a.label.localeCompare(b.label, localeTag()),
      );
  }

  function typeEntries(record: Record<string, number> | undefined): TypeEntry[] {
    if (!record) return [];
    const sum = Object.values(record).reduce(
      (acc, value) => acc + Math.max(0, value),
      0,
    );
    return Object.entries(record)
      .filter(([, value]) => value > 0)
      .map(([key, value]) => ({
        key,
        label: prettyId(key),
        count: value,
        share: sum > 0 ? (value / sum) * 100 : 0,
      }))
      .sort(
        (a, b) =>
          b.count - a.count || a.label.localeCompare(b.label, localeTag()),
      );
  }

  const cultures = $derived(
    eco
      ? breakdownEntries(
          eco.society.cultures,
          (key) => economy?.cultureNames?.[key] || prettyId(key),
          eco.population,
        )
      : [],
  );
  const religions = $derived(
    eco
      ? breakdownEntries(
          eco.society.religions,
          (key) => economy?.religionNames?.[key] || prettyId(key),
          eco.population,
        )
      : [],
  );
  const popTypes = $derived(
    eco
      ? breakdownEntries(
          eco.society.popTypes,
          (key) => popTypeLabel(key),
          eco.population,
        )
      : [],
  );
  const hasSocietyData = $derived(
    cultures.length > 0 || religions.length > 0 || popTypes.length > 0,
  );

  const armyTypes = $derived(eco ? typeEntries(eco.military.armyTypes) : []);
  const navyTypes = $derived(eco ? typeEntries(eco.military.navyTypes) : []);

  const productsByName = $derived(
    new Map((economy?.products ?? []).map((product) => [product.name, product])),
  );

  const topSectors = $derived.by((): SectorRow[] => {
    if (!eco) return [];
    const rows: SectorRow[] = [];
    for (const [key, storage] of Object.entries(eco.storage)) {
      const product = productsByName.get(key);
      const valueAdded = storage.valueAdded;
      if (
        valueAdded === 0 &&
        storage.sold <= 0 &&
        storage.totalSupply <= 0 &&
        storage.bought <= 0
      ) {
        continue;
      }
      rows.push({
        key,
        display: product?.displayName ?? prettyId(key),
        color: product ? productColor(product) : "#8a93a3",
        valueAdded,
        valueAddedReal: storage.valueAddedReal,
        sold: storage.sold,
      });
    }
    rows.sort((a, b) => b.valueAdded - a.valueAdded || b.sold - a.sold);
    return rows.slice(0, 8);
  });
  const topSectorMax = $derived(Math.max(1, ...topSectors.map((row) => row.valueAdded)));
  const activitySectors = $derived.by(() => {
    if (!eco) return [];
    const sectors = eco.gdpSectors;
    return [
      { key: "rgo", label: t("economy.sector.rgo"), ...sectors.rgo },
      { key: "factory", label: t("economy.sector.factory"), ...sectors.factory },
      { key: "artisan", label: t("economy.sector.artisan"), ...sectors.artisan },
    ];
  });
  function sectorShare(value: number, total: number): number {
    return total > 0 ? (value / total) * 100 : 0;
  }

  const sphere = $derived(
    economy && selected
      ? (economy.spheres.find((entry) => entry.leader === selected) ?? null)
      : null,
  );
  const sphereMembers = $derived.by((): EconomyCountry[] => {
    if (!sphere) return [];
    return sphere.members
      .map((memberTag) => economyByTag.get(memberTag))
      .filter((country): country is EconomyCountry => !!country);
  });
  const hasRelations = $derived(
    !!(sphere || eco?.sphereLeader || eco?.puppetOf || eco?.substateOf),
  );
  const populationShare = $derived(
    eco && economy && economy.summary.totalPopulation > 0
      ? (eco.population / economy.summary.totalPopulation) * 100
      : null,
  );

  function involvesCountry(war: War, countryTag: string): boolean {
    if (!countryTag) return false;
    if (
      war.original_attacker === countryTag ||
      war.original_defender === countryTag ||
      war.attacker === countryTag ||
      war.defender === countryTag
    ) {
      return true;
    }
    if (war.joined_countries.some((country) => country.tag === countryTag)) {
      return true;
    }
    if (
      war.war_goals.some(
        (goal) =>
          goal.actor === countryTag ||
          goal.receiver === countryTag ||
          goal.country === countryTag,
      )
    ) {
      return true;
    }
    const original = war.original_wargoal;
    if (
      original &&
      (original.actor === countryTag ||
        original.receiver === countryTag ||
        original.country === countryTag)
    ) {
      return true;
    }
    return war.battles.some(
      (battle) =>
        battle.attacker.country === countryTag ||
        battle.defender.country === countryTag,
    );
  }

  function countryLosses(war: War, countryTag: string): number {
    let total = 0;
    for (const battle of war.battles) {
      if (battle.attacker.country === countryTag) total += battle.attacker.losses;
      if (battle.defender.country === countryTag) total += battle.defender.losses;
    }
    return total;
  }

  function countryBattles(war: War, countryTag: string): number {
    return war.battles.filter(
      (battle) =>
        battle.attacker.country === countryTag ||
        battle.defender.country === countryTag,
    ).length;
  }

  const countryWars = $derived.by((): CountryWarRow[] => {
    if (!selected) return [];
    return context.wars
      .filter((war) => involvesCountry(war, selected))
      .map((war) => ({
        war,
        side: warSideOf(war, selected),
        original:
          war.original_attacker === selected ||
          war.original_defender === selected,
        losses: countryLosses(war, selected),
        ownBattles: countryBattles(war, selected),
      }))
      .sort((a, b) => {
        if (a.war.active !== b.war.active) return a.war.active ? -1 : 1;
        return (b.war.start_date || "").localeCompare(a.war.start_date || "");
      });
  });
  const activeWarCount = $derived(
    countryWars.filter((row) => row.war.active).length,
  );

  function barWidth(value: number, max: number): string {
    if (!(value > 0) || !(max > 0)) return "0%";
    return `${Math.max(2, Math.min(100, (value / max) * 100))}%`;
  }

  function fixed(n: number, digits = 2): string {
    if (!Number.isFinite(n)) return "-";
    return n.toLocaleString(localeTag(), { maximumFractionDigits: digits });
  }
</script>

<div class="country">
  <div class="head-row">
    <div>
      <h2>{t("country.title")}</h2>
      <p class="muted small">{t("country.intro")}</p>
    </div>
    <div class="head-actions">
      <ResetViewButton onreset={resetView} />
    </div>
  </div>

  <section class="panel selector-panel">
    <div class="selector-row">
      <label class="search-field">
        <span class="muted small">{t("country.selector.label")}</span>
        <input
          type="search"
          placeholder={t("country.selector.searchPlaceholder")}
          bind:value={query}
          aria-label={t("country.selector.searchAria")}
        />
      </label>
      <label class="select-field">
        <span class="muted small">
          {t("country.selector.count", {
            shown: matchCount,
            total: options.length,
          })}
        </span>
        <select
          value={selected}
          onchange={onSelectChange}
          aria-label={t("country.selector.selectAria")}
        >
          {#each filteredOptions as option (option.tag)}
            <option value={option.tag}>
              {option.name}{#if option.name !== option.tag} ({option.tag}){/if}{#if option.rank !== null} · #{option.rank}{/if}
            </option>
          {/each}
        </select>
      </label>
      {#if context.metadata.player}
        <button
          class="secondary player-button"
          class:active={selected === context.metadata.player}
          onclick={() => chooseMaybe(context.metadata.player)}
        >
          <Flag tag={context.metadata.player} width={18} />
          {t("country.selector.player")}: {labelForTag(context.metadata.player)}
        </button>
      {/if}
    </div>
    {#if searchEmpty}
      <p class="muted small search-hint">{t("country.selector.noMatch")}</p>
    {/if}
  </section>

  {#if !selectedOption && !eco && !warInfo}
    <div class="panel empty-panel">
      <h3>{t("country.emptyTitle")}</h3>
      <p class="muted">{t("country.emptyBody")}</p>
    </div>
  {:else}
    <section class="panel profile-head">
      <div class="profile-title">
        <Flag tag={selected} width={54} />
        <div>
          <h2 class="with-flag">
            <span>{displayName}</span>
            {#if displayName !== selected}
              <small class="muted code">{selected}</small>
            {/if}
            {#if eco?.rank}
              <span class="badge">#{eco.rank}</span>
            {/if}
            {#if selected === context.metadata.player}
              <span class="badge active">{t("economy.playerCountryBadge")}</span>
            {/if}
            {#if eco?.puppetOf}
              <span class="badge puppet">
                {t("country.relations.puppetOf", {
                  country: labelForTag(eco.puppetOf),
                })}
              </span>
            {/if}
            {#if eco?.substateOf}
              <span class="badge substate">
                {t("country.relations.substateOf", {
                  country: labelForTag(eco.substateOf),
                })}
              </span>
            {/if}
            {#if sphere}
              <span class="badge sphere">{t("economy.sphereLeader")}</span>
            {/if}
          </h2>
          <div class="meta-grid">
            <div>
              <span class="muted">{t("country.government")}</span>
              <strong>
                {prettyId(government) || t("economy.unknownGovernment")}
              </strong>
            </div>
            <div>
              <span class="muted">{t("country.capital")}</span>
              <strong>
                {eco?.capital || t("country.unknownCapital")}
              </strong>
            </div>
            {#if eco}
              <div>
                <span class="muted">{t("country.rank")}</span>
                <strong>
                  {t("country.rankValue", {
                    rank: eco.rank,
                    total: rankTotal,
                  })}
                </strong>
              </div>
            {/if}
          </div>
        </div>
      </div>
      <div class="head-actions">
        {#if onOpenEvolution}
          <button class="secondary" onclick={() => onOpenEvolution(selected)}>
            {t("country.openEvolution")} →
          </button>
        {/if}
        {#if onOpenHistory}
          <button class="secondary" onclick={() => onOpenHistory(selected)}>
            {t("country.openHistory")} → 
          </button>
        {/if}
        {#if onOpenCompare}
          <button class="secondary" onclick={() => onOpenCompare(selected)}>
            {t("country.openCompare")} →
          </button>
        {/if}
        {#if economy && onOpenEconomy}
          <button class="secondary" onclick={() => onOpenEconomy(selected)}>
            {t("country.openEconomy")} →
          </button>
        {/if}
        {#if onOpenWars}
          <button class="secondary" onclick={onOpenWars}>
            {t("country.openWars")} →
          </button>
        {/if}
      </div>
    </section>

    {#if !economy}
      <section class="panel notice-panel">
        {#if economyLoading}
          <p class="muted">{t("country.economyLoading")}</p>
        {:else}
          <strong>{t("country.noEconomyTitle")}</strong>
          <p class="muted">{t("country.noEconomyBody")}</p>
          {#if economyError}
            <p class="banner error">
              {t("country.economyError", { error: economyError })}
            </p>
          {/if}
          {#if onAnalyzeEconomy}
            <div>
              <button class="primary" onclick={onAnalyzeEconomy}>
                {t("app.analyzeEconomy")}
              </button>
            </div>
          {/if}
        {/if}
      </section>
    {/if}

    {#if eco}
      <section class="panel">
        <div class="panel-head">
          <h3>{t("country.overview")}</h3>
        </div>
        <div class="stat-row">
          <div class="stat accent">
            <span class="muted">{t("economy.gdp")}</span>
            <strong>{formatMoney(eco.gdp)}</strong>
            <small class="muted">
              {t("economy.ofWorldGdp", {
                share: formatPercent(eco.gdpPart, 2),
              })}
            </small>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.gdpReal")}</span>
            <strong>{formatMoney(eco.gdpReal)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.gdpDeflator")}</span>
            <strong>{eco.gdpDeflator.toLocaleString(localeTag(), { maximumFractionDigits: 1 })}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.gdpPerCapita")}</span>
            <strong>{formatPerCapita(eco.gdpPerCapita)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.stat.gdpRealPerCapita")}</span>
            <strong>{formatPerCapita(eco.gdpRealPerCapita)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.population")}</span>
            <strong>{formatCompact(eco.population)}</strong>
            {#if populationShare !== null}
              <small class="muted">
                {t("economy.ofWorldPopulation", {
                  share: formatPercent(populationShare),
                })}
              </small>
            {/if}
          </div>
          <div class="stat">
            <span class="muted">{t("economy.summary.exports")}</span>
            <strong>{formatMoney(eco.exported)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.summary.imports")}</span>
            <strong>{formatMoney(eco.imported)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.summary.goldIncome")}</span>
            <strong>{formatMoney(eco.goldIncome)}</strong>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.army")}</span>
            <strong>
              {t("economy.brigadesCount", {
                n: formatNumber(eco.military.armyBrigades),
              })}
            </strong>
            <small class="muted">
              {t("economy.menCount", {
                n: formatCompact(eco.military.armyStrength),
              })}
            </small>
          </div>
          <div class="stat">
            <span class="muted">{t("economy.navy")}</span>
            <strong>
              {t("economy.shipsCount", {
                n: formatNumber(eco.military.navyShips),
              })}
            </strong>
            <small class="muted">
              {t("economy.navalStrength", {
                n: formatCompact(eco.military.navyStrength),
              })}
            </small>
          </div>
        </div>
      </section>

      <div class="two-col">
        <section class="panel">
          <div class="panel-head">
            <h3>{t("country.society")}</h3>
          </div>
          {#if hasSocietyData}
            <div class="stat-row compact">
              <div class="stat">
                <span class="muted">{t("country.society.literacy")}</span>
                <strong>{formatPercent(eco.society.literacy * 100)}</strong>
              </div>
              <div class="stat">
                <span class="muted">{t("country.society.militancy")}</span>
                <strong>
                  {t("country.society.valueOfTen", {
                    value: fixed(eco.society.militancy),
                  })}
                </strong>
              </div>
              <div class="stat">
                <span class="muted">{t("country.society.consciousness")}</span>
                <strong>
                  {t("country.society.valueOfTen", {
                    value: fixed(eco.society.consciousness),
                  })}
                </strong>
              </div>
            </div>
            <div class="breakdown-grid">
              <div>
                <h4>{t("country.society.cultures")}</h4>
                <div class="bar-list">
                  {#each cultures as entry (entry.key)}
                    <div class="bar-row static">
                      <div class="bar-label">
                        <span class="breakdown-label" title={entry.label}>
                          {entry.label}
                        </span>
                        <span class="muted">
                          {formatCompact(entry.value)} · {formatPercent(entry.share)}
                        </span>
                      </div>
                      <div class="bar">
                        <span style={`width:${barWidth(entry.value, cultures[0]?.value ?? 1)}`}></span>
                      </div>
                    </div>
                  {:else}
                    <p class="muted small">{t("country.society.empty")}</p>
                  {/each}
                </div>
              </div>
              <div>
                <h4>{t("country.society.religions")}</h4>
                <div class="bar-list">
                  {#each religions as entry (entry.key)}
                    <div class="bar-row static">
                      <div class="bar-label">
                        <span class="breakdown-label" title={entry.label}>
                          {entry.label}
                        </span>
                        <span class="muted">
                          {formatCompact(entry.value)} · {formatPercent(entry.share)}
                        </span>
                      </div>
                      <div class="bar alt">
                        <span style={`width:${barWidth(entry.value, religions[0]?.value ?? 1)}`}></span>
                      </div>
                    </div>
                  {:else}
                    <p class="muted small">{t("country.society.empty")}</p>
                  {/each}
                </div>
              </div>
              <div>
                <h4>{t("country.society.popTypes")}</h4>
                <div class="bar-list">
                  {#each popTypes as entry (entry.key)}
                    <div class="bar-row static">
                      <div class="bar-label">
                        <span class="breakdown-label" title={entry.label}>
                          {entry.label}
                        </span>
                        <span class="muted">
                          {formatCompact(entry.value)} · {formatPercent(entry.share)}
                        </span>
                      </div>
                      <div class="bar">
                        <span style={`width:${barWidth(entry.value, popTypes[0]?.value ?? 1)}`}></span>
                      </div>
                    </div>
                  {:else}
                    <p class="muted small">{t("country.society.empty")}</p>
                  {/each}
                </div>
              </div>
            </div>
          {:else}
            <p class="muted">{t("country.society.empty")}</p>
          {/if}
        </section>

        <section class="panel">
          <div class="panel-head">
            <h3>{t("country.military")}</h3>
          </div>
          <div class="stat-row compact">
            <div class="stat">
              <span class="muted">{t("economy.army")}</span>
              <strong>
                {t("economy.brigadesCount", {
                  n: formatNumber(eco.military.armyBrigades),
                })}
              </strong>
            </div>
            <div class="stat">
              <span class="muted">{t("country.military.armyMen")}</span>
              <strong>{formatCompact(eco.military.armyStrength)}</strong>
            </div>
            <div class="stat">
              <span class="muted">{t("economy.navy")}</span>
              <strong>
                {t("economy.shipsCount", {
                  n: formatNumber(eco.military.navyShips),
                })}
              </strong>
            </div>
            <div class="stat">
              <span class="muted">{t("country.military.navalStrength")}</span>
              <strong>{formatCompact(eco.military.navyStrength)}</strong>
            </div>
          </div>
          <div class="breakdown-grid two">
            <div>
              <h4>{t("country.military.armyTypes")}</h4>
              <div class="type-list">
                {#each armyTypes as entry (entry.key)}
                  <div class="type-row">
                    <span class="breakdown-label" title={entry.label}>
                      {entry.label}
                    </span>
                    <span class="muted">
                      {formatNumber(entry.count)} · {formatPercent(entry.share)}
                    </span>
                  </div>
                {:else}
                  <p class="muted small">{t("country.military.noTypes")}</p>
                {/each}
              </div>
            </div>
            <div>
              <h4>{t("country.military.navyTypes")}</h4>
              <div class="type-list">
                {#each navyTypes as entry (entry.key)}
                  <div class="type-row">
                    <span class="breakdown-label" title={entry.label}>
                      {entry.label}
                    </span>
                    <span class="muted">
                      {formatNumber(entry.count)} · {formatPercent(entry.share)}
                    </span>
                  </div>
                {:else}
                  <p class="muted small">{t("country.military.noTypes")}</p>
                {/each}
              </div>
            </div>
          </div>
        </section>
      </div>

      <section class="panel">
        <div class="panel-head">
          <h3>{t("country.relations")}</h3>
        </div>
        {#if !hasRelations}
          <p class="muted">{t("country.relations.independent")}</p>
        {:else}
          <div class="relation-list">
            {#if eco.sphereLeader}
              <button
                class="relation-card clickable"
                onclick={() => chooseMaybe(eco.sphereLeader)}
                title={t("country.openProfileAria", {
                  country: labelForTag(eco.sphereLeader),
                })}
              >
                <span class="muted small">
                  {t("country.relations.sphereMember", {
                    country: labelForTag(eco.sphereLeader),
                  })}
                </span>
                <span class="tag">
                  <Flag tag={eco.sphereLeader} width={22} />
                  <strong>{labelForTag(eco.sphereLeader)}</strong>
                  <small class="muted code">{eco.sphereLeader}</small>
                </span>
              </button>
            {/if}
            {#if eco.puppetOf}
              <button
                class="relation-card clickable"
                onclick={() => chooseMaybe(eco.puppetOf)}
                title={t("country.openProfileAria", {
                  country: labelForTag(eco.puppetOf),
                })}
              >
                <span class="muted small">
                  {t("country.relations.puppetOf", {
                    country: labelForTag(eco.puppetOf),
                  })}
                </span>
                <span class="tag">
                  <Flag tag={eco.puppetOf} width={22} />
                  <strong>{labelForTag(eco.puppetOf)}</strong>
                  <small class="muted code">{eco.puppetOf}</small>
                </span>
              </button>
            {/if}
            {#if eco.substateOf}
              <button
                class="relation-card clickable"
                onclick={() => chooseMaybe(eco.substateOf)}
                title={t("country.openProfileAria", {
                  country: labelForTag(eco.substateOf),
                })}
              >
                <span class="muted small">
                  {t("country.relations.substateOf", {
                    country: labelForTag(eco.substateOf),
                  })}
                </span>
                <span class="tag">
                  <Flag tag={eco.substateOf} width={22} />
                  <strong>{labelForTag(eco.substateOf)}</strong>
                  <small class="muted code">{eco.substateOf}</small>
                </span>
              </button>
            {/if}
            {#if sphere}
              <div class="relation-card static">
                <span class="muted small">
                  {t("country.relations.sphereLeader")} · {t(
                    "country.relations.sphereGdp",
                  )}: {formatMoney(sphere.gdp)}
                </span>
                {#if sphereMembers.length > 0}
                  <span class="muted small">
                    {t("country.relations.sphereMembers", {
                      n: sphereMembers.length,
                    })}
                  </span>
                  <div class="member-chips">
                    {#each sphereMembers as member (member.tag)}
                      <button
                        class="chip"
                        onclick={() => choose(member.tag)}
                        title={t("country.openProfileAria", {
                          country: member.name || member.tag,
                        })}
                      >
                        <Flag tag={member.tag} width={18} />
                        <span>{member.name || member.tag}</span>
                      </button>
                    {/each}
                  </div>
                {:else}
                  <span class="muted small">
                    {t("country.relations.sphereNoMembers")}
                  </span>
                {/if}
              </div>
            {/if}
          </div>
        {/if}
      </section>

      <section class="panel">
        <div class="panel-head">
          <h3>{t("country.economy")}</h3>
        </div>
        <div class="detail-grid">
          <div>
            <h4>{t("country.economy.mainSectors")}</h4>
            <div class="bar-list">
              {#each topSectors as row (row.key)}
                <div class="bar-row static">
                  <div class="bar-label">
                    <span class="tag" title={row.display}>
                      <ProductIcon name={row.key} color={row.color} />
                      <span class="sector-name">{row.display}</span>
                    </span>
                    <span class="muted" title={`${t("economy.colValueAddedReal")}: ${formatMoney(row.valueAddedReal)}`}>
                      {formatMoney(row.valueAdded)}
                    </span>
                  </div>
                  <div class="bar">
                    <span style={`width:${barWidth(row.valueAdded, topSectorMax)}`}></span>
                  </div>
                </div>
              {:else}
                <p class="muted">{t("country.economy.noSectors")}</p>
              {/each}
            </div>
          </div>
          <div>
            <h4>{t("economy.sectors.title")}</h4>
            <div class="mini-stats">
              {#each activitySectors as sector (sector.key)}
                <div>
                  <span class="muted">{sector.label}</span>
                  <strong>{formatMoney(sector.nominal)}</strong>
                  <small class="muted">
                    {t("economy.sectors.realShare", {
                      real: formatMoney(sector.real),
                      share: formatPercent(sectorShare(sector.nominal, eco.gdp)),
                    })}
                  </small>
                </div>
              {/each}
            </div>
            <h4>{t("economy.countryDetail.breakdown")}</h4>
            <div class="mini-stats">
              <div>
                <span class="muted">{t("economy.stat.soldProduction")}</span>
                <strong>{formatMoney(eco.sold)}</strong>
              </div>
              <div>
                <span class="muted">{t("economy.stat.purchases")}</span>
                <strong>{formatMoney(eco.bought)}</strong>
              </div>
              <div>
                <span class="muted">{t("economy.stat.employmentRgo")}</span>
                <strong>
                  {formatCompact(eco.employmentRgo)} / {formatCompact(
                    eco.workforceRgo,
                  )}
                </strong>
                <small class="muted">
                  {t("economy.stat.unemployment", {
                    share: formatPercent(eco.unemploymentRgo),
                  })}
                </small>
              </div>
              <div>
                <span class="muted">{t("economy.stat.employmentFactory")}</span>
                <strong>
                  {formatCompact(eco.employmentFactory)} / {formatCompact(
                    eco.workforceFactory,
                  )}
                </strong>
                <small class="muted">
                  {t("economy.stat.unemployment", {
                    share: formatPercent(eco.unemploymentFactory),
                  })}
                </small>
              </div>
            </div>
          </div>
        </div>
      </section>
    {/if}

    <section class="panel">
      <div class="panel-head">
        <h3>{t("country.wars")}</h3>
        <div class="wars-head-meta">
          <span class="muted small">
            {t("country.wars.meta", {
              active: activeWarCount,
              total: countryWars.length,
            })}
          </span>
          {#if onOpenWars}
            <button class="link" onclick={onOpenWars}>
              {t("country.openWars")} →
            </button>
          {/if}
        </div>
      </div>
      {#each countryWars as row (row.war.name + row.war.start_date + row.war.original_attacker)}
        <div class="war-row">
          <div class="war-main">
            <span class="badge" class:active={row.war.active}>
              {row.war.active ? t("wars.active") : t("wars.past")}
            </span>
            <strong>{row.war.name}</strong>
            {#if row.side}
              <span
                class={`badge ${row.side === "attacker" ? "side-attacker" : "side-defender"}`}
              >
                {row.side === "attacker"
                  ? t("country.wars.attacker")
                  : t("country.wars.defender")}
              </span>
            {:else}
              <span class="badge">{t("country.wars.noSide")}</span>
            {/if}
            {#if row.original}
              <span class="badge original">{t("country.wars.original")}</span>
            {/if}
          </div>
          <div class="war-meta muted small">
            <span>
              {row.war.start_date || "—"} → {row.war.end_date ||
                (row.war.active ? t("wars.ongoing") : "—")}
            </span>
            <span>{prettyId(row.war.casus_belli)}</span>
            <span>
              {t("country.wars.battles", { n: row.ownBattles })}
            </span>
            <span>
              {t("country.wars.losses", {
                n: formatNumber(row.losses),
              })}
            </span>
          </div>
          <div class="war-participants muted small">
            <span class="tag">
              <Flag tag={row.war.original_attacker} width={18} />
              {countryName(context, row.war.original_attacker)}
            </span>
            <span>vs</span>
            <span class="tag">
              <Flag tag={row.war.original_defender} width={18} />
              {countryName(context, row.war.original_defender)}
            </span>
          </div>
        </div>
      {:else}
        <p class="muted">{t("country.wars.none")}</p>
      {/each}
    </section>
  {/if}
</div>

<style>
  .country {
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }
  .head-row {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .head-row h2 {
    margin: 0 0 0.2rem;
    font-size: 1.05rem;
  }
  .head-row p {
    margin: 0;
  }
  .small {
    font-size: 0.75rem;
  }
  .panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.75rem 0.9rem;
    min-width: 0;
  }
  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.35rem;
    flex-wrap: wrap;
  }
  .panel-head h3 {
    margin: 0;
    font-size: 0.9rem;
  }
  .selector-panel {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .selector-row {
    display: flex;
    gap: 0.6rem;
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .search-field,
  .select-field {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    min-width: 0;
  }
  .search-field {
    flex: 1;
    min-width: 200px;
    max-width: 360px;
  }
  .select-field {
    flex: 1;
    min-width: 240px;
    max-width: 500px;
  }
  .search-field input,
  .select-field select {
    width: 100%;
  }
  .player-button {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
  }
  .player-button.active {
    border-color: var(--accent);
  }
  .search-hint {
    margin: 0;
  }
  .empty-panel {
    text-align: center;
    padding: 1.2rem;
  }
  .profile-head {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .profile-title {
    display: flex;
    gap: 0.7rem;
    align-items: flex-start;
    min-width: 0;
  }
  .profile-title h2 {
    margin: 0 0 0.35rem;
    font-size: 1.15rem;
  }
  .with-flag {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
  }
  .code {
    font-size: 0.68rem;
    font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  }
  .meta-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: 0.5rem 1rem;
  }
  .meta-grid > div {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    font-size: 0.78rem;
  }
  .meta-grid strong {
    font-size: 0.86rem;
  }
  .head-actions {
    display: flex;
    gap: 0.4rem;
    flex-wrap: wrap;
  }
  .notice-panel {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .notice-panel p {
    margin: 0;
  }
  .banner {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.45rem 0.7rem;
    font-size: 0.82rem;
  }
  .banner.error {
    border-color: var(--danger);
    color: #ffb4a8;
  }
  .stat-row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(145px, 1fr));
    gap: 0.45rem;
    margin-top: 0.25rem;
  }
  .stat-row.compact {
    grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
  }
  .stat {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.42rem 0.55rem;
    display: flex;
    flex-direction: column;
    gap: 0.12rem;
    min-width: 0;
  }
  .stat.accent {
    border-color: var(--accent);
  }
  .stat strong {
    font-size: 0.92rem;
  }
  .stat small {
    font-size: 0.68rem;
  }
  .two-col {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(330px, 1fr));
    gap: 0.65rem;
  }
  .breakdown-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
    gap: 0.7rem;
    margin-top: 0.55rem;
  }
  .breakdown-grid.two {
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  }
  h4 {
    margin: 0 0 0.25rem;
    font-size: 0.8rem;
    color: var(--text);
  }
  .bar-list {
    display: flex;
    flex-direction: column;
    margin-top: 0.25rem;
  }
  .bar-row {
    display: flex;
    flex-direction: column;
    gap: 0.18rem;
    padding: 0.25rem 0;
    font-size: 0.78rem;
  }
  .bar-label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
  }
  .bar-label .tag {
    min-width: 0;
  }
  .breakdown-label,
  .sector-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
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
    background: linear-gradient(90deg, var(--accent), #e8c557);
    border-radius: 3px;
  }
  .bar.alt span {
    background: linear-gradient(90deg, var(--accent-2), #a9d3ef);
  }
  .type-list {
    display: flex;
    flex-direction: column;
    margin-top: 0.25rem;
  }
  .type-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    padding: 0.25rem 0;
    border-bottom: 1px solid var(--border);
    font-size: 0.78rem;
  }
  .type-row:last-child {
    border-bottom: none;
  }
  .relation-list {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 0.55rem;
  }
  .relation-card {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.55rem 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    align-items: flex-start;
    text-align: left;
  }
  .relation-card.clickable:hover {
    border-color: var(--accent);
  }
  .relation-card.static {
    cursor: default;
  }
  .member-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.18rem 0.45rem;
    font-size: 0.74rem;
    border-radius: 999px;
  }
  .detail-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 0.9rem;
  }
  .mini-stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 0.45rem;
    margin-top: 0.25rem;
  }
  .mini-stats > div {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.42rem 0.55rem;
    display: flex;
    flex-direction: column;
    gap: 0.12rem;
    font-size: 0.76rem;
  }
  .mini-stats strong {
    font-size: 0.86rem;
  }
  .mini-stats small {
    font-size: 0.68rem;
  }
  .wars-head-meta {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    flex-wrap: wrap;
  }
  .link {
    border: none;
    background: transparent;
    color: var(--accent-2);
    padding: 0;
    font-size: 0.8rem;
  }
  .war-row {
    padding: 0.5rem 0;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .war-main {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    flex-wrap: wrap;
    font-size: 0.84rem;
  }
  .war-meta,
  .war-participants {
    display: flex;
    gap: 0.65rem;
    flex-wrap: wrap;
    font-size: 0.74rem;
  }
  .badge.sphere {
    background: rgba(127, 179, 213, 0.22);
    color: #a9d3ef;
  }
  .badge.puppet {
    background: rgba(210, 106, 92, 0.25);
    color: #ffb4a8;
  }
  .badge.substate {
    background: rgba(201, 162, 39, 0.22);
    color: #e8c557;
  }
  .badge.side-attacker {
    background: rgba(127, 179, 213, 0.22);
    color: #a9d3ef;
  }
  .badge.side-defender {
    background: rgba(224, 122, 95, 0.22);
    color: #f2b8a6;
  }
  .badge.original {
    background: rgba(201, 162, 39, 0.22);
    color: #e8c557;
  }
</style>

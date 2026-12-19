export interface SaveMetadata {
  date: string;
  player: string;
  start_date: string;
}

export interface Unit {
  unit_type: string;
  count: number;
}

export interface BattleSide {
  country: string;
  leader: string;
  units: Unit[];
  losses: number;
}

export interface Battle {
  date: string;
  name: string;
  location: number;
  result: "yes" | "no" | null;
  battle_type: "land" | "naval";
  attacker: BattleSide;
  defender: BattleSide;
  total_losses: number;
}

export interface JoinedCountry {
  tag: string;
  side: "attacker" | "defender";
  start_date: string;
  end_date: string;
}

export interface WarGoal {
  state_province_id: number;
  casus_belli: string;
  country: string;
  actor: string;
  receiver: string;
  date: string;
  score: number;
  change: number;
  fulfilled: boolean;
}

export interface War {
  name: string;
  active: boolean;
  original_attacker: string;
  original_defender: string;
  attacker: string;
  defender: string;
  action: string;
  start_date: string;
  end_date: string;
  casus_belli: string;
  original_wargoal: WarGoal;
  joined_countries: JoinedCountry[];
  battles: Battle[];
  war_goals: WarGoal[];
}

export interface WarReport {
  metadata: SaveMetadata;
  wars: War[];
}

export interface CountryInfo {
  tag: string;
  name: string;
  government: string;
  /** True when a mod or game folder provides a flag file for this tag. */
  has_flag: boolean;
}

export interface WarContext {
  metadata: SaveMetadata;
  wars: War[];
  countries: Record<string, CountryInfo>;
  mods: string[];
  save_mod: string | null;
}

/** Per-country market figures for one product (pieces, not pounds). */
export interface ProductStorageInfo {
  totalSupply: number;
  sold: number;
  bought: number;
  exported: number;
  imported: number;
  gdp: number;
  soldDomestic: number;
  maxDemand: number;
}

export interface EconomyCountry {
  tag: string;
  name: string;
  government: string;
  hasFlag: boolean;
  /** 1-based GDP rank among real countries (unowned provinces excluded). */
  rank: number;
  gdp: number;
  gdpPerCapita: number;
  gdpPart: number;
  population: number;
  employmentRgo: number;
  employmentFactory: number;
  workforceRgo: number;
  workforceFactory: number;
  unemploymentRgo: number;
  unemploymentFactory: number;
  wagesRgo: number;
  wagesFactory: number;
  goldIncome: number;
  totalSupply: number;
  sold: number;
  bought: number;
  exported: number;
  imported: number;
  /** Product internal name -> market figures. */
  storage: Record<string, ProductStorageInfo>;
}

export interface EconomyProduct {
  name: string;
  displayName: string;
  category: string;
  color: [number, number, number];
  basePrice: number;
  price: number;
  minPrice: number;
  maxPrice: number;
  inflation: number;
  overproduced: number;
  supply: number;
  consumption: number;
  demand: number;
  maxDemand: number;
  actualSupply: number;
  trend: "UP" | "DOWN" | "";
  priceChange: number;
  worldmarketPool: number;
  actualSoldWorld: number;
}

export interface EconomySummary {
  totalGdp: number;
  totalPopulation: number;
  totalConsumption: number;
  totalExport: number;
  totalImport: number;
  totalSupply: number;
  goldIncome: number;
  worldProductSupply: number;
  worldProductConsumption: number;
  worldProductDemand: number;
  worldProductMaxDemand: number;
  worldProductActualSupply: number;
  worldAvgPrice: number;
  worldAvgBasePrice: number;
  goodsCount: number;
  countriesCount: number;
}

export interface EconomyContext {
  metadata: SaveMetadata;
  popCount: number;
  summary: EconomySummary;
  countries: EconomyCountry[];
  products: EconomyProduct[];
  mods: string[];
  saveMod: string | null;
}

/** Paths used by the backend to resolve mods, localisation and flags. */
export interface GameConfig {
  gameDir: string;
  modPaths: string[];
}

export interface SaveSummary {
  metadata: SaveMetadata;
  wars: number;
  active_wars: number;
  battles: number;
  battle_losses: number;
  wars_preview: War[];
  elapsed_ms: number;
}

// ---------------------------------------------------------------------------
// History snapshots and comparisons (camelCase, produced by `vic2-core`)
// ---------------------------------------------------------------------------

export interface SnapshotWar {
  name: string;
  active: boolean;
  originalAttacker: string;
  originalDefender: string;
  startDate: string;
  endDate: string;
  casusBelli: string;
  battles: number;
  losses: number;
}

export interface SnapshotCountry {
  tag: string;
  name: string;
  rank: number;
  gdp: number;
  gdpPerCapita: number;
  population: number;
  goldIncome: number;
  exported: number;
  imported: number;
}

export interface SnapshotProduct {
  name: string;
  displayName: string;
  category: string;
  basePrice: number;
  price: number;
  inflation: number;
  supply: number;
  consumption: number;
  demand: number;
  actualSupply: number;
}

export interface SnapshotEconomy {
  summary: EconomySummary;
  countries: SnapshotCountry[];
  products: SnapshotProduct[];
}

export interface SnapshotSummary {
  id: string;
  savedAtMs: number;
  sourcePath: string;
  saveModifiedMs: number | null;
  saveSize: number;
  gameDate: string;
  startDate: string;
  player: string;
  playerName: string;
  mods: string[];
  saveMod: string | null;
  wars: number;
  activeWars: number;
  battles: number;
  battleLosses: number;
  countries: number;
  products: number;
  totalGdp: number;
  totalPopulation: number;
  hasEconomy: boolean;
}

export interface Snapshot {
  id: string;
  savedAtMs: number;
  sourcePath: string;
  saveModifiedMs: number | null;
  saveSize: number;
  gameDate: string;
  startDate: string;
  player: string;
  playerName: string;
  mods: string[];
  saveMod: string | null;
  countryNames: Record<string, string>;
  wars: SnapshotWar[];
  economy: SnapshotEconomy | null;
}

export interface RecordOutcome {
  snapshot: SnapshotSummary;
  created: boolean;
}

export interface TotalsComparison {
  hasEconomyFrom: boolean;
  hasEconomyTo: boolean;
  gdpFrom: number;
  gdpTo: number;
  gdpDelta: number;
  populationFrom: number;
  populationTo: number;
  populationDelta: number;
  gdpPerCapitaFrom: number;
  gdpPerCapitaTo: number;
  gdpPerCapitaDelta: number;
  consumptionFrom: number;
  consumptionTo: number;
  consumptionDelta: number;
  exportFrom: number;
  exportTo: number;
  exportDelta: number;
  importFrom: number;
  importTo: number;
  importDelta: number;
  goldIncomeFrom: number;
  goldIncomeTo: number;
  goldIncomeDelta: number;
  worldAvgPriceFrom: number;
  worldAvgPriceTo: number;
  worldAvgPriceDelta: number;
  warsFrom: number;
  warsTo: number;
  activeWarsFrom: number;
  activeWarsTo: number;
  activeWarsDelta: number;
  battlesFrom: number;
  battlesTo: number;
  battlesDelta: number;
  battleLossesFrom: number;
  battleLossesTo: number;
  battleLossesDelta: number;
}

export interface CountryDelta {
  tag: string;
  name: string;
  presentFrom: boolean;
  presentTo: boolean;
  rankFrom: number | null;
  rankTo: number | null;
  gdpFrom: number;
  gdpTo: number;
  gdpDelta: number;
  gdpPct: number | null;
  populationFrom: number;
  populationTo: number;
  populationDelta: number;
  gdpPerCapitaFrom: number;
  gdpPerCapitaTo: number;
  gdpPerCapitaDelta: number;
}

export interface ProductDelta {
  name: string;
  displayName: string;
  category: string;
  presentFrom: boolean;
  presentTo: boolean;
  priceFrom: number;
  priceTo: number;
  priceDelta: number;
  pricePct: number | null;
  inflationFrom: number;
  inflationTo: number;
  inflationDelta: number;
  supplyFrom: number;
  supplyTo: number;
  supplyDelta: number;
  demandFrom: number;
  demandTo: number;
  demandDelta: number;
  consumptionFrom: number;
  consumptionTo: number;
  consumptionDelta: number;
}

export interface SnapshotComparison {
  from: SnapshotSummary;
  to: SnapshotSummary;
  daysElapsed: number | null;
  totals: TotalsComparison;
  countries: CountryDelta[];
  products: ProductDelta[];
  warsStarted: SnapshotWar[];
  warsEnded: SnapshotWar[];
  warsOngoing: SnapshotWar[];
  hasEconomy: boolean;
}

// ---------------------------------------------------------------------------
// Watcher / export commands
// ---------------------------------------------------------------------------

export interface WatchEvent {
  path: string;
  modifiedMs: number;
  size: number;
  detectedAtMs: number;
}

export interface WatchStatus {
  running: boolean;
  folder: string;
  intervalMs: number;
  lastEvent: WatchEvent | null;
}

export interface ExportResult {
  path: string;
  bytes: number;
  kind: string;
}

export interface ExportOption {
  kind: string;
  label: string;
  ext: "json" | "csv";
  filter: string;
}

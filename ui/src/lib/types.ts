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

/** Nominal and real (base prices) value for one GDP sector. */
export interface GdpSectorValue {
  nominal: number;
  real: number;
}

/** Value added breakdown by activity sector. */
export interface GdpSectors {
  rgo: GdpSectorValue;
  factory: GdpSectorValue;
  artisan: GdpSectorValue;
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
  /** Value added attributed to this good, at market prices. */
  valueAdded: number;
  /** Value added attributed to this good, at base prices. */
  valueAddedReal: number;
}

/** Population structure and social indicators of a country (or the world). */
export interface SocietyStats {
  /** Population-weighted literacy rate in 0..1. */
  literacy: number;
  /** Population-weighted militancy in 0..10. */
  militancy: number;
  /** Population-weighted consciousness in 0..10. */
  consciousness: number;
  /** Lower-case POP type (farmers, craftsmen…) -> people. */
  popTypes: Record<string, number>;
  /** Culture key (north_german, russian…) -> people. */
  cultures: Record<string, number>;
  /** Religion key (catholic, orthodox…) -> people. */
  religions: Record<string, number>;
}

/** Land and naval forces of a country. */
export interface MilitaryStats {
  armyBrigades: number;
  /** Men: strength * 1000 * count summed over every regiment. */
  armyStrength: number;
  armyTypes: Record<string, number>;
  navyShips: number;
  /** Full-strength ship equivalents. */
  navyStrength: number;
  navyTypes: Record<string, number>;
}

export interface EconomyCountry {
  tag: string;
  name: string;
  government: string;
  /** Display name of the capital province when present in the save. */
  capital: string | null;
  hasFlag: boolean;
  /** 1-based GDP rank among real countries (unowned provinces excluded). */
  rank: number;
  gdp: number;
  gdpReal: number;
  gdpRealPerCapita: number;
  /** GDP deflator (nominal / real * 100). */
  gdpDeflator: number;
  gdpSectors: GdpSectors;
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
  society: SocietyStats;
  military: MilitaryStats;
  /** Tag of the great power whose influence sphere this country belongs to. */
  sphereLeader: string | null;
  /** Overlord tag when the country is a puppet (`vassal` relation). */
  puppetOf: string | null;
  /** Overlord tag when the country is a substate (`substate` relation). */
  substateOf: string | null;
}

/** Product output within an influence sphere. */
export interface SphereProduct {
  /** Internal good name (`grain`, `steel`…). */
  name: string;
  /** Units sold in the market by countries in the sphere. */
  output: number;
  /** Contribution to the sphere's GDP in pounds. */
  gdp: number;
  /** Share of the sphere's GDP (%). */
  gdpPart: number;
}

/** Sphere of influence with its leader's and members' combined figures. */
export interface InfluenceSphere {
  leader: string;
  /** Member tags, excluding the leader, sorted by GDP rank. */
  members: string[];
  gdp: number;
  gdpReal: number;
  gdpDeflator: number;
  gdpSectors: GdpSectors;
  gdpPart: number;
  /** GDP per capita using the same scale as `EconomyCountry`. */
  gdpPerCapita: number;
  population: number;
  /** Sphere population as percent of total world population. */
  populationPart: number;
  armyBrigades: number;
  /** Men in land forces (`strength * 1000 * count`). */
  armyStrength: number;
  navyShips: number;
  /** Full-strength ship equivalents. */
  navyStrength: number;
  goldIncome: number;
  exports: number;
  imports: number;
  /** Main goods produced by the sphere, sorted by GDP contribution. */
  production: SphereProduct[];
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
  valueAdded: number;
  valueAddedReal: number;
}

export interface EconomySummary {
  totalGdp: number;
  totalGdpReal: number;
  gdpDeflator: number;
  gdpSectors: GdpSectors;
  /** True when the recipe-based value-added model was used. */
  gdpAdvanced: boolean;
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
  spheres: InfluenceSphere[];
  mods: string[];
  saveMod: string | null;
  cultureNames: Record<string, string>;
  religionNames: Record<string, string>;
}

/** Paths used by the backend to resolve mods, localisation and flags. */
export interface GameConfig {
  gameDir: string;
  modPaths: string[];
}

// ---------------------------------------------------------------------------
// Political world map
// ---------------------------------------------------------------------------

export type MapViewMode =
  | "political"
  | "provinces"
  | "states"
  | "spheres"
  | "dependencies"
  | "gdp"
  | "gdpReal"
  | "gdpRealPerCapita"
  | "gdpDeflator"
  | "gdpRgo"
  | "gdpFactory"
  | "gdpArtisan"
  | "gdpPerCapita"
  | "product"
  | "productMain"
  | "goldIncome"
  | "exports"
  | "imports"
  | "tradeBalance"
  | "unemployment"
  | "industryShare"
  | "wagesRgo"
  | "wagesFactory"
  | "population"
  | "density"
  | "literacy"
  | "militancy"
  | "consciousness"
  | "culture"
  | "religion"
  | "popType";

export type MapProductMetric = "production" | "netExport";

export interface MapProvince {
  id: number;
  name: string;
  owner: string;
  controller: string;
  population: number;
  state: string;
  sea: boolean;
}

export interface MapCountry {
  tag: string;
  name: string;
  color: [number, number, number];
  provinces: number;
  population: number;
}

export interface MapState {
  id: string;
  name: string;
  provinces: number[];
}

export interface MapMetadata {
  metadata: SaveMetadata;
  width: number;
  height: number;
  provinces: MapProvince[];
  countries: MapCountry[];
  states: MapState[];
  mods: string[];
  saveMod: string | null;
  warnings: string[];
  rasterToken: number;
  rasterBytes: number;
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
  gdpReal: number;
  gdpRealPerCapita: number;
  gdpDeflator: number;
  gdpSectors: GdpSectors;
  gdpPerCapita: number;
  population: number;
  goldIncome: number;
  exported: number;
  imported: number;
  /** Share of world GDP in percent. */
  gdpPart: number;
  society: SocietyStats;
  military: MilitaryStats;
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
  totalGdpReal: number;
  gdpDeflator: number;
  gdpSectors: GdpSectors;
  gdpAdvanced: boolean;
  totalPopulation: number;
  hasEconomy: boolean;
  hasEvolution: boolean;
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
  cultureNames: Record<string, string>;
  religionNames: Record<string, string>;
  hasEvolution: boolean;
}

export interface RecordOutcome {
  snapshot: SnapshotSummary;
  created: boolean;
  updated: boolean;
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
  gdpRealFrom: number;
  gdpRealTo: number;
  gdpRealDelta: number;
  gdpDeflatorFrom: number;
  gdpDeflatorTo: number;
  gdpDeflatorDelta: number;
  gdpSectorsFrom: GdpSectors;
  gdpSectorsTo: GdpSectors;
  gdpSectorsDelta: GdpSectors;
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
  /** Raw tag in the older snapshot, when present. */
  fromTag: string | null;
  /** Raw tag in the newer snapshot, when present. */
  toTag: string | null;
  /** Anchor tag of the applied lineage, if any. */
  lineage: string | null;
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
  gdpRealFrom: number;
  gdpRealTo: number;
  gdpRealDelta: number;
  gdpDeflatorFrom: number;
  gdpDeflatorTo: number;
  gdpSectorsFrom: GdpSectors;
  gdpSectorsTo: GdpSectors;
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
  /** Anchor tags of lineages whose links affected either snapshot. */
  appliedLineages: string[];
}

// ---------------------------------------------------------------------------
// Evolution timeline (world + per-country series across every history date)
// ---------------------------------------------------------------------------

export type NumSeries = Array<number | null>;

export interface EvolutionPoint {
  snapshotId: string;
  gameDate: string;
  dateDays: number | null;
  savedAtMs: number;
  player: string;
  /** Effective tag of the player's country after applying lineages. */
  playerEffective: string;
  playerName: string;
  mods: string[];
  hasEvolution: boolean;
  countries: number;
}

export interface SectorSeries {
  nominal: NumSeries;
  real: NumSeries;
}

export interface GdpSectorSeries {
  rgo: SectorSeries;
  factory: SectorSeries;
  artisan: SectorSeries;
}

export interface EvolutionWorldSeries {
  gdp: NumSeries;
  gdpPerCapita: NumSeries;
  gdpReal: NumSeries;
  gdpRealPerCapita: NumSeries;
  gdpDeflator: NumSeries;
  gdpSectors: GdpSectorSeries;
  exports: NumSeries;
  imports: NumSeries;
  goldIncome: NumSeries;
  population: NumSeries;
  literacy: NumSeries;
  militancy: NumSeries;
  consciousness: NumSeries;
  armyBrigades: NumSeries;
  armyStrength: NumSeries;
  navyShips: NumSeries;
  navyStrength: NumSeries;
  populationByType: Record<string, NumSeries>;
  cultures: Record<string, NumSeries>;
  religions: Record<string, NumSeries>;
}

export interface EvolutionCountrySeries {
  tag: string;
  name: string;
  /** Historical names seen for this series/lineage (oldest first). */
  aliases: string[];
  /** Anchor tag of the lineage that resolved this series, if any. */
  lineage: string | null;
  /** Raw tag stored in each snapshot for this series. */
  originalTags: Array<string | null>;
  gdp: NumSeries;
  gdpPerCapita: NumSeries;
  gdpShare: NumSeries;
  gdpReal: NumSeries;
  gdpRealPerCapita: NumSeries;
  gdpDeflator: NumSeries;
  gdpSectors: GdpSectorSeries;
  exports: NumSeries;
  imports: NumSeries;
  goldIncome: NumSeries;
  population: NumSeries;
  literacy: NumSeries;
  militancy: NumSeries;
  consciousness: NumSeries;
  armyBrigades: NumSeries;
  armyStrength: NumSeries;
  navyShips: NumSeries;
  navyStrength: NumSeries;
}

export interface EvolutionContext {
  points: EvolutionPoint[];
  world: EvolutionWorldSeries;
  countries: EvolutionCountrySeries[];
  cultureNames: Record<string, string>;
  religionNames: Record<string, string>;
  popTypeNames: Record<string, string>;
  popTypes: string[];
  skippedSnapshots: number;
  mergedDuplicates: number;
}

export interface BreakdownSeries {
  tag: string;
  name: string;
  population: NumSeries;
  popTypes: Record<string, NumSeries>;
  cultures: Record<string, NumSeries>;
  religions: Record<string, NumSeries>;
}

// ---------------------------------------------------------------------------
// Manual per-save predecessors (lineages)
// ---------------------------------------------------------------------------

export interface LineageCountryOption {
  tag: string;
  name: string;
  rank: number;
  gdp: number;
  population: number;
}

export interface LineageSuggestion {
  tag: string;
  name: string;
  score: number;
  reasons: string[];
  gdp: number;
  population: number;
}

export interface LineageSnapshotView {
  snapshotId: string;
  gameDate: string;
  player: string;
  playerName: string;
  anchorPresent: boolean;
  anchorName: string;
  assignedPredecessor: string | null;
  ignoredPredecessor?: string | null;
  effectiveTag: string | null;
  canAssign: boolean;
  suggestions: LineageSuggestion[];
  countries: LineageCountryOption[];
}

export interface LineageView {
  anchorTag: string;
  anchorName: string;
  anchorAliases: string[];
  anchorPresentAnywhere: boolean;
  previousTags: string[];
  hasLinks: boolean;
  snapshots: LineageSnapshotView[];
  warnings: string[];
  aliases: Record<string, string[]>;
}

export interface LineageSetResult {
  applied: number;
  view: LineageView;
}

export interface FolderSaveOutcome {
  path: string;
  fileName: string;
  status: "created" | "updated" | "unchanged" | "error" | string;
  gameDate: string;
  player: string;
  playerName: string;
  snapshotId: string | null;
  error: string | null;
}

export interface FolderScanReport {
  folder: string;
  files: number;
  created: number;
  updated: number;
  unchanged: number;
  failed: number;
  snapshots: FolderSaveOutcome[];
}

export interface FolderSaveCandidate {
  path: string;
  fileName: string;
  modifiedMs: number | null;
  size: number;
  gameDate: string;
  startDate: string;
  player: string;
  playerName: string;
  mods: string[];
  saveMod: string | null;
  recorded: boolean;
  snapshotId: string | null;
  error: string | null;
}

export interface FolderSaveListing {
  folder: string;
  files: number;
  saves: FolderSaveCandidate[];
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

// ---------------------------------------------------------------------------
// Free comparator (two countries or two dates)
// ---------------------------------------------------------------------------

export interface CompareCountryOption {
  tag: string;
  name: string;
  rawTag?: string | null;
  lineage?: string | null;
  rank: number;
  gdp: number;
  population: number;
}

export interface CompareSide {
  snapshotId: string;
  gameDate: string;
  savedAtMs: number;
  player: string;
  playerName: string;
  mods: string[];
  scope: "country" | "world" | string;
  tag: string;
  rawTag?: string | null;
  name: string;
  lineage?: string | null;
  present: boolean;
  hasEvolution: boolean;
  rank?: number | null;
  countries: number;
  gdp: number;
  gdpPerCapita: number;
  gdpShare: number;
  gdpReal: number;
  gdpRealPerCapita: number;
  gdpDeflator: number;
  gdpSectors: GdpSectors;
  population: number;
  goldIncome: number;
  exports: number;
  imports: number;
  literacy: number;
  militancy: number;
  consciousness: number;
  armyBrigades: number;
  armyStrength: number;
  navyShips: number;
  navyStrength: number;
  society: SocietyStats;
  military: MilitaryStats;
}

export interface CompareMetric {
  key: string;
  group: "economy" | "society" | "military" | string;
  kind: "money" | "perCapita" | "percent" | "rate" | "number" | string;
  direction: "higher" | "lower" | "neutral" | string;
  a: number;
  b: number;
  delta: number;
  pct: number | null;
  better: "a" | "b" | "equal" | "none" | string;
}

export interface CompareProductRow {
  name: string;
  displayName: string;
  category: string;
  presentA: boolean;
  presentB: boolean;
  priceA: number;
  priceB: number;
  priceDelta: number;
  pricePct: number | null;
  inflationA: number;
  inflationB: number;
  supplyA: number;
  supplyB: number;
  supplyDelta: number;
  demandA: number;
  demandB: number;
  demandDelta: number;
  consumptionA: number;
  consumptionB: number;
  consumptionDelta: number;
}

export interface CompareBreakdownRow {
  category: "popTypes" | "cultures" | "religions" | string;
  key: string;
  name: string;
  a: number;
  b: number;
  delta: number;
  aShare: number;
  bShare: number;
}

export interface FreeComparison {
  a: CompareSide;
  b: CompareSide;
  mode: "countries" | "dates" | "custom" | string;
  sameSnapshot: boolean;
  sameCountry: boolean;
  daysElapsed: number | null;
  hasEconomy: boolean;
  appliedLineages: string[];
  metrics: CompareMetric[];
  products: CompareProductRow[];
  breakdowns: CompareBreakdownRow[];
  cultureNames: Record<string, string>;
  religionNames: Record<string, string>;
  popTypeNames: Record<string, string>;
  snapshotDiff: SnapshotComparison | null;
}

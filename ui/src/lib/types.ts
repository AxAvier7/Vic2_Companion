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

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

import type { War, WarContext } from "./types";
import { localeTag } from "./i18n.svelte";

/** Localised country name, falling back to the tag itself. */
export function countryName(ctx: WarContext | null, tag: string): string {
  if (!tag) return "—";
  return ctx?.countries[tag]?.name || tag;
}

/** `cut_down_to_size_no_infamy` -> `Cut down to size no infamy` for display. */
export function prettyId(id: string): string {
  if (!id) return "—";
  const text = id.replace(/_/g, " ").trim();
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export function formatNumber(n: number): string {
  return n.toLocaleString(localeTag());
}

/** Which side of the war a country tag belongs to (based on joined countries). */
export function warSideOf(war: War, tag: string): "attacker" | "defender" | null {
  const joined = war.joined_countries.find((c) => c.tag === tag);
  if (joined) return joined.side;
  if (tag === war.original_attacker) return "attacker";
  if (tag === war.original_defender) return "defender";
  return null;
}

export interface WarLosses {
  attackerLand: number;
  attackerNaval: number;
  defenderLand: number;
  defenderNaval: number;
  total: number;
}

/**
 * Battle losses split by war side. A battle's "attacker" can belong to either
 * war side in save games, so the country tag is matched against the war's
 * participant list (falling back to the battle role when unknown).
 */
export function warLosses(war: War): WarLosses {
  const stats: WarLosses = {
    attackerLand: 0,
    attackerNaval: 0,
    defenderLand: 0,
    defenderNaval: 0,
    total: 0,
  };
  for (const battle of war.battles) {
    const naval = battle.battle_type === "naval";
    const attackerSide = warSideOf(war, battle.attacker.country) ?? "attacker";
    const defenderSide = warSideOf(war, battle.defender.country) ?? "defender";
    const add = (side: "attacker" | "defender", losses: number) => {
      if (side === "attacker") {
        if (naval) stats.attackerNaval += losses;
        else stats.attackerLand += losses;
      } else {
        if (naval) stats.defenderNaval += losses;
        else stats.defenderLand += losses;
      }
    };
    add(attackerSide, battle.attacker.losses);
    add(defenderSide, battle.defender.losses);
    stats.total += battle.total_losses;
  }
  return stats;
}

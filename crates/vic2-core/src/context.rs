//! Enriched war analysis context: wars + localised country names + mod info.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::GameConfig;
use crate::flags::{is_country_tag, FlagProvider};
use crate::localisation::{load_country_names, read_governments};
use crate::model::*;
use crate::mods::{resolve_mods, ModResolution};
use crate::save::SaveFile;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CountryInfo {
    pub tag: String,
    pub name: String,
    #[serde(default)]
    pub government: String,
    /// True when a mod or game folder provides a flag file (possibly TGA).
    pub has_flag: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WarContext {
    pub metadata: SaveMetadata,
    pub wars: Vec<War>,
    /// tag -> info (localised name, government, flag availability).
    pub countries: BTreeMap<String, CountryInfo>,
    pub mods: Vec<String>,
    pub save_mod: Option<String>,
}

pub fn analyze_wars(save_path: &Path, config: &GameConfig) -> io::Result<WarContext> {
    Ok(analyze_wars_with(save_path, config)?.0)
}

/// Same as [`analyze_wars`] but also returns the resolved mod folders, so
/// callers (Tauri backend, CLI) can reuse them for flags without resolving
/// the mods twice.
pub fn analyze_wars_with(
    save_path: &Path,
    config: &GameConfig,
) -> io::Result<(WarContext, ModResolution)> {
    let file = SaveFile::open(save_path)?;
    let report = file.parse_wars();
    let game_dir = config.game_dir_path();
    let user_mods = config.mod_path_bufs();
    let resolution = resolve_mods(game_dir.as_deref(), &user_mods, save_path);
    let context = enrich_with_resolution(file.bytes(), report, &resolution);
    Ok((context, resolution))
}

pub fn enrich_report(
    save_path: &Path,
    config: &GameConfig,
    save_bytes: &[u8],
    report: WarReport,
) -> WarContext {
    let game_dir = config.game_dir_path();
    let user_mods = config.mod_path_bufs();
    let resolution = resolve_mods(game_dir.as_deref(), &user_mods, save_path);
    enrich_with_resolution(save_bytes, report, &resolution)
}

pub fn enrich_with_resolution(
    save_bytes: &[u8],
    report: WarReport,
    resolution: &ModResolution,
) -> WarContext {
    let governments = read_governments(save_bytes);
    let tags = collect_tags(&report);

    let country_input: Vec<(String, String)> = tags
        .iter()
        .map(|tag| {
            (
                tag.clone(),
                governments.get(tag).cloned().unwrap_or_default(),
            )
        })
        .collect();

    let names = load_country_names(
        &resolution.mods,
        resolution.game_dir.as_deref(),
        &country_input,
    );
    let flags = FlagProvider::new(&resolution.mods, resolution.game_dir.as_deref());

    let mut countries = BTreeMap::new();
    for tag in tags {
        let name = names.get(&tag).cloned().unwrap_or_else(|| tag.clone());
        let government = governments.get(&tag).cloned().unwrap_or_default();
        let has_flag = flags.find_for_government(&tag, &government).is_some();
        countries.insert(
            tag.clone(),
            CountryInfo {
                tag,
                name,
                government,
                has_flag,
            },
        );
    }

    WarContext {
        metadata: report.metadata,
        wars: report.wars,
        countries,
        mods: resolution.mod_names(),
        save_mod: resolution.save_mod_name.clone(),
    }
}

fn collect_tags(report: &WarReport) -> BTreeSet<String> {
    let mut tags = BTreeSet::new();
    let mut add = |raw: &str| {
        let tag = raw.trim();
        if is_country_tag(tag) {
            tags.insert(tag.to_string());
        }
    };
    add(&report.metadata.player);
    for war in &report.wars {
        add(&war.original_attacker);
        add(&war.original_defender);
        add(&war.attacker);
        add(&war.defender);
        for c in &war.joined_countries {
            add(&c.tag);
        }
        for b in &war.battles {
            add(&b.attacker.country);
            add(&b.defender.country);
        }
        for g in &war.war_goals {
            add(&g.actor);
            add(&g.receiver);
            add(&g.country);
        }
        let g = &war.original_wargoal;
        add(&g.actor);
        add(&g.receiver);
        add(&g.country);
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn enriches_names_governments_and_mod_flags() {
        let tmp = std::env::temp_dir().join(format!("vic2_context_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mod_dir = tmp.join("MyMod");
        fs::create_dir_all(mod_dir.join("localisation")).unwrap();
        fs::create_dir_all(mod_dir.join("common")).unwrap();
        fs::create_dir_all(mod_dir.join("gfx").join("flags")).unwrap();
        fs::write(
            mod_dir.join("localisation").join("0_countries.csv"),
            "MEX;Mexico;;;;;;;;\nMEX_monarchy;Mexican Empire;;;;;;;;\nTEX;Texas;;;;;;;;\n",
        )
        .unwrap();
        fs::write(
            mod_dir.join("common").join("governments.txt"),
            "monarchy = { flagType = monarchy }\nrepublic = { flagType = republic }\n",
        )
        .unwrap();
        // 1x1 uncompressed 24-bit TGA for the government-specific flag name.
        let mut tga = vec![0u8; 18];
        tga[2] = 2;
        tga[12] = 1;
        tga[14] = 1;
        tga[16] = 24;
        tga[17] = 0x20;
        tga.extend_from_slice(&[0, 0, 255]);
        fs::write(
            mod_dir.join("gfx").join("flags").join("MEX_monarchy.tga"),
            tga,
        )
        .unwrap();

        let save = tempdir_file(&tmp);
        let config = GameConfig {
            game_dir: None,
            mod_paths: vec![mod_dir.to_string_lossy().to_string()],
        };
        let context = analyze_wars(&save, &config).unwrap();
        assert_eq!(context.mods, vec!["MyMod".to_string()]);
        let mex = context.countries.get("MEX").unwrap();
        assert_eq!(mex.name, "Mexican Empire");
        assert_eq!(mex.government, "monarchy");
        assert!(mex.has_flag);
        let tex = context.countries.get("TEX").unwrap();
        assert_eq!(tex.name, "Texas");
        assert!(!tex.has_flag);
        assert_eq!(context.metadata.player, "MEX");
        let _ = fs::remove_dir_all(&tmp);
    }

    fn tempdir_file(tmp: &Path) -> std::path::PathBuf {
        let dir = tmp.join("saves").join("MyMod").join("save games");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("save.v2");
        let save = br#"date="1841.9.1"
player="MEX"
MEX=
{
	government="monarchy"
}
TEX=
{
	government="republic"
}
previous_war=
{
	name="Test War"
	history=
	{
		1840.1.1=
		{
			add_attacker="MEX"
		}
		1840.1.1=
		{
			add_defender="TEX"
		}
	}
	original_attacker="MEX"
	original_defender="TEX"
	original_wargoal=
	{
		casus_belli="conquest"
		actor="MEX"
		receiver="TEX"
	}
	action="1840.6.1"
}
"#;
        fs::write(&file, save).unwrap();
        file
    }
}

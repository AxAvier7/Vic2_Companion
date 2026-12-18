use vic2_core::SaveFile;

const SAMPLE: &[u8] = br#"
date="1841.9.1"
player="ARG"
start_date="1836.1.1"
countries={}
previous_war=
{
    name="Texan War of Independence"
    history=
    {
        1835.10.2=
        {
            add_attacker="MEX"
        }
        1835.10.2=
        {
            add_defender="TEX"
        }
        1836.4.21=
        {
            battle=
            {
                name="Battle of San Jacinto"
                location=1234
                result=yes
                attacker=
                {
                    country="MEX"
                    leader="Santa Anna"
                    infantry=5000
                    losses=1200
                }
                defender=
                {
                    country="TEX"
                    leader="Houston"
                    infantry=2000
                    losses=300
                }
            }
        }
        1837.1.7=
        {
            rem_attacker="MEX"
        }
        1837.1.7=
        {
            rem_defender="TEX"
        }
    }
    original_attacker="MEX"
    original_defender="TEX"
    original_wargoal=
    {
        state_province_id=42
        casus_belli="conquest"
        actor="MEX"
        receiver="TEX"
    }
    action="1837.1.7"
}
"#;

#[test]
fn parses_metadata_and_previous_war() {
    let file = SaveFile::from_bytes(SAMPLE.to_vec());
    let report = file.parse_wars();
    assert_eq!(report.metadata.date, "1841.9.1");
    assert_eq!(report.metadata.player, "ARG");
    assert_eq!(report.metadata.start_date, "1836.1.1");
    assert_eq!(report.wars.len(), 1);

    let war = &report.wars[0];
    assert!(!war.active);
    assert_eq!(war.name, "Texan War of Independence");
    assert_eq!(war.original_attacker, "MEX");
    assert_eq!(war.original_defender, "TEX");
    assert_eq!(war.start_date, "1835.10.2");
    assert_eq!(war.end_date, "1837.1.7");
    assert_eq!(war.casus_belli, "conquest");
    assert_eq!(war.joined_countries.len(), 2);
    assert_eq!(war.joined_countries[0].tag, "MEX");
    assert_eq!(war.joined_countries[0].end_date, "1837.1.7");
    assert_eq!(war.battles.len(), 1);

    let battle = &war.battles[0];
    assert_eq!(battle.name, "Battle of San Jacinto");
    assert_eq!(battle.location, 1234);
    assert_eq!(battle.total_losses, 1500);
    assert_eq!(battle.attacker.units.len(), 1);
    assert_eq!(battle.attacker.units[0].unit_type, "infantry");
    assert_eq!(battle.attacker.units[0].count, 5000);
}

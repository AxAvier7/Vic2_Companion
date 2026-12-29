//! JSON/CSV exports for war and economy analyses and for history snapshots.
//!
//! CSV output uses RFC 4180 quoting (commas, double quotes and line breaks are
//! escaped) and `\r\n` line endings so it opens cleanly in Excel. Decimal
//! numbers use a `.` separator; callers writing CSV files should prepend the
//! UTF-8 BOM returned by [`with_utf8_bom`].

use serde_json::Error as JsonError;

use crate::context::WarContext;
use crate::economy::EconomyContext;
use crate::history::{Snapshot, SnapshotComparison, SnapshotWar, TotalsComparison};

pub const UTF8_BOM: &str = "\u{feff}";

/// Prefixes a CSV document with a UTF-8 BOM (idempotent).
pub fn with_utf8_bom(text: &str) -> String {
    if text.starts_with(UTF8_BOM) {
        text.to_string()
    } else {
        format!("{UTF8_BOM}{text}")
    }
}

/// Quotes a CSV field when it contains a comma, quote, CR/LF or outer spaces.
pub fn csv_field(value: &str) -> String {
    let needs_quotes =
        value.contains([',', '"', '\n', '\r']) || value.starts_with(' ') || value.ends_with(' ');
    if needs_quotes {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

pub fn csv_row<S: AsRef<str>>(fields: &[S]) -> String {
    let mut line = String::new();
    for (i, field) in fields.iter().enumerate() {
        if i > 0 {
            line.push(',');
        }
        line.push_str(&csv_field(field.as_ref()));
    }
    line.push_str("\r\n");
    line
}

/// Invariant-culture decimal for CSV cells (`.` separator, max 4 decimals).
pub fn csv_float(n: f64) -> String {
    if !n.is_finite() {
        return "0".to_string();
    }
    let rounded = (n * 10_000.0).round() / 10_000.0;
    if rounded == 0.0 {
        return "0".to_string();
    }
    let mut text = format!("{rounded:.4}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

fn opt_num(value: Option<f64>) -> String {
    value.map(csv_float).unwrap_or_default()
}

fn opt_usize(value: Option<usize>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

fn bool_label(value: bool) -> &'static str {
    if value {
        "sí"
    } else {
        "no"
    }
}

fn json_error(e: JsonError) -> String {
    format!("No se pudo serializar el JSON: {e}")
}

// ---------------------------------------------------------------------------
// Analysis exports
// ---------------------------------------------------------------------------

/// Every export available for the loaded war/economy analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    WarsJson,
    WarsCsv,
    BattlesCsv,
    CountriesCsv,
    EconomyJson,
    EconomySummaryCsv,
    EconomyCountriesCsv,
    EconomyProductsCsv,
}

impl ExportKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "wars-json" => Some(Self::WarsJson),
            "wars-csv" => Some(Self::WarsCsv),
            "battles-csv" => Some(Self::BattlesCsv),
            "countries-csv" => Some(Self::CountriesCsv),
            "economy-json" => Some(Self::EconomyJson),
            "economy-summary-csv" => Some(Self::EconomySummaryCsv),
            "economy-countries-csv" => Some(Self::EconomyCountriesCsv),
            "economy-products-csv" => Some(Self::EconomyProductsCsv),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::WarsJson => "wars-json",
            Self::WarsCsv => "wars-csv",
            Self::BattlesCsv => "battles-csv",
            Self::CountriesCsv => "countries-csv",
            Self::EconomyJson => "economy-json",
            Self::EconomySummaryCsv => "economy-summary-csv",
            Self::EconomyCountriesCsv => "economy-countries-csv",
            Self::EconomyProductsCsv => "economy-products-csv",
        }
    }

    pub fn is_csv(self) -> bool {
        self != Self::WarsJson && self != Self::EconomyJson
    }

    pub fn extension(self) -> &'static str {
        if self.is_csv() {
            "csv"
        } else {
            "json"
        }
    }

    pub fn requires_economy(self) -> bool {
        matches!(
            self,
            Self::EconomyJson
                | Self::EconomySummaryCsv
                | Self::EconomyCountriesCsv
                | Self::EconomyProductsCsv
        )
    }
}

/// Produces the export contents (without BOM for CSV; use [`with_utf8_bom`]).
/// War exports need the war context; economy exports need the economy context.
pub fn export_analysis(
    kind: ExportKind,
    wars: Option<&WarContext>,
    economy: Option<&EconomyContext>,
) -> Result<String, String> {
    export_analysis_localized(kind, wars, economy, None)
}

/// Localized variant of [`export_analysis`] for the UI.
pub fn export_analysis_localized(
    kind: ExportKind,
    wars: Option<&WarContext>,
    economy: Option<&EconomyContext>,
    locale: Option<&str>,
) -> Result<String, String> {
    let english = locale.is_some_and(|value| value.trim().to_ascii_lowercase().starts_with("en"));
    if kind.requires_economy() {
        let economy = economy.ok_or_else(|| {
            if english {
                "The economy has not been analysed for this save yet.".to_string()
            } else {
                "La economía aún no está analizada para este save.".to_string()
            }
        })?;
        return Ok(match kind {
            ExportKind::EconomyJson => serde_json::to_string(economy).map_err(json_error)?,
            ExportKind::EconomySummaryCsv => economy_summary_csv(economy),
            ExportKind::EconomyCountriesCsv => economy_countries_csv(economy),
            ExportKind::EconomyProductsCsv => economy_products_csv(economy),
            _ => unreachable!(),
        });
    }
    let wars = wars.ok_or_else(|| {
        if english {
            "The war analysis is not available for this save yet.".to_string()
        } else {
            "El análisis de guerras aún no está disponible para este save.".to_string()
        }
    })?;
    Ok(match kind {
        ExportKind::WarsJson => serde_json::to_string_pretty(wars).map_err(json_error)?,
        ExportKind::WarsCsv => wars_csv(wars),
        ExportKind::BattlesCsv => battles_csv(wars),
        ExportKind::CountriesCsv => countries_csv(wars),
        _ => unreachable!(),
    })
}

fn country_name(wars: &WarContext, tag: &str) -> String {
    wars.countries
        .get(tag)
        .map(|c| c.name.clone())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| tag.to_string())
}

pub fn wars_csv(context: &WarContext) -> String {
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "guerra",
        "activa",
        "atacante_original",
        "atacante_original_nombre",
        "defensor_original",
        "defensor_original_nombre",
        "atacante",
        "defensor",
        "accion",
        "inicio",
        "fin",
        "casus_belli",
        "batallas",
        "bajas_totales",
        "objetivos_guerra",
        "participantes",
    ]));
    for war in &context.wars {
        let battles = war.battles.len();
        let losses: i64 = war.battles.iter().map(|b| b.total_losses).sum();
        let joined: Vec<String> = war
            .joined_countries
            .iter()
            .map(|c| {
                let side = match c.side {
                    crate::model::Side::Attacker => "atacante",
                    crate::model::Side::Defender => "defensor",
                };
                format!("{} ({side})", c.tag)
            })
            .collect();
        out.push_str(&csv_row(&[
            war.name.as_str(),
            bool_label(war.active),
            war.original_attacker.as_str(),
            &country_name(context, &war.original_attacker),
            war.original_defender.as_str(),
            &country_name(context, &war.original_defender),
            war.attacker.as_str(),
            war.defender.as_str(),
            war.action.as_str(),
            war.start_date.as_str(),
            war.end_date.as_str(),
            war.casus_belli.as_str(),
            &battles.to_string(),
            &losses.to_string(),
            &war.war_goals.len().to_string(),
            &joined.join(" | "),
        ]));
    }
    out
}

pub fn battles_csv(context: &WarContext) -> String {
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "guerra",
        "fecha",
        "batalla",
        "lugar",
        "tipo",
        "resultado",
        "atacante",
        "atacante_nombre",
        "atacante_lider",
        "atacante_bajas",
        "atacante_unidades",
        "defensor",
        "defensor_nombre",
        "defensor_lider",
        "defensor_bajas",
        "defensor_unidades",
        "bajas_totales",
    ]));
    for war in &context.wars {
        for battle in &war.battles {
            let units = |side: &crate::model::BattleSide| -> String {
                side.units
                    .iter()
                    .filter(|u| u.count > 0)
                    .map(|u| format!("{}:{}", u.unit_type, u.count))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let battle_type = match battle.battle_type {
                crate::model::BattleType::Land => "terrestre",
                crate::model::BattleType::Naval => "naval",
            };
            let result = match battle.result {
                Some(crate::model::BattleResult::Yes) => "victoria",
                Some(crate::model::BattleResult::No) => "derrota",
                None => "",
            };
            let a = &battle.attacker;
            let d = &battle.defender;
            out.push_str(&csv_row(&[
                war.name.as_str(),
                battle.date.as_str(),
                battle.name.as_str(),
                &battle.location.to_string(),
                battle_type,
                result,
                a.country.as_str(),
                &country_name(context, &a.country),
                a.leader.as_str(),
                &a.losses.to_string(),
                &units(a),
                d.country.as_str(),
                &country_name(context, &d.country),
                d.leader.as_str(),
                &d.losses.to_string(),
                &units(d),
                &battle.total_losses.to_string(),
            ]));
        }
    }
    out
}

pub fn countries_csv(context: &WarContext) -> String {
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "etiqueta",
        "nombre",
        "gobierno",
        "tiene_bandera",
    ]));
    for country in context.countries.values() {
        out.push_str(&csv_row(&[
            country.tag.as_str(),
            country.name.as_str(),
            country.government.as_str(),
            bool_label(country.has_flag),
        ]));
    }
    out
}

pub fn economy_summary_csv(context: &EconomyContext) -> String {
    let s = &context.summary;
    let rows: Vec<(&str, String)> = vec![
        ("poblacion_total", s.total_population.to_string()),
        ("pops", context.pop_count.to_string()),
        ("paises", s.countries_count.to_string()),
        ("bienes", s.goods_count.to_string()),
        ("pib_total", csv_float(s.total_gdp)),
        ("pib_avanzado", bool_label(s.gdp_advanced).to_string()),
        ("pib_total_real", csv_float(s.total_gdp_real)),
        ("deflactor_pib", csv_float(s.gdp_deflator)),
        ("pib_rgo", csv_float(s.gdp_sectors.rgo.nominal)),
        ("pib_fabrica", csv_float(s.gdp_sectors.factory.nominal)),
        ("pib_artesano", csv_float(s.gdp_sectors.artisan.nominal)),
        ("pib_real_rgo", csv_float(s.gdp_sectors.rgo.real)),
        ("pib_real_fabrica", csv_float(s.gdp_sectors.factory.real)),
        ("pib_real_artesano", csv_float(s.gdp_sectors.artisan.real)),
        ("consumo_total", csv_float(s.total_consumption)),
        ("exportacion_total", csv_float(s.total_export)),
        ("importacion_total", csv_float(s.total_import)),
        ("oferta_total", csv_float(s.total_supply)),
        ("ingresos_oro", s.gold_income.to_string()),
        ("oferta_mundial_valor", csv_float(s.world_product_supply)),
        (
            "consumo_mundial_valor",
            csv_float(s.world_product_consumption),
        ),
        ("demanda_mundial_valor", csv_float(s.world_product_demand)),
        (
            "demanda_maxima_mundial_valor",
            csv_float(s.world_product_max_demand),
        ),
        (
            "oferta_real_mundial_valor",
            csv_float(s.world_product_actual_supply),
        ),
        ("precio_medio_mundial", csv_float(s.world_avg_price)),
        (
            "precio_base_medio_mundial",
            csv_float(s.world_avg_base_price),
        ),
    ];
    let mut out = csv_row(&["metrica", "valor"]);
    for (metric, value) in rows {
        out.push_str(&csv_row(&[metric, value.as_str()]));
    }
    out
}

pub fn economy_countries_csv(context: &EconomyContext) -> String {
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "puesto",
        "etiqueta",
        "pais",
        "gobierno",
        "tiene_bandera",
        "pib",
        "pib_per_capita",
        "participacion_pib",
        "poblacion",
        "empleo_rgo",
        "empleo_fabrica",
        "desempleo_rgo",
        "desempleo_fabrica",
        "salario_rgo",
        "salario_fabrica",
        "ingresos_oro",
        "oferta_total",
        "vendido",
        "comprado",
        "exportado",
        "importado",
        "pib_real",
        "pib_real_per_capita",
        "deflactor_pib",
        "pib_rgo",
        "pib_fabrica",
        "pib_artesano",
        "pib_real_rgo",
        "pib_real_fabrica",
        "pib_real_artesano",
    ]));
    for c in &context.countries {
        out.push_str(&csv_row(&[
            c.rank.to_string().as_str(),
            c.tag.as_str(),
            c.name.as_str(),
            c.government.as_str(),
            bool_label(c.has_flag),
            csv_float(c.gdp).as_str(),
            csv_float(c.gdp_per_capita).as_str(),
            csv_float(c.gdp_part).as_str(),
            c.population.to_string().as_str(),
            c.employment_rgo.to_string().as_str(),
            c.employment_factory.to_string().as_str(),
            csv_float(c.unemployment_rgo).as_str(),
            csv_float(c.unemployment_factory).as_str(),
            csv_float(c.wages_rgo).as_str(),
            csv_float(c.wages_factory).as_str(),
            c.gold_income.to_string().as_str(),
            csv_float(c.total_supply).as_str(),
            csv_float(c.sold).as_str(),
            csv_float(c.bought).as_str(),
            csv_float(c.exported).as_str(),
            csv_float(c.imported).as_str(),
            csv_float(c.gdp_real).as_str(),
            csv_float(c.gdp_real_per_capita).as_str(),
            csv_float(c.gdp_deflator).as_str(),
            csv_float(c.gdp_sectors.rgo.nominal).as_str(),
            csv_float(c.gdp_sectors.factory.nominal).as_str(),
            csv_float(c.gdp_sectors.artisan.nominal).as_str(),
            csv_float(c.gdp_sectors.rgo.real).as_str(),
            csv_float(c.gdp_sectors.factory.real).as_str(),
            csv_float(c.gdp_sectors.artisan.real).as_str(),
        ]));
    }
    out
}

pub fn economy_products_csv(context: &EconomyContext) -> String {
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "nombre",
        "nombre_mostrado",
        "categoria",
        "precio_base",
        "precio",
        "precio_minimo",
        "precio_maximo",
        "inflacion",
        "sobreproduccion",
        "oferta",
        "consumo",
        "demanda",
        "demanda_maxima",
        "oferta_real",
        "tendencia",
        "cambio_precio",
        "fondo_mercado_mundial",
        "vendido_mundial",
        "valor_anadido",
        "valor_anadido_real",
    ]));
    for p in &context.products {
        out.push_str(&csv_row(&[
            p.name.as_str(),
            p.display_name.as_str(),
            p.category.as_str(),
            csv_float(p.base_price).as_str(),
            csv_float(p.price).as_str(),
            csv_float(p.min_price).as_str(),
            csv_float(p.max_price).as_str(),
            csv_float(p.inflation).as_str(),
            csv_float(p.overproduced).as_str(),
            csv_float(p.supply).as_str(),
            csv_float(p.consumption).as_str(),
            csv_float(p.demand).as_str(),
            csv_float(p.max_demand).as_str(),
            csv_float(p.actual_supply).as_str(),
            p.trend.as_str(),
            csv_float(p.price_change).as_str(),
            csv_float(p.worldmarket_pool).as_str(),
            csv_float(p.actual_sold_world).as_str(),
            csv_float(p.value_added).as_str(),
            csv_float(p.value_added_real).as_str(),
        ]));
    }
    out
}

// ---------------------------------------------------------------------------
// History exports
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryExportKind {
    SnapshotJson,
    ComparisonJson,
    ComparisonSummaryCsv,
    ComparisonCountriesCsv,
    ComparisonProductsCsv,
    ComparisonWarsCsv,
}

impl HistoryExportKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "snapshot-json" => Some(Self::SnapshotJson),
            "comparison-json" => Some(Self::ComparisonJson),
            "comparison-summary-csv" => Some(Self::ComparisonSummaryCsv),
            "comparison-countries-csv" => Some(Self::ComparisonCountriesCsv),
            "comparison-products-csv" => Some(Self::ComparisonProductsCsv),
            "comparison-wars-csv" => Some(Self::ComparisonWarsCsv),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::SnapshotJson => "snapshot-json",
            Self::ComparisonJson => "comparison-json",
            Self::ComparisonSummaryCsv => "comparison-summary-csv",
            Self::ComparisonCountriesCsv => "comparison-countries-csv",
            Self::ComparisonProductsCsv => "comparison-products-csv",
            Self::ComparisonWarsCsv => "comparison-wars-csv",
        }
    }

    pub fn is_csv(self) -> bool {
        matches!(
            self,
            Self::ComparisonSummaryCsv
                | Self::ComparisonCountriesCsv
                | Self::ComparisonProductsCsv
                | Self::ComparisonWarsCsv
        )
    }

    pub fn extension(self) -> &'static str {
        if self.is_csv() {
            "csv"
        } else {
            "json"
        }
    }

    pub fn needs_comparison(self) -> bool {
        self != Self::SnapshotJson
    }
}

pub fn export_snapshot_json(snapshot: &Snapshot) -> Result<String, String> {
    serde_json::to_string_pretty(snapshot).map_err(json_error)
}

pub fn export_comparison(
    kind: HistoryExportKind,
    comparison: &SnapshotComparison,
) -> Result<String, String> {
    Ok(match kind {
        HistoryExportKind::ComparisonJson => {
            serde_json::to_string_pretty(comparison).map_err(json_error)?
        }
        HistoryExportKind::ComparisonSummaryCsv => comparison_summary_csv(comparison),
        HistoryExportKind::ComparisonCountriesCsv => comparison_countries_csv(comparison),
        HistoryExportKind::ComparisonProductsCsv => comparison_products_csv(comparison),
        HistoryExportKind::ComparisonWarsCsv => comparison_wars_csv(comparison),
        HistoryExportKind::SnapshotJson => {
            return Err(
                "La exportación snapshot-json necesita un snapshot, no una comparación.".into(),
            );
        }
    })
}

pub fn comparison_summary_csv(cmp: &SnapshotComparison) -> String {
    let t = &cmp.totals;
    let mut out = csv_row(&["seccion", "metrica", "desde", "hasta", "variacion"]);
    let mut push = |section: &str, metric: &str, from: String, to: String, delta: String| {
        out.push_str(&csv_row(&[
            section,
            metric,
            from.as_str(),
            to.as_str(),
            delta.as_str(),
        ]));
    };
    push(
        "economia",
        "pib_total",
        csv_float(t.gdp_from),
        csv_float(t.gdp_to),
        csv_float(t.gdp_delta),
    );
    push(
        "economia",
        "pib_real_total",
        csv_float(t.gdp_real_from),
        csv_float(t.gdp_real_to),
        csv_float(t.gdp_real_delta),
    );
    push(
        "economia",
        "deflactor_pib",
        csv_float(t.gdp_deflator_from),
        csv_float(t.gdp_deflator_to),
        csv_float(t.gdp_deflator_delta),
    );
    let sector_rows = [
        ("pib_rgo", t.gdp_sectors_from.rgo, t.gdp_sectors_to.rgo),
        (
            "pib_fabrica",
            t.gdp_sectors_from.factory,
            t.gdp_sectors_to.factory,
        ),
        (
            "pib_artesano",
            t.gdp_sectors_from.artisan,
            t.gdp_sectors_to.artisan,
        ),
    ];
    for (name, from, to) in sector_rows {
        push(
            "economia",
            name,
            csv_float(from.nominal),
            csv_float(to.nominal),
            csv_float(to.nominal - from.nominal),
        );
    }
    let real_sector_rows = [
        ("pib_real_rgo", t.gdp_sectors_from.rgo, t.gdp_sectors_to.rgo),
        (
            "pib_real_fabrica",
            t.gdp_sectors_from.factory,
            t.gdp_sectors_to.factory,
        ),
        (
            "pib_real_artesano",
            t.gdp_sectors_from.artisan,
            t.gdp_sectors_to.artisan,
        ),
    ];
    for (name, from, to) in real_sector_rows {
        push(
            "economia",
            name,
            csv_float(from.real),
            csv_float(to.real),
            csv_float(to.real - from.real),
        );
    }
    push(
        "economia",
        "poblacion_total",
        t.population_from.to_string(),
        t.population_to.to_string(),
        t.population_delta.to_string(),
    );
    push(
        "economia",
        "pib_per_capita",
        csv_float(t.gdp_per_capita_from),
        csv_float(t.gdp_per_capita_to),
        csv_float(t.gdp_per_capita_delta),
    );
    push(
        "economia",
        "consumo_total",
        csv_float(t.consumption_from),
        csv_float(t.consumption_to),
        csv_float(t.consumption_delta),
    );
    push(
        "economia",
        "exportacion_total",
        csv_float(t.export_from),
        csv_float(t.export_to),
        csv_float(t.export_delta),
    );
    push(
        "economia",
        "importacion_total",
        csv_float(t.import_from),
        csv_float(t.import_to),
        csv_float(t.import_delta),
    );
    push(
        "economia",
        "ingresos_oro",
        t.gold_income_from.to_string(),
        t.gold_income_to.to_string(),
        t.gold_income_delta.to_string(),
    );
    push(
        "economia",
        "precio_medio_mundial",
        csv_float(t.world_avg_price_from),
        csv_float(t.world_avg_price_to),
        csv_float(t.world_avg_price_delta),
    );
    push(
        "guerras",
        "guerras",
        t.wars_from.to_string(),
        t.wars_to.to_string(),
        (t.wars_to as i64 - t.wars_from as i64).to_string(),
    );
    push(
        "guerras",
        "guerras_activas",
        t.active_wars_from.to_string(),
        t.active_wars_to.to_string(),
        t.active_wars_delta.to_string(),
    );
    push(
        "guerras",
        "batallas",
        t.battles_from.to_string(),
        t.battles_to.to_string(),
        t.battles_delta.to_string(),
    );
    push(
        "guerras",
        "bajas",
        t.battle_losses_from.to_string(),
        t.battle_losses_to.to_string(),
        t.battle_losses_delta.to_string(),
    );
    out
}

pub fn comparison_countries_csv(cmp: &SnapshotComparison) -> String {
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "etiqueta",
        "pais",
        "etiqueta_desde",
        "etiqueta_hasta",
        "linaje",
        "desde",
        "hasta",
        "presente_desde",
        "presente_hasta",
        "puesto_desde",
        "puesto_hasta",
        "pib_desde",
        "pib_hasta",
        "variacion_pib",
        "variacion_pib_pct",
        "poblacion_desde",
        "poblacion_hasta",
        "variacion_poblacion",
        "pib_per_capita_desde",
        "pib_per_capita_hasta",
        "variacion_pib_per_capita",
        "pib_real_desde",
        "pib_real_hasta",
        "variacion_pib_real",
        "deflactor_pib_desde",
        "deflactor_pib_hasta",
        "pib_rgo_desde",
        "pib_rgo_hasta",
        "pib_fabrica_desde",
        "pib_fabrica_hasta",
        "pib_artesano_desde",
        "pib_artesano_hasta",
        "pib_real_rgo_desde",
        "pib_real_rgo_hasta",
        "pib_real_fabrica_desde",
        "pib_real_fabrica_hasta",
        "pib_real_artesano_desde",
        "pib_real_artesano_hasta",
    ]));
    for c in &cmp.countries {
        out.push_str(&csv_row(&[
            c.tag.as_str(),
            c.name.as_str(),
            c.from_tag.as_deref().unwrap_or(""),
            c.to_tag.as_deref().unwrap_or(""),
            c.lineage.as_deref().unwrap_or(""),
            cmp.from.game_date.as_str(),
            cmp.to.game_date.as_str(),
            bool_label(c.present_from),
            bool_label(c.present_to),
            opt_usize(c.rank_from).as_str(),
            opt_usize(c.rank_to).as_str(),
            csv_float(c.gdp_from).as_str(),
            csv_float(c.gdp_to).as_str(),
            csv_float(c.gdp_delta).as_str(),
            opt_num(c.gdp_pct).as_str(),
            c.population_from.to_string().as_str(),
            c.population_to.to_string().as_str(),
            c.population_delta.to_string().as_str(),
            csv_float(c.gdp_per_capita_from).as_str(),
            csv_float(c.gdp_per_capita_to).as_str(),
            csv_float(c.gdp_per_capita_delta).as_str(),
            csv_float(c.gdp_real_from).as_str(),
            csv_float(c.gdp_real_to).as_str(),
            csv_float(c.gdp_real_delta).as_str(),
            csv_float(c.gdp_deflator_from).as_str(),
            csv_float(c.gdp_deflator_to).as_str(),
            csv_float(c.gdp_sectors_from.rgo.nominal).as_str(),
            csv_float(c.gdp_sectors_to.rgo.nominal).as_str(),
            csv_float(c.gdp_sectors_from.factory.nominal).as_str(),
            csv_float(c.gdp_sectors_to.factory.nominal).as_str(),
            csv_float(c.gdp_sectors_from.artisan.nominal).as_str(),
            csv_float(c.gdp_sectors_to.artisan.nominal).as_str(),
            csv_float(c.gdp_sectors_from.rgo.real).as_str(),
            csv_float(c.gdp_sectors_to.rgo.real).as_str(),
            csv_float(c.gdp_sectors_from.factory.real).as_str(),
            csv_float(c.gdp_sectors_to.factory.real).as_str(),
            csv_float(c.gdp_sectors_from.artisan.real).as_str(),
            csv_float(c.gdp_sectors_to.artisan.real).as_str(),
        ]));
    }
    out
}

pub fn comparison_products_csv(cmp: &SnapshotComparison) -> String {
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "nombre",
        "nombre_mostrado",
        "categoria",
        "precio_desde",
        "precio_hasta",
        "variacion_precio",
        "variacion_precio_pct",
        "inflacion_desde",
        "inflacion_hasta",
        "variacion_inflacion",
        "oferta_desde",
        "oferta_hasta",
        "variacion_oferta",
        "demanda_desde",
        "demanda_hasta",
        "variacion_demanda",
        "consumo_desde",
        "consumo_hasta",
        "variacion_consumo",
    ]));
    for p in &cmp.products {
        out.push_str(&csv_row(&[
            p.name.as_str(),
            p.display_name.as_str(),
            p.category.as_str(),
            csv_float(p.price_from).as_str(),
            csv_float(p.price_to).as_str(),
            csv_float(p.price_delta).as_str(),
            opt_num(p.price_pct).as_str(),
            csv_float(p.inflation_from).as_str(),
            csv_float(p.inflation_to).as_str(),
            csv_float(p.inflation_delta).as_str(),
            csv_float(p.supply_from).as_str(),
            csv_float(p.supply_to).as_str(),
            csv_float(p.supply_delta).as_str(),
            csv_float(p.demand_from).as_str(),
            csv_float(p.demand_to).as_str(),
            csv_float(p.demand_delta).as_str(),
            csv_float(p.consumption_from).as_str(),
            csv_float(p.consumption_to).as_str(),
            csv_float(p.consumption_delta).as_str(),
        ]));
    }
    out
}

pub fn comparison_wars_csv(cmp: &SnapshotComparison) -> String {
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "estado",
        "guerra",
        "activa",
        "atacante_original",
        "defensor_original",
        "inicio",
        "fin",
        "casus_belli",
        "batallas",
        "bajas",
    ]));
    let mut push = |status: &str, war: &SnapshotWar| {
        out.push_str(&csv_row(&[
            status,
            war.name.as_str(),
            bool_label(war.active),
            war.original_attacker.as_str(),
            war.original_defender.as_str(),
            war.start_date.as_str(),
            war.end_date.as_str(),
            war.casus_belli.as_str(),
            war.battles.to_string().as_str(),
            war.losses.to_string().as_str(),
        ]));
    };
    for war in &cmp.wars_started {
        push("iniciada", war);
    }
    for war in &cmp.wars_ended {
        push("finalizada", war);
    }
    for war in &cmp.wars_ongoing {
        push("en_curso", war);
    }
    out
}

/// Human-readable totals delta list used by tests and potential summaries.
pub fn totals_delta_rows(t: &TotalsComparison) -> Vec<(&'static str, f64)> {
    vec![
        ("pib", t.gdp_delta),
        ("pib_real", t.gdp_real_delta),
        ("deflactor_pib", t.gdp_deflator_delta),
        ("poblacion", t.population_delta as f64),
        ("pib_per_capita", t.gdp_per_capita_delta),
        ("consumo", t.consumption_delta),
        ("exportacion", t.export_delta),
        ("importacion", t.import_delta),
        ("ingresos_oro", t.gold_income_delta as f64),
        ("precio_medio", t.world_avg_price_delta),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::CountryInfo;
    use crate::economy::{EconomyCountry, EconomyProduct, EconomySummary};
    use crate::history::compare_snapshots;
    use crate::model::{Battle, BattleSide, BattleType, JoinedCountry, SaveMetadata, Side, War};
    use std::collections::BTreeMap;

    #[test]
    fn csv_escaping_and_numbers() {
        assert_eq!(csv_field("simple"), "simple");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_field("line\nbreak"), "\"line\nbreak\"");
        assert_eq!(csv_field(" padded "), "\" padded \"");
        assert_eq!(csv_row(&["a", "b,c"]), "a,\"b,c\"\r\n");
        assert_eq!(csv_float(2.0), "2");
        assert_eq!(csv_float(2.5000), "2.5");
        assert_eq!(csv_float(-0.0), "0");
        assert_eq!(csv_float(f64::NAN), "0");
        assert_eq!(csv_float(1.23456), "1.2346");
        assert!(with_utf8_bom("x").starts_with('\u{feff}'));
        assert_eq!(with_utf8_bom(&with_utf8_bom("x")), "\u{feff}x");
    }

    fn sample_war_context() -> WarContext {
        let war = War {
            name: "Guerra, \"de\" prueba".to_string(),
            active: true,
            original_attacker: "MEX".to_string(),
            original_defender: "TEX".to_string(),
            attacker: "MEX".to_string(),
            defender: "TEX".to_string(),
            action: String::new(),
            start_date: "1840.1.1".to_string(),
            end_date: String::new(),
            casus_belli: "conquest".to_string(),
            original_wargoal: Default::default(),
            joined_countries: vec![JoinedCountry {
                tag: "MEX".to_string(),
                side: Side::Attacker,
                start_date: "1840.1.1".to_string(),
                end_date: String::new(),
            }],
            battles: vec![Battle {
                date: "1840.3.1".to_string(),
                name: "Batalla".to_string(),
                location: 42,
                result: Some(crate::model::BattleResult::Yes),
                battle_type: BattleType::Land,
                attacker: BattleSide {
                    country: "MEX".to_string(),
                    leader: "Santa Anna".to_string(),
                    units: vec![crate::model::Unit {
                        unit_type: "infantry".to_string(),
                        count: 5000,
                    }],
                    losses: 100,
                },
                defender: BattleSide {
                    country: "TEX".to_string(),
                    leader: "Houston".to_string(),
                    units: vec![],
                    losses: 50,
                },
                total_losses: 150,
            }],
            war_goals: vec![],
        };
        let mut countries = BTreeMap::new();
        countries.insert(
            "MEX".to_string(),
            CountryInfo {
                tag: "MEX".to_string(),
                name: "México".to_string(),
                government: "republic".to_string(),
                has_flag: true,
            },
        );
        WarContext {
            metadata: SaveMetadata {
                date: "1841.9.1".to_string(),
                player: "MEX".to_string(),
                start_date: "1836.1.1".to_string(),
            },
            wars: vec![war],
            countries,
            mods: vec![],
            save_mod: None,
        }
    }

    fn sample_economy() -> EconomyContext {
        EconomyContext {
            metadata: SaveMetadata {
                date: "1841.9.1".to_string(),
                player: "MEX".to_string(),
                start_date: "1836.1.1".to_string(),
            },
            pop_count: 5,
            summary: EconomySummary {
                total_gdp: 123.45,
                total_population: 10,
                goods_count: 1,
                countries_count: 1,
                ..Default::default()
            },
            countries: vec![EconomyCountry {
                tag: "MEX".to_string(),
                name: "México".to_string(),
                rank: 1,
                gdp: 123.45,
                gdp_per_capita: 12.345,
                population: 10,
                ..Default::default()
            }],
            products: vec![EconomyProduct {
                name: "timber".to_string(),
                display_name: "Madera".to_string(),
                category: "raw_material_goods".to_string(),
                price: 1.5,
                inflation: 12.5,
                ..Default::default()
            }],
            spheres: Vec::new(),
            mods: vec![],
            save_mod: None,
            culture_names: BTreeMap::new(),
            religion_names: BTreeMap::new(),
        }
    }

    #[test]
    fn exports_wars_and_economy() {
        let wars = sample_war_context();
        let eco = sample_economy();

        let json = export_analysis(ExportKind::WarsJson, Some(&wars), None).unwrap();
        assert!(json.contains("\"Guerra, \\\"de\\\" prueba\""));
        let csv = export_analysis(ExportKind::WarsCsv, Some(&wars), None).unwrap();
        assert!(csv.starts_with("guerra,activa,"));
        assert!(csv.contains("\"Guerra, \"\"de\"\" prueba\",sí,MEX,México,"));
        assert!(battles_csv(&wars)
            .contains("Batalla,42,terrestre,victoria,MEX,México,Santa Anna,100,infantry:5000"));
        assert!(countries_csv(&wars).contains("MEX,México,republic,sí\r\n"));

        assert!(export_analysis(ExportKind::EconomyJson, Some(&wars), None).is_err());
        assert!(export_analysis(ExportKind::WarsCsv, None, Some(&eco)).is_err());
        let sum = export_analysis(ExportKind::EconomySummaryCsv, None, Some(&eco)).unwrap();
        assert!(sum.contains("pib_total,123.45\r\n"));
        let countries = economy_countries_csv(&eco);
        assert!(countries.contains("1,MEX,México,,no,123.45,12.345,0,10,"));
        let products = economy_products_csv(&eco);
        assert!(products.contains("timber,Madera,raw_material_goods,0,1.5,0,0,12.5,"));
        let parsed = serde_json::from_str::<EconomyContext>(
            &export_analysis(ExportKind::EconomyJson, None, Some(&eco)).unwrap(),
        )
        .unwrap();
        assert_eq!(parsed.summary.total_gdp, 123.45);
    }

    #[test]
    fn exports_history_snapshots_and_comparisons() {
        let wars = sample_war_context();
        let eco = sample_economy();
        let snap_a = crate::history::build_snapshot(
            "a".into(),
            1000,
            std::path::Path::new("a.v2"),
            &wars,
            Some(&eco),
        );
        let mut wars_b = sample_war_context();
        wars_b.metadata.date = "1842.1.1".to_string();
        wars_b.wars.clear();
        let mut eco_b = sample_economy();
        eco_b.summary.total_gdp = 200.0;
        eco_b.summary.total_population = 20;
        eco_b.countries[0].gdp = 200.0;
        eco_b.countries[0].population = 20;
        eco_b.products[0].price = 3.0;
        let snap_b = crate::history::build_snapshot(
            "b".into(),
            2000,
            std::path::Path::new("b.v2"),
            &wars_b,
            Some(&eco_b),
        );
        let cmp = compare_snapshots(&snap_a, &snap_b);

        let json = export_snapshot_json(&snap_a).unwrap();
        assert!(json.contains("\"gameDate\": \"1841.9.1\""));
        let cmp_json = export_comparison(HistoryExportKind::ComparisonJson, &cmp).unwrap();
        assert!(cmp_json.contains("\"gdpDelta\""));
        assert!(export_comparison(HistoryExportKind::SnapshotJson, &cmp).is_err());

        let summary = comparison_summary_csv(&cmp);
        assert!(summary.starts_with("seccion,metrica,desde,hasta,variacion\r\n"));
        assert!(summary.contains("economia,pib_total,123.45,200,76.55\r\n"));
        let countries = comparison_countries_csv(&cmp);
        assert!(countries
            .contains("MEX,México,MEX,MEX,,1841.9.1,1842.1.1,sí,sí,1,1,123.45,200,76.55,62.0089,"));
        let products = comparison_products_csv(&cmp);
        assert!(products.contains("timber,Madera,raw_material_goods,1.5,3,1.5,100,12.5,12.5,0,"));
        let wars_csv = comparison_wars_csv(&cmp);
        assert!(wars_csv.contains("finalizada,\"Guerra, \"\"de\"\" prueba\","));
        assert!(wars_csv.contains(",150\r\n"));
    }
}

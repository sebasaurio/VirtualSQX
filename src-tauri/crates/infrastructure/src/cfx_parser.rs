//! Parser de proyectos personalizados de StrategyQuant X (`.cfx`).
//!
//! Formato real (verificado con una muestra de SQX):
//! - Un `.cfx` es un ZIP binario que contiene `config.xml` (metadatos del
//!   proyecto: nombre, versión, lista de tareas y databanks) y un XML por
//!   cada tarea (`Build-Task3.xml`, `Retest-Task1.xml`, ...).
//! - Cada XML de tarea es un `<Settings>` con la sección propia de la tarea
//!   (p.ej. `<SaveToFiles>`, `<GoToTask>`, `<ClearDatabanks>`, `<WhatToBuild>`)
//!   más secciones compartidas (`<CrossChecks>`, `<Resources>`).

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::LazyLock;

use regex::Regex;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use quick_xml::XmlVersion;
use sqx_application::ports::{CfxParser, TaskDetail};
use sqx_domain::custom_project::{ParsedDatabank, ParsedTask, ProjectMetadata, ProjectTaskType};

const MAX_CONFIG_XML_BYTES: u64 = 2 * 1024 * 1024;
const MAX_TASK_XML_BYTES: u64 = 8 * 1024 * 1024;
const MAX_PROJECT_XML_BYTES: usize = 32 * 1024 * 1024;

/// Implementación del parser de `.cfx` basada en el formato real de SQX.
#[derive(Debug, Default)]
pub struct CfxParserImpl;

impl CfxParser for CfxParserImpl {
    fn parse(&self, bytes: &[u8]) -> Option<ProjectMetadata> {
        let config = read_zip_entry(bytes, "config.xml")?;
        parse_config(&config)
    }

    fn parse_task_detail(&self, xml_text: &str) -> TaskDetail {
        parse_task_detail(xml_text)
    }

    fn read_task_xmls(&self, bytes: &[u8]) -> Option<HashMap<String, String>> {
        read_zip_entries(bytes)
    }

    fn rewrite_project_name(&self, bytes: &[u8], new_name: &str) -> Option<Vec<u8>> {
        rewrite_project_name(bytes, new_name)
    }
}

// ---------------------------------------------------------------------------
// ZIP
// ---------------------------------------------------------------------------

/// Lee el contenido de una entrada concreta del ZIP (UTF-8).
fn read_zip_entry(bytes: &[u8], name: &str) -> Option<String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let entry = zip.by_name(name).ok()?;
    if entry.size() > MAX_CONFIG_XML_BYTES {
        return None;
    }
    let mut buf = String::new();
    entry.take(MAX_CONFIG_XML_BYTES + 1).read_to_string(&mut buf).ok()?;
    if buf.len() as u64 > MAX_CONFIG_XML_BYTES {
        return None;
    }
    Some(buf)
}

/// Lee el contenido de todas las entradas del ZIP (nombre -> texto).
fn read_zip_entries(bytes: &[u8]) -> Option<HashMap<String, String>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut map = HashMap::new();
    let mut total_xml_bytes = 0usize;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).ok()?;
        let name = entry.name().to_string();
        if !name.to_ascii_lowercase().ends_with(".xml") {
            continue;
        }
        if entry.size() > MAX_TASK_XML_BYTES {
            return None;
        }
        let mut buf = String::new();
        entry
            .take(MAX_TASK_XML_BYTES + 1)
            .read_to_string(&mut buf)
            .ok()?;
        if buf.len() as u64 > MAX_TASK_XML_BYTES {
            return None;
        }
        total_xml_bytes = total_xml_bytes.checked_add(buf.len())?;
        if total_xml_bytes > MAX_PROJECT_XML_BYTES {
            return None;
        }
        map.insert(name, buf);
    }
    Some(map)
}

// ---------------------------------------------------------------------------
// config.xml -> ProjectMetadata
// ---------------------------------------------------------------------------

/// Extrae un atributo `key="value"` de una cadena de atributos XML.
fn attr(attrs: &str, key: &str) -> Option<String> {
    let pattern = format!(r#"\b{}\s*=\s*"([^"]*)""#, regex::escape(key));
    let re = Regex::new(&pattern).ok()?;
    re.captures(attrs)
        .map(|c| c[1].to_string())
        .filter(|s| !s.is_empty())
}

fn parse_config(config: &str) -> Option<ProjectMetadata> {
    let mut reader = Reader::from_str(config);
    reader.config_mut().trim_text(true);
    let mut display_name = None;
    let mut sqx_version = None;
    let mut tasks = Vec::new();
    let mut databanks = Vec::new();
    loop {
        let event = reader.read_event().ok()?;
        let element = match event {
            Event::Start(ref element) | Event::Empty(ref element) => element,
            Event::Eof => break,
            _ => continue,
        };
        let name = element.local_name();
        let name = std::str::from_utf8(name.as_ref()).ok()?;
        let attrs = parse_xml_attrs(&reader, element)?;

        match name {
            "Project" if display_name.is_none() => {
                display_name = attrs.get("name").cloned();
                sqx_version = attrs.get("version").cloned();
            }
            "Task" => {
                let task_type = ProjectTaskType::from_raw_str(
                    attrs.get("type").map(String::as_str).unwrap_or_default(),
                );
                let task_name = attrs.get("name").cloned().unwrap_or_default();
                let task_xml_file = attrs.get("taskXMLFile").cloned().unwrap_or_default();
                if !task_name.is_empty() || task_type != ProjectTaskType::Other {
                    tasks.push(ParsedTask {
                        position: tasks.len() as i64,
                        task_type,
                        name: task_name,
                        title: attrs.get("title").cloned(),
                        active: attrs.get("active").is_some_and(|value| value.eq_ignore_ascii_case("true")),
                        sample_name: attrs.get("sampleName").cloned(),
                        task_xml_file,
                    });
                }
            }
            "Databank" => databanks.push(ParsedDatabank {
                position: databanks.len() as i64,
                name: attrs.get("name").cloned().unwrap_or_default(),
                view: attrs.get("view").cloned(),
                sync_type: attrs.get("syncType").cloned(),
            }),
            _ => {}
        }
    }

    Some(ProjectMetadata {
        display_name: display_name.unwrap_or_default(),
        sqx_version,
        tasks,
        databanks,
    })
}

fn parse_xml_attrs(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Option<HashMap<String, String>> {
    element
        .attributes()
        .map(|attribute| {
            let attribute = attribute.ok()?;
            let key = std::str::from_utf8(attribute.key.as_ref()).ok()?.to_string();
            let value = attribute
                .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
                .ok()?
                .into_owned();
            Some((key, value))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// XML de tarea -> TaskDetail
// ---------------------------------------------------------------------------

static RE_SAVETOFILES_DIR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<DestDirectorySqx>([^<]*)</DestDirectorySqx>"#).expect("valid regex")
});
static RE_SAVETOFILES_DIR_SC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<DestDirectorySC>([^<]*)</DestDirectorySC>"#).expect("valid regex")
});
static RE_SAVETOFILES_SQX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<SaveInSqxFormat>([^<]*)</SaveInSqxFormat>"#).expect("valid regex")
});
static RE_SAVETOFILES_SRC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<SaveSourceCode\b[^>]*type="([^"]*)"[^>]*>[^<]*</SaveSourceCode>"#)
        .expect("valid regex")
});
static RE_SAVETOFILES_MN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<MNValue>([^<]*)</MNValue>"#).expect("valid regex"));
static RE_SAVETOFILES_DATA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Data>([^<]*)</Data>"#).expect("valid regex"));
static RE_SAVETOFILES_INPUT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<Databank\s+label="Input databank"[^>]*\bname="([^"]*)"[^>]*\bvalue="([^"]*)""#)
        .expect("valid regex")
});
static RE_GOTOTASK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<GoToTask\b([^>]*)>"#).expect("valid regex"));
static RE_CLEAR_DATABANK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Databank\b[^>]*name="([^"]*)""#).expect("valid regex"));
static RE_MM_METHOD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<Method\s+type="([^"]*)"[^>]*use="true""#).expect("valid regex")
});
static RE_MONEY_MGMT_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)<MoneyManagement>(.*?)</MoneyManagement>").expect("valid regex")
});
static RE_INITIAL_CAPITAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<InitialCapital>([^<]*)</InitialCapital>"#).expect("valid regex")
});
static RE_MAX_DRAWDOWN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<RiskManagement\b[^>]*maxDrawdown="([^"]*)""#).expect("valid regex")
});
static RE_RANKING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Ranking\s+type="([^"]+)""#).expect("valid regex"));
static RE_MAX_STRATEGIES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<MaxStrategies>([^<]*)</MaxStrategies>"#).expect("valid regex"));
static RE_SETUP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Setup\b([^>]*)>"#).expect("valid regex"));
static RE_CHART_DATA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<Chart\s+symbol="([^"]*)"\s+timeframe="([^"]*)"[^>]*\bspread="([^"]*)""#)
        .expect("valid regex")
});
static RE_ACCEPTANCE_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)<AcceptanceSettings>(.*?)</AcceptanceSettings>").expect("valid regex")
});
static RE_CONDITION_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<Condition\s+use="true">(.*?)</Condition>"#).expect("valid regex")
});
static RE_COLUMN_VALUE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Column-Value\b[^>]*\bcolumn="([^"]+)""#).expect("valid regex"));
static RE_NUMERIC_VALUE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Numeric-Value\s+value="([^"]*)""#).expect("valid regex"));
static RE_COMPARATOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Comparator\s+value="([^"]*)""#).expect("valid regex"));
static RE_BROKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Broker\b[^>]*name="([^"]*)""#).expect("valid regex"));
static RE_RESOURCE_SYMBOL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Symbol\b[^>]*name="([^"]+)""#).expect("valid regex"));
static RE_STRATEGY_TYPE_IMPROVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<StrategyType\b[^>]*improveDatabank="([^"]*)""#).expect("valid regex")
});
static RE_MARKET_SIDES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<MarketSides\s+type="([^"]*)""#).expect("valid regex"));
static RE_RULES_CHART: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Chart name="Main chart"([^>]*)>"#).expect("valid regex"));
static RE_OPTIMIZATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Optimization\b([^>]*)>"#).expect("valid regex"));
static RE_SIMPLE_OPTIMIZATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<SimpleOptimization\b([^>]*)>"#).expect("valid regex"));
static RE_WHAT_TO_PARAM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)<WhatToParametrize[^>]*>(.*?)</WhatToParametrize>").expect("valid regex")
});
static RE_PARAM_TRUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"<([A-Za-z][A-Za-z0-9]*)>true</[A-Za-z][A-Za-z0-9]*>").expect("valid regex")
});
static RE_OPT_DATABANK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<Databank\s+label="(Input|Output) databank"[^>]*\bvalue="([^"]*)""#)
        .expect("valid regex")
});
static RE_BLOCK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Block\b([^>]*)>"#).expect("valid regex"));
static RE_BLOCK_CATEGORY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\bcategory="([^"]+)""#).expect("valid regex"));
static RE_NOTES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Notes>([\s\S]*?)</Notes>"#).expect("valid regex"));

/// Nombres de los cross-checks de SQX.
const CROSSCHECK_NAMES: &[&str] = &[
    "RetestOnAdditionalMarkets",
    "WhatIf",
    "MonteCarloManipulation",
    "MonteCarloRetest",
    "OptProfileSysParamPermutation",
    "WalkForwardOptimization",
    "WalkForwardMatrix",
    "RetestWithHigherPrecision",
    "SequentialOptimization",
];

fn parse_task_detail(xml_text: &str) -> TaskDetail {
    let mut detail = TaskDetail {
        task_xml_file: String::new(),
        task_type: root_element(xml_text),
        key_values: Vec::new(),
        notes_html: None,
    };

    // Secciones comunes a Build / Retest / Optimize.
    extract_backtest_data(xml_text, &mut detail.key_values);
    extract_money_management(xml_text, &mut detail.key_values);
    extract_rankings(xml_text, &mut detail.key_values);
    extract_acceptance_criteria(xml_text, &mut detail.key_values);
    extract_resources(xml_text, &mut detail.key_values);

    match detail.task_type.as_str() {
        "SaveToFiles" => {
            push_value(
                &mut detail.key_values,
                "Directorio SQX",
                RE_SAVETOFILES_DIR
                    .captures(xml_text)
                    .map(|c| c[1].to_string()),
            );
            push_value(
                &mut detail.key_values,
                "Directorio MT5 (código)",
                RE_SAVETOFILES_DIR_SC
                    .captures(xml_text)
                    .map(|c| c[1].to_string()),
            );
            push_value(
                &mut detail.key_values,
                "Guardar .sqx",
                RE_SAVETOFILES_SQX
                    .captures(xml_text)
                    .map(|c| c[1].to_string()),
            );
            if let Some(cap) = RE_SAVETOFILES_SRC.captures(xml_text) {
                if xml_text.contains("<SaveSourceCode")
                    && xml_text.contains(">true</SaveSourceCode>")
                {
                    detail
                        .key_values
                        .push(("Guardar código".to_string(), cap[1].trim().to_string()));
                }
            }
            push_value(
                &mut detail.key_values,
                "Magic number",
                RE_SAVETOFILES_MN
                    .captures(xml_text)
                    .map(|c| c[1].to_string()),
            );
            push_value(
                &mut detail.key_values,
                "Datos",
                RE_SAVETOFILES_DATA
                    .captures(xml_text)
                    .map(|c| c[1].to_string()),
            );
            if let Some(cap) = RE_SAVETOFILES_INPUT.captures(xml_text) {
                detail
                    .key_values
                    .push(("Databank entrada".to_string(), cap[2].to_string()));
            }
        }
        "GoToTask" => {
            push_value(
                &mut detail.key_values,
                "Ir a tarea",
                RE_GOTOTASK
                    .captures(xml_text)
                    .and_then(|c| attr(&c[1], "task")),
            );
        }
        "ClearDatabanks" => {
            let names: Vec<String> = RE_CLEAR_DATABANK
                .captures_iter(xml_text)
                .map(|c| c[1].to_string())
                .collect();
            if !names.is_empty() {
                detail
                    .key_values
                    .push(("Databanks a limpiar".to_string(), names.join(", ")));
            }
        }
        "Build" => extract_build_specific(xml_text, &mut detail.key_values),
        "Optimize" => extract_optimize_specific(xml_text, &mut detail.key_values),
        _ => {}
    }

    if let Some(cap) = RE_NOTES.captures(xml_text) {
        let notes = cap[1].trim().to_string();
        if !notes.is_empty() {
            // Las notas vienen HTML-encoded en el XML (`&lt;b&gt;`); se decodifican
            // para que el frontend pueda renderizarlas como HTML real.
            detail.notes_html = Some(decode_entities(&notes));
        }
    }

    detail
}

/// Añade un par etiqueta -> valor si el valor no está vacío.
fn push_value(kvs: &mut Vec<(String, String)>, label: &str, value: Option<String>) {
    if let Some(v) = value {
        let v = v.trim().to_string();
        if !v.is_empty() {
            kvs.push((label.to_string(), v));
        }
    }
}

/// Decodifica entidades HTML simples (`&lt;`, `&gt;`, `&amp;`, `&quot;`, `&apos;`,
/// `&nbsp;` y numéricas decimales `&#NN;`). El orden importa: `&amp;` al final.
fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        if let Some(end) = after.find(';') {
            let entity = &after[1..end];
            let decoded: Option<char> = match entity {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "amp" => Some('&'),
                _ => entity
                    .strip_prefix('#')
                    .and_then(|n| n.parse::<u32>().ok())
                    .and_then(char::from_u32),
            };
            match decoded {
                Some(c) => {
                    out.push(c);
                    rest = &after[end + 1..];
                }
                None => {
                    out.push('&');
                    rest = &after[1..];
                }
            }
        } else {
            out.push('&');
            rest = &after[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Datos de backtest: símbolo/timeframe/spread del chart principal y el
/// rango de fechas, motor y slippage del primer `<Setup>`.
fn extract_backtest_data(xml_text: &str, kvs: &mut Vec<(String, String)>) {
    if let Some(cap) = RE_CHART_DATA.captures(xml_text) {
        let symbol = cap[1].trim();
        let tf = cap[2].trim();
        if !symbol.is_empty() && !tf.is_empty() {
            kvs.push(("Símbolo".to_string(), format!("{symbol} · {tf}")));
        }
        push_value(kvs, "Spread", Some(cap[3].to_string()));
    }
    if let Some(cap) = RE_SETUP.captures(xml_text) {
        let attrs = &cap[1];
        if let (Some(from), Some(to)) = (attr(attrs, "dateFrom"), attr(attrs, "dateTo")) {
            kvs.push(("Datos".to_string(), format!("{from} → {to}")));
        }
        push_value(kvs, "Motor", attr(attrs, "engine"));
        push_value(kvs, "Slippage", attr(attrs, "slippage"));
    }
}

/// Gestión de dinero: método activo, capital inicial y max drawdown.
fn extract_money_management(xml_text: &str, kvs: &mut Vec<(String, String)>) {
    if let Some(block) = RE_MONEY_MGMT_BLOCK
        .captures(xml_text)
        .map(|c| c[1].to_string())
    {
        if let Some(cap) = RE_MM_METHOD.captures(&block) {
            kvs.push(("Gestión de dinero".to_string(), cap[1].trim().to_string()));
        }
    }
    push_value(
        kvs,
        "Capital inicial",
        RE_INITIAL_CAPITAL
            .captures(xml_text)
            .map(|c| c[1].to_string()),
    );
    push_value(
        kvs,
        "Max drawdown",
        RE_MAX_DRAWDOWN.captures(xml_text).map(|c| c[1].to_string()),
    );
}

/// Ranking / fitness y máximo de estrategias.
fn extract_rankings(xml_text: &str, kvs: &mut Vec<(String, String)>) {
    push_value(
        kvs,
        "Ranking",
        RE_RANKING.captures(xml_text).map(|c| c[1].to_string()),
    );
    push_value(
        kvs,
        "Máx. estrategias",
        RE_MAX_STRATEGIES
            .captures(xml_text)
            .map(|c| c[1].to_string()),
    );
}

/// Cross-checks activos y criterios de aceptación (`AcceptanceSettings`).
fn extract_acceptance_criteria(xml_text: &str, kvs: &mut Vec<(String, String)>) {
    let active: Vec<&str> = CROSSCHECK_NAMES
        .iter()
        .copied()
        .filter(|name| {
            let pattern = format!(r#"<{name}\b[^>]*use="true""#);
            Regex::new(&pattern)
                .ok()
                .map(|re| re.is_match(xml_text))
                .unwrap_or(false)
        })
        .collect();
    if !active.is_empty() {
        kvs.push(("Cross-checks activos".to_string(), active.join(", ")));
    }

    let mut criteria = Vec::new();
    for accept in RE_ACCEPTANCE_BLOCK.captures_iter(xml_text) {
        for cond in RE_CONDITION_BLOCK.captures_iter(&accept[1]) {
            let body = &cond[1];
            let column = RE_COLUMN_VALUE.captures(body).map(|c| c[1].to_string());
            let num = RE_NUMERIC_VALUE.captures(body).map(|c| c[1].to_string());
            let op = RE_COMPARATOR
                .captures(body)
                .map(|c| decode_entities(&c[1]))
                .unwrap_or_default();
            if let (Some(col), Some(num)) = (column, num) {
                criteria.push(format!("{col} {op} {num}"));
            }
        }
    }
    if !criteria.is_empty() {
        kvs.push(("Criterios de aceptación".to_string(), criteria.join(" · ")));
    }
}

/// Broker e instrumentos declarados en `<Resources>`.
fn extract_resources(xml_text: &str, kvs: &mut Vec<(String, String)>) {
    if let Some(cap) = RE_BROKER.captures(xml_text) {
        let name = cap[1]
            .trim()
            .trim_matches('[')
            .trim_matches(']')
            .to_string();
        if !name.is_empty() {
            kvs.push(("Broker".to_string(), name));
        }
    }
    let mut syms = Vec::new();
    for c in RE_RESOURCE_SYMBOL.captures_iter(xml_text) {
        let s = c[1].to_string();
        if !syms.contains(&s) {
            syms.push(s);
        }
        if syms.len() >= 5 {
            break;
        }
    }
    if !syms.is_empty() {
        kvs.push(("Instrumentos".to_string(), syms.join(", ")));
    }
}

/// Específico de una tarea Build: lado de mercado, databank a mejorar,
/// complejidad de reglas y firma de bloques.
fn extract_build_specific(xml_text: &str, kvs: &mut Vec<(String, String)>) {
    push_value(
        kvs,
        "Lado de mercado",
        RE_MARKET_SIDES.captures(xml_text).map(|c| c[1].to_string()),
    );
    push_value(
        kvs,
        "Mejorar databank",
        RE_STRATEGY_TYPE_IMPROVE
            .captures(xml_text)
            .map(|c| c[1].to_string()),
    );
    if let Some(cap) = RE_RULES_CHART.captures(xml_text) {
        let attrs = &cap[1];
        if let (Some(minc), Some(maxc)) =
            (attr(attrs, "minConditions"), attr(attrs, "maxConditions"))
        {
            kvs.push(("Condiciones".to_string(), format!("{minc}–{maxc}")));
        }
        if let (Some(minp), Some(maxp)) = (attr(attrs, "minPeriod"), attr(attrs, "maxPeriod")) {
            kvs.push(("Período".to_string(), format!("{minp}–{maxp}")));
        }
    }
    extract_block_summary(xml_text, kvs);
}

/// Resumen de la sección `<Blocks>`: totales, activos y categorías.
fn extract_block_summary(xml_text: &str, kvs: &mut Vec<(String, String)>) {
    let blocks: Vec<String> = RE_BLOCK
        .captures_iter(xml_text)
        .map(|c| c[1].to_string())
        .collect();
    if blocks.is_empty() {
        return;
    }
    let total = blocks.len();
    let used = blocks
        .iter()
        .filter(|b| b.contains(r#"use="true""#))
        .count();
    kvs.push(("Bloques".to_string(), format!("{used} activos de {total}")));
    let mut cats = Vec::new();
    for b in &blocks {
        if let Some(cat) = RE_BLOCK_CATEGORY.captures(b) {
            let cat = cat[1].to_string();
            if !cats.contains(&cat) {
                cats.push(cat);
            }
        }
    }
    if !cats.is_empty() {
        kvs.push(("Categorías".to_string(), cats.join(", ")));
    }
}

/// Específico de una tarea Optimize: método, qué parametrizar y databanks.
fn extract_optimize_specific(xml_text: &str, kvs: &mut Vec<(String, String)>) {
    if let Some(cap) = RE_OPTIMIZATION.captures(xml_text) {
        let attrs = &cap[1];
        push_value(kvs, "Máx. optimizaciones", attr(attrs, "maxOptimizations"));
    }
    if let Some(cap) = RE_SIMPLE_OPTIMIZATION.captures(xml_text) {
        let attrs = &cap[1];
        push_value(kvs, "Pct a pasar", attr(attrs, "pctToPass"));
        push_value(kvs, "Resultados", attr(attrs, "resultsCount"));
        push_value(kvs, "Estabilidad", attr(attrs, "stabilityRange"));
    }
    if let Some(cap) = RE_WHAT_TO_PARAM.captures(xml_text) {
        let names: Vec<String> = RE_PARAM_TRUE
            .captures_iter(&cap[1])
            .map(|c| c[1].to_string())
            .collect();
        if !names.is_empty() {
            kvs.push(("Qué parametrizar".to_string(), names.join(", ")));
        }
    }
    for cap in RE_OPT_DATABANK.captures_iter(xml_text) {
        kvs.push((
            format!("Databank {}", cap[1].to_lowercase()),
            cap[2].to_string(),
        ));
    }
}

/// Nombre del elemento raíz de la sección de la tarea, si es reconocible.
/// La mayoría de las tareas se envuelven en `<Settings>` con su sección
/// propia (p.ej. `<SaveToFiles>`); se detecta por la presencia de esa sección.
fn root_element(xml_text: &str) -> String {
    if xml_text.contains("<SaveToFiles>") {
        return "SaveToFiles".to_string();
    }
    if xml_text.contains("<GoToTask") {
        return "GoToTask".to_string();
    }
    if xml_text.contains("<ClearDatabanks>") {
        return "ClearDatabanks".to_string();
    }
    if xml_text.contains("<WhatToBuild") || xml_text.contains("<BuildTradingOptions>") {
        return "Build".to_string();
    }
    if xml_text.contains("<Optimization") || xml_text.contains("<Optimize") {
        return "Optimize".to_string();
    }
    if xml_text.contains("<Retest") {
        return "Retest".to_string();
    }
    "Other".to_string()
}

// ---------------------------------------------------------------------------
// rewrite_project_name
// ---------------------------------------------------------------------------

static RE_PROJECT_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(<Project\b[^>]*\bname=)"[^"]*""#).expect("valid regex"));

/// Reescribe el atributo `name="..."` del tag `<Project ...>` del ZIP y
/// reconstruye el `.cfx` con el `config.xml` actualizado.
fn rewrite_project_name(bytes: &[u8], new_name: &str) -> Option<Vec<u8>> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    let mut reader = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut buf = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(Cursor::new(&mut buf));
        let opts = SimpleFileOptions::default();
        for i in 0..reader.len() {
            let mut entry = reader.by_index(i).ok()?;
            let name = entry.name().to_string();
            let mut content = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut content).ok()?;
            writer.start_file(name.clone(), opts).ok()?;
            if name == "config.xml" {
                let text = std::str::from_utf8(&content).ok()?;
                let replaced = RE_PROJECT_NAME.replace(text, |caps: &regex::Captures<'_>| {
                    format!("{}\"{}\"", &caps[1], new_name.replace('"', "&quot;"))
                });
                writer.write_all(replaced.as_bytes()).ok()?;
            } else {
                writer.write_all(&content).ok()?;
            }
        }
        writer.finish().ok()?;
    }
    Some(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    /// Construye un `.cfx` en memoria con la estructura real de SQX.
    fn build_sample_cfx() -> Vec<u8> {
        let config = r#"<?xml version="1.0"?>
<Project name="BUILDER - NASDAQ- H4 - BUY" version="144.2938">
  <Tasks>
    <Task type="Build" name="Build strategies 2" showSettingsOverview="false" sampleName="Custom" active="true" taskXMLFile="Build-Task3.xml" title="Build strategies - All" />
    <Task type="Retest" name="Retest strategies" showSettingsOverview="false" sampleName="Custom" active="true" taskXMLFile="Retest-Task1.xml" title="HP &amp; MT 1" />
    <Task name="Clear databanks" type="ClearDatabanks" taskXMLFile="ClearDatabanks-Task1.xml" active="true" />
    <Task name="Save to files" type="SaveToFiles" taskXMLFile="SaveToFiles-Task1.xml" sampleName="Custom" active="false" />
    <Task name="Go To Task" type="GoToTask" taskXMLFile="GoToTask-Task1.xml" active="true" />
    <Task name="Optimize strategies" type="Optimize" taskXMLFile="Optimize-Task1.xml" active="false" />
  </Tasks>
  <Databanks>
    <Databank name="Results" view="Seba View 1" syncType="Auto-sync never" position="0" />
    <Databank name="Final Strategies" view="Seba View 1" syncType="Auto-sync every 1 hour" position="1400" />
  </Databanks>
</Project>"#;

        let build = r#"<Settings>
<Options customSettings="false"><BuildTradingOptions /></Options>
<WhatToBuild>
  <StrategyType type="simple" additionalCharts="2" templateFile="SQ3StrategyTemplateExample.sq4" improveType="strategy" architecture="sq4" improveDatabank="Results" />
  <RulesComplexity useDifferentSettings="false">
    <Chart name="Main chart" minConditions="1" maxConditions="3" minExitConditions="1" maxExitConditions="2" minExitTypes="1" maxExitTypes="2" minPeriod="5" maxPeriod="200" minShift="1" maxShift="1" />
  </RulesComplexity>
  <MarketSides type="long"><EntrySymmetry>false</EntrySymmetry><ExitSymmetry>false</ExitSymmetry></MarketSides>
</WhatToBuild>
<RiskMoneyManagement customSettings="false">
<MoneyManagement>
<Method type="FixedSize" use="true"><Params><Param key="Size" className="FixedSize">1</Param></Params></Method>
<InitialCapital>10000</InitialCapital>
<Method type="RiskFixedBalancePct" use="false"><Params /></Method>
</MoneyManagement>
<RiskManagement maxDrawdown="30"><Method type="AllowAllTrades" use="true"><Params /></Method></RiskManagement>
</RiskMoneyManagement>
<Data>
<Setups>
<Setup dateFrom="2012.01.19" dateTo="2024.12.31" testPrecision="1" session="No Session" slippage="0.5" minDist="0" engine="MetaTrader5 (hedged)">
<Chart symbol="USATECHIDXUSD_exness" timeframe="H4" spread="2.4" />
<Commissions><Method type="None" use="true"><Params /></Method></Commissions>
<Swap use="true" type="points" long="-599" short="0" tripleSwapOn="FRIDAY" rolloutHour="23:00" />
</Setup>
</Setups>
<OutOfSample showGraph="true" />
</Data>
<Rankings type="never">
<MaxStrategies>1000</MaxStrategies>
<FitnessCriteria method="ComputeFromStrategyResult" useFitnessByIndex="false">
<Settings><Ranking type="ReturnDDRatio" /></Settings>
</FitnessCriteria>
<StopCondition type="never" passedStrategies="1000" />
</Rankings>
<CrossChecks use="true" evaluateAll="false">
<RetestOnAdditionalMarkets use="false"><Settings /></RetestOnAdditionalMarkets>
<WalkForwardOptimization use="true">
<Settings><WalkForward type="1" period="10" optimization="15" /></Settings>
<AcceptanceSettings>
<Conditions CrossCheck="WalkForwardOptimization">
<Condition use="true">
<Left-Side valueType="column"><Column-Value column="ProfitFactor" columnType="0" resultType="WalkForwardOptimization" /></Left-Side>
<Comparator value="&gt;" />
<Right-Side valueType="numeric"><Numeric-Value value="1.1" /></Right-Side>
</Condition>
<Condition use="true">
<Left-Side valueType="column"><Column-Value column="WFPctOfProfitableRuns" /></Left-Side>
<Comparator value="&gt;" />
<Right-Side valueType="numeric"><Numeric-Value value="70" /></Right-Side>
</Condition>
</Conditions>
</AcceptanceSettings>
</WalkForwardOptimization>
<MonteCarloRetest use="false"><Settings /></MonteCarloRetest>
</CrossChecks>
<Blocks type="simple" version="144.2938">
<Predefined changed="false">
<Block key="ADXChangesDown" weight="1" use="true" category="signals" />
<Block key="BollingerBands" weight="1" use="true" category="indicators" />
<Block key="TrailingStop" weight="1" use="false" category="exitTypes" />
</Predefined>
</Blocks>
<Resources>
<Symbols>
<Symbol name="USATECHIDXUSD_exness" source="2" barType="1" precision="M1" timezone="Etc/UCT" dateFrom="1326931200000" dateTo="1786320000000" uSymbol="USATECHIDXUSD" uSymbolName="USA 100 Technical Index" removeWeekends="false" broker="12" />
<Symbol name="XAUUSD_exness" source="2" barType="1" precision="M1" timezone="Etc/UCT" dateFrom="1326931200000" dateTo="1672531200000" uSymbol="XAUUSD" uSymbolName="XAUUSD" removeWeekends="false" broker="12" />
</Symbols>
<Brokers>
<Broker id="12" name="[Exness]" description="Exness" timezone="Etc/UCT" postfix="_exness" mtUse="true" spUse="true" />
</Brokers>
<Instruments>
<InstrumentInfo instrument="USATECHIDXUSD_exness" description="NASDAQ" />
<InstrumentInfo instrument="XAUUSD_exness" description="XAUUSD Exness" />
</Instruments>
</Resources>
<Notes>&lt;b&gt;Breakout strategies setup&lt;/b&gt;</Notes>
</Settings>"#;

        let retest = r#"<Settings>
<Options customSettings="false"><BuildTradingOptions /></Options>
<Data>
<Setups>
<Setup dateFrom="2012.01.19" dateTo="2023.01.01" testPrecision="1" session="No Session" slippage="0" minDist="0" engine="MetaTrader5 (hedged)">
<Chart symbol="XAUUSD_exness" timeframe="H4" spread="2.4" />
<Commissions><Method type="None" use="true"><Params /></Method></Commissions>
<Swap use="true" type="points" long="-474" short="0" tripleSwapOn="WEDNESDAY" rolloutHour="23:00" />
</Setup>
</Setups>
</Data>
<RiskMoneyManagement customSettings="false">
<MoneyManagement>
<Method type="RiskFixedBalancePct" use="true"><Params><Param key="Risk" className="RiskFixedBalancePct">5</Param></Params></Method>
<InitialCapital>10000</InitialCapital>
</MoneyManagement>
<RiskManagement maxDrawdown="30"><Method type="AllowAllTrades" use="true"><Params /></Method></RiskManagement>
</RiskMoneyManagement>
<Rankings type="never">
<MaxStrategies>1000</MaxStrategies>
<FitnessCriteria method="ComputeFromStrategyResult" useFitnessByIndex="false">
<Settings><Ranking type="ProfitFactor" /></Settings>
</FitnessCriteria>
</Rankings>
<CrossChecks use="true" evaluateAll="false">
<WalkForwardMatrix use="true">
<Settings><WalkForward type="1" period="10" optimization="15" /></Settings>
<AcceptanceSettings>
<Conditions CrossCheck="WalkForwardMatrix">
<Condition use="true">
<Left-Side valueType="column"><Column-Value column="NetProfit" /></Left-Side>
<Comparator value="&gt;" />
<Right-Side valueType="numeric"><Numeric-Value value="0" /></Right-Side>
</Condition>
<Condition use="false">
<Left-Side valueType="column"><Column-Value column="MaxDrawdown" /></Left-Side>
<Comparator value="&lt;" />
<Right-Side valueType="numeric"><Numeric-Value value="50" /></Right-Side>
</Condition>
</Conditions>
</AcceptanceSettings>
</WalkForwardMatrix>
<RetestWithHigherPrecision use="false"><Settings /></RetestWithHigherPrecision>
</CrossChecks>
<Resources>
<Symbols>
<Symbol name="XAUUSD_exness" source="2" barType="1" precision="M1" timezone="Etc/UCT" dateFrom="1326931200000" dateTo="1672531200000" uSymbol="XAUUSD" uSymbolName="XAUUSD" removeWeekends="false" broker="12" />
</Symbols>
<Brokers>
<Broker id="12" name="[Exness]" description="Exness" timezone="Etc/UCT" postfix="_exness" mtUse="true" spUse="true" />
</Brokers>
<Instruments>
<InstrumentInfo instrument="XAUUSD_exness" description="XAUUSD Exness" />
</Instruments>
</Resources>
</Settings>"#;

        let optimize = r#"<Settings>
<Optimization type="4" maxOptimizations="100">
<Source type="2" relativePath="false" />
<SimpleOptimization type="10" pctToPass="85" resultsCount="5" stabilityRange="20" />
<OptimizationMethod settings="automatic" symmetricVariables="false" />
<AutomaticSettings distributionUp="30" distributionDown="30" maxSteps="3" />
<WhatToParametrize type="0">
<Recommended>true</Recommended>
<Periods>false</Periods>
<Shifts>false</Shifts>
<Constants>false</Constants>
<EntryParams>false</EntryParams>
</WhatToParametrize>
</Optimization>
<Databanks>
<Databank label="Input databank" name="Input" value="Results" />
<Databank label="Output databank" name="Output" value="Optimized" />
</Databanks>
</Settings>"#;

        let clear = r#"<Settings>
<ClearDatabanks><Databank name="Results" /><Databank name="Testing" /></ClearDatabanks>
</Settings>"#;

        let save = r#"<Settings>
<SaveToFiles>
<DestDirectorySqx>D:\Trading\Strategies\4 - NASDAQ\H4</DestDirectorySqx>
<DestDirectorySC>D:\Trading\Strategies\4 - NASDAQ\H4\MT5</DestDirectorySC>
<SaveInSqxFormat>true</SaveInSqxFormat>
<SaveSourceCode type="Expert Advisor for MetaTrader5 (*.MQ5)" format="el">true</SaveSourceCode>
<MNValue>12345</MNValue>
<Data>all</Data>
</SaveToFiles>
<Databanks><Databank label="Input databank" name="Input" value="Final Strategies" /></Databanks>
</Settings>"#;

        let goto = r#"<Settings>
<GoToTask task="Build strategies 2"><Task /><Conditions /></GoToTask>
</Settings>"#;

        let mut buf = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let opts = SimpleFileOptions::default();
            let entries = [
                ("config.xml", config),
                ("Build-Task3.xml", build),
                ("Retest-Task1.xml", retest),
                ("ClearDatabanks-Task1.xml", clear),
                ("SaveToFiles-Task1.xml", save),
                ("GoToTask-Task1.xml", goto),
                ("Optimize-Task1.xml", optimize),
            ];
            for (name, content) in entries {
                writer.start_file(name, opts).expect("start");
                writer.write_all(content.as_bytes()).expect("write");
            }
            writer.finish().expect("finish");
        }
        buf
    }

    #[test]
    fn parses_project_metadata() {
        let meta = CfxParserImpl.parse(&build_sample_cfx()).expect("parse");
        assert_eq!(meta.display_name, "BUILDER - NASDAQ- H4 - BUY");
        assert_eq!(meta.sqx_version.as_deref(), Some("144.2938"));
        assert_eq!(meta.tasks.len(), 6);
        assert_eq!(meta.tasks[0].task_type, ProjectTaskType::Build);
        assert_eq!(
            meta.tasks[0].title.as_deref(),
            Some("Build strategies - All")
        );
        assert!(meta.tasks[0].active);
        assert_eq!(meta.tasks[0].task_xml_file, "Build-Task3.xml");
        assert_eq!(meta.tasks[1].task_type, ProjectTaskType::Retest);
        assert_eq!(meta.tasks[2].task_type, ProjectTaskType::ClearDatabanks);
        assert_eq!(meta.tasks[3].task_type, ProjectTaskType::SaveToFiles);
        assert!(!meta.tasks[3].active);
        assert_eq!(meta.tasks[4].task_type, ProjectTaskType::GoToTask);
        assert_eq!(meta.tasks[5].task_type, ProjectTaskType::Optimize);
        assert_eq!(meta.databanks.len(), 2);
        assert_eq!(meta.databanks[1].name, "Final Strategies");
    }

    #[test]
    fn config_parser_accepts_attribute_order_and_decodes_entities() {
        let xml = r#"<Project version="144.1" name="DAX &amp; NASDAQ">
          <Tasks><Task taskXMLFile="Build.xml" active="true" name="Build" type="Build" /></Tasks>
          <Databanks><Databank syncType="Manual" name="Results" view="Default" /></Databanks>
        </Project>"#;
        let meta = parse_config(xml).expect("well-formed XML");

        assert_eq!(meta.display_name, "DAX & NASDAQ");
        assert_eq!(meta.sqx_version.as_deref(), Some("144.1"));
        assert_eq!(meta.tasks[0].task_xml_file, "Build.xml");
        assert!(meta.tasks[0].active);
        assert_eq!(meta.databanks[0].name, "Results");
    }

    #[test]
    fn config_parser_rejects_malformed_xml() {
        assert!(parse_config("<Project><Task></Project>").is_none());
    }

    #[test]
    fn parses_save_to_files_detail() {
        let entries = CfxParserImpl.read_task_xmls(&build_sample_cfx()).unwrap();
        let detail = CfxParserImpl.parse_task_detail(&entries["SaveToFiles-Task1.xml"]);
        assert_eq!(detail.task_type, "SaveToFiles");
        let joined: Vec<String> = detail
            .key_values
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        assert!(joined
            .iter()
            .any(|s| s.starts_with("Directorio SQX=D:\\Trading\\Strategies\\4 - NASDAQ\\H4")));
        assert!(joined
            .iter()
            .any(|s| s == "Guardar código=Expert Advisor for MetaTrader5 (*.MQ5)"));
        assert!(joined
            .iter()
            .any(|s| s == "Databank entrada=Final Strategies"));
    }

    #[test]
    fn parses_clear_databanks_detail() {
        let entries = CfxParserImpl.read_task_xmls(&build_sample_cfx()).unwrap();
        let detail = CfxParserImpl.parse_task_detail(&entries["ClearDatabanks-Task1.xml"]);
        assert!(detail
            .key_values
            .iter()
            .any(|(k, v)| k == "Databanks a limpiar" && v == "Results, Testing"));
    }

    #[test]
    fn parses_build_notes_and_mm() {
        let entries = CfxParserImpl.read_task_xmls(&build_sample_cfx()).unwrap();
        let detail = CfxParserImpl.parse_task_detail(&entries["Build-Task3.xml"]);
        assert_eq!(detail.task_type, "Build");
        assert!(detail
            .key_values
            .iter()
            .any(|(k, v)| k == "Gestión de dinero" && v == "FixedSize"));
        // Las notas vienen HTML-encoded en el XML y deben decodificarse a HTML real.
        let notes = detail.notes_html.unwrap_or_default();
        assert!(
            notes.contains("<b>Breakout strategies setup</b>"),
            "notes: {notes}"
        );
        assert!(!notes.contains("&lt;"), "notes no decodificadas: {notes}");
    }

    #[test]
    fn decode_entities_handles_common_and_numeric() {
        assert_eq!(decode_entities("&lt;b&gt;hola&lt;/b&gt;"), "<b>hola</b>");
        assert_eq!(decode_entities("a &amp; b"), "a & b");
        assert_eq!(decode_entities("&quot;x&quot; &apos;y&apos;"), "\"x\" 'y'");
        assert_eq!(decode_entities("&#65;&#66;"), "AB");
        assert_eq!(decode_entities("sin entidades"), "sin entidades");
        assert_eq!(decode_entities("&amp;lt;"), "&lt;");
    }

    #[test]
    fn parses_build_backtest_mm_ranking_and_blocks() {
        let entries = CfxParserImpl.read_task_xmls(&build_sample_cfx()).unwrap();
        let detail = CfxParserImpl.parse_task_detail(&entries["Build-Task3.xml"]);
        let map: Vec<(String, String)> = detail.key_values.clone();

        let find = |label: &str| -> Option<String> {
            map.iter().find(|(k, _)| k == label).map(|(_, v)| v.clone())
        };
        // Backtest
        assert_eq!(
            find("Símbolo").as_deref(),
            Some("USATECHIDXUSD_exness · H4")
        );
        assert_eq!(find("Datos").as_deref(), Some("2012.01.19 → 2024.12.31"));
        assert_eq!(find("Motor").as_deref(), Some("MetaTrader5 (hedged)"));
        assert_eq!(find("Slippage").as_deref(), Some("0.5"));
        // Gestión de dinero
        assert_eq!(find("Gestión de dinero").as_deref(), Some("FixedSize"));
        assert_eq!(find("Capital inicial").as_deref(), Some("10000"));
        assert_eq!(find("Max drawdown").as_deref(), Some("30"));
        // Ranking
        assert_eq!(find("Ranking").as_deref(), Some("ReturnDDRatio"));
        assert_eq!(find("Máx. estrategias").as_deref(), Some("1000"));
        // Cross-checks activos + criterios
        assert!(find("Cross-checks activos")
            .as_deref()
            .unwrap_or("")
            .contains("WalkForwardOptimization"));
        assert!(find("Criterios de aceptación")
            .as_deref()
            .unwrap_or("")
            .contains("ProfitFactor > 1.1"));
        assert!(find("Criterios de aceptación")
            .as_deref()
            .unwrap_or("")
            .contains("WFPctOfProfitableRuns > 70"));
        // Específico de Build
        assert_eq!(find("Lado de mercado").as_deref(), Some("long"));
        assert_eq!(find("Mejorar databank").as_deref(), Some("Results"));
        assert_eq!(find("Condiciones").as_deref(), Some("1–3"));
        assert_eq!(find("Período").as_deref(), Some("5–200"));
        assert_eq!(find("Bloques").as_deref(), Some("2 activos de 3"));
        assert!(find("Categorías")
            .as_deref()
            .unwrap_or("")
            .contains("signals"));
        assert!(find("Categorías")
            .as_deref()
            .unwrap_or("")
            .contains("exitTypes"));
        // Recursos
        assert_eq!(find("Broker").as_deref(), Some("Exness"));
        let inst = find("Instrumentos").unwrap_or_default();
        assert!(inst.contains("USATECHIDXUSD_exness") && inst.contains("XAUUSD_exness"));
    }

    #[test]
    fn parses_retest_acceptance_criteria_and_data() {
        let entries = CfxParserImpl.read_task_xmls(&build_sample_cfx()).unwrap();
        let detail = CfxParserImpl.parse_task_detail(&entries["Retest-Task1.xml"]);
        let map: Vec<(String, String)> = detail.key_values.clone();
        let find = |label: &str| -> Option<String> {
            map.iter().find(|(k, _)| k == label).map(|(_, v)| v.clone())
        };
        assert_eq!(detail.task_type, "Retest");
        assert_eq!(find("Símbolo").as_deref(), Some("XAUUSD_exness · H4"));
        assert_eq!(find("Datos").as_deref(), Some("2012.01.19 → 2023.01.01"));
        assert_eq!(
            find("Gestión de dinero").as_deref(),
            Some("RiskFixedBalancePct")
        );
        assert_eq!(find("Ranking").as_deref(), Some("ProfitFactor"));
        assert!(find("Cross-checks activos")
            .as_deref()
            .unwrap_or("")
            .contains("WalkForwardMatrix"));
        let criteria = find("Criterios de aceptación").unwrap_or_default();
        assert!(criteria.contains("NetProfit > 0"));
        // La condición con use="false" no cuenta.
        assert!(!criteria.contains("MaxDrawdown"));
    }

    #[test]
    fn parses_optimization_config() {
        let entries = CfxParserImpl.read_task_xmls(&build_sample_cfx()).unwrap();
        let detail = CfxParserImpl.parse_task_detail(&entries["Optimize-Task1.xml"]);
        let map: Vec<(String, String)> = detail.key_values.clone();
        let find = |label: &str| -> Option<String> {
            map.iter().find(|(k, _)| k == label).map(|(_, v)| v.clone())
        };
        assert_eq!(detail.task_type, "Optimize");
        assert_eq!(find("Máx. optimizaciones").as_deref(), Some("100"));
        assert_eq!(find("Pct a pasar").as_deref(), Some("85"));
        assert_eq!(find("Resultados").as_deref(), Some("5"));
        assert_eq!(find("Estabilidad").as_deref(), Some("20"));
        assert_eq!(find("Qué parametrizar").as_deref(), Some("Recommended"));
        assert_eq!(find("Databank input").as_deref(), Some("Results"));
        assert_eq!(find("Databank output").as_deref(), Some("Optimized"));
    }

    #[test]
    fn rewrites_project_name() {
        let bytes = build_sample_cfx();
        let out = CfxParserImpl
            .rewrite_project_name(&bytes, "Mi Proyecto COPY")
            .unwrap();
        let config = CfxParserImpl.read_task_xmls(&out).unwrap();
        assert!(config["config.xml"]
            .contains("<Project name=\"Mi Proyecto COPY\" version=\"144.2938\">"));
    }

    /// Verifica la extracción contra un `.cfx` real de SQX (si existe en disco).
    #[test]
    fn parses_real_cfx_sample() {
        let path = std::path::Path::new(
            r"D:\Trading\CustomProjects\Nasdaq Projects\BUILDER - NASDAQ- H4 - BUY V4.cfx",
        );
        if !path.exists() {
            eprintln!("skipping: real .cfx no encontrado");
            return;
        }
        let bytes = std::fs::read(path).unwrap();
        let meta = CfxParserImpl.parse(&bytes).expect("parse real");
        assert_eq!(meta.display_name, "BUILDER - NASDAQ- H4 - BUY");
        assert_eq!(meta.sqx_version.as_deref(), Some("144.2938"));
        assert!(!meta.tasks.is_empty());

        let entries = CfxParserImpl.read_task_xmls(&bytes).unwrap();
        let build = entries
            .iter()
            .find(|(name, _)| name.starts_with("Build-"))
            .map(|(_, v)| v.clone())
            .expect("build task");
        let detail = CfxParserImpl.parse_task_detail(&build);
        let map: Vec<(String, String)> = detail.key_values.clone();
        let find = |label: &str| -> Option<String> {
            map.iter().find(|(k, _)| k == label).map(|(_, v)| v.clone())
        };
        assert_eq!(
            find("Símbolo").as_deref(),
            Some("USATECHIDXUSD_exness · H4")
        );
        assert_eq!(find("Motor").as_deref(), Some("MetaTrader5 (hedged)"));
        assert_eq!(find("Broker").as_deref(), Some("Exness"));
        assert!(find("Bloques").as_deref().unwrap_or("").contains("de 536"));
        assert!(find("Categorías")
            .as_deref()
            .unwrap_or("")
            .contains("signals"));
        // Las notas del Build real deben decodificarse a HTML (`<b>...</b>`).
        if let Some(notes) = &detail.notes_html {
            assert!(
                !notes.contains("&lt;"),
                "notas del archivo real sin decodificar: {notes}"
            );
        }
    }
}

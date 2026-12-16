//! Parser de metadatos de archivos de estrategia SQX.
//!
//! Formato real (verificado con muestra de StrategyQuant X):
//! - Los archivos `.sqx` son archivos ZIP que contienen `settings.xml`
//!   (resultados + símbolo/timeframe), `lastSettings.xml` (definición de
//!   símbolos/instrumentos y `<Brokers>`), y `strategy_Portfolio.xml`
//!   (reglas de la estrategia, de donde se deduce la dirección).
//! - Los `.xml` planos se aceptan como fallback (parseo directo del texto).

use std::io::{Cursor, Read};
use std::sync::LazyLock;

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use regex::Regex;
use sqx_application::ports::SqxParser;
use sqx_domain::backtest_result::{BacktestMetric, METRIC_RECOVERY_FACTOR};
use sqx_domain::strategy::{Direction, StrategyMetadata};

/// Implementación del parser basada en el formato real de SQX.
#[derive(Debug, Default)]
pub struct SqxParserImpl;

impl SqxParser for SqxParserImpl {
    fn parse(&self, bytes: &[u8]) -> Option<StrategyMetadata> {
        let text = read_strategy_text(bytes)?;
        Some(parse_metadata(&text))
    }
}

/// Extrae el texto XML útil (settings + lastSettings + portfolio) de los bytes del archivo.
/// Si es un ZIP, lee las entradas correspondientes; si no, lo trata como texto.
fn read_strategy_text(bytes: &[u8]) -> Option<String> {
    if let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes)) {
        let mut settings = String::new();
        let mut last_settings = String::new();
        let mut portfolio = String::new();
        let mut total_xml_bytes = 0usize;

        for entry_name in ["settings.xml", "lastSettings.xml", "strategy_Portfolio.xml"] {
            if let Ok(mut entry) = zip.by_name(entry_name) {
                if entry.size() > MAX_SQX_XML_ENTRY_BYTES {
                    return None;
                }
                let mut buf = String::new();
                entry
                    .by_ref()
                    .take(MAX_SQX_XML_ENTRY_BYTES + 1)
                    .read_to_string(&mut buf)
                    .ok()?;
                if buf.len() as u64 > MAX_SQX_XML_ENTRY_BYTES {
                    return None;
                }
                total_xml_bytes = total_xml_bytes.checked_add(buf.len())?;
                if total_xml_bytes > MAX_SQX_XML_TOTAL_BYTES {
                    return None;
                }
                if entry_name.starts_with("settings") {
                    settings = buf;
                } else if entry_name == "lastSettings.xml" {
                    last_settings = buf;
                } else {
                    portfolio = buf;
                }
            }
        }

        if settings.is_empty() && portfolio.is_empty() {
            return Some(String::from_utf8_lossy(bytes).to_string());
        }
        Some(format!("{settings}\n{last_settings}\n{portfolio}"))
    } else {
        Some(String::from_utf8_lossy(bytes).to_string())
    }
}

fn parse_metadata(text: &str) -> StrategyMetadata {
    let direction = parse_direction(text);
    StrategyMetadata {
        symbol: parse_symbol(text),
        timeframe: parse_timeframe(text),
        direction,
        instrument: parse_instrument(text),
        broker: parse_broker(text),
        instrument_name: parse_instrument_name(text),
        instrument_base: parse_instrument_base(text),
        engine: parse_engine(text),
        entry_indicators: parse_indicators(text, "Entry"),
        exit_indicators: parse_indicators(text, "Exit"),
        money_management: parse_money_management_type(text),
        lot_size: parse_money_management_size(text),
        global_sl: parse_global_slpt(text, "globalSL"),
        global_pt: parse_global_slpt(text, "globalPT"),
        logic_blocks: parse_logic_blocks(text),
        fitness_is: parse_fitness(text, "IS"),
        fitness_fs: parse_fitness(text, "FS"),
        fitness_oos: parse_fitness(text, "OOS"),
        sqx_metrics: parse_sqx_stats(text, direction),
    }
}

static RE_SYMBOL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Symbol type="String">([^<]+)</Symbol>"#).expect("valid regex"));
static RE_SYMBOL_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"symbolName="([^"]+)""#).expect("valid regex"));
static RE_TIMEFRAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<Timeframe type="String">([^<]+)</Timeframe>"#).expect("valid regex")
});
static RE_RESULT_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"resultKey="Main:\s*[^/]+/([^"]+)""#).expect("valid regex"));
static RE_ORDER_ITEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<Item\b[^>]*returnType="order"[^>]*>(?P<body>.*?)</Item>"#)
        .expect("valid regex")
});
static RE_DIR_PARAM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r##"(?s)<Param\s+key="#Direction#"[^>]*>(?P<value>[^<]*)</Param>"##)
        .expect("valid regex")
});
static RE_ENTRY_RULE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<Rule\b[^>]*name="(?P<name>[^"]*)"[^>]*>(?P<body>.*?)</Rule>"#)
        .expect("valid regex")
});

fn parse_symbol(text: &str) -> Option<String> {
    RE_SYMBOL
        .captures(text)
        .map(|c| c[1].trim().to_string())
        .or_else(|| {
            RE_SYMBOL_NAME
                .captures(text)
                .map(|c| c[1].trim().to_string())
        })
        .filter(|s| !s.is_empty())
}

fn parse_timeframe(text: &str) -> Option<String> {
    RE_TIMEFRAME
        .captures(text)
        .map(|c| c[1].trim().to_string())
        .or_else(|| {
            RE_RESULT_KEY
                .captures(text)
                .map(|c| c[1].trim().to_string())
        })
        .filter(|s| !s.is_empty())
}

static RE_INSTRUMENT_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"instrumentName="([^"]+)""#).expect("valid regex"));
static RE_INSTRUMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"instrument="([^"]+)""#).expect("valid regex"));
static RE_SYMBOL_BROKER_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"broker="(\d+)""#).expect("valid regex"));
static RE_BROKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<Broker\s+id="(\d+)"[^>]*name="([^"]*)""#).expect("valid regex")
});
static RE_USYMBOL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"uSymbol="([^"]*)""#).expect("valid regex"));
static RE_USYMBOL_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"uSymbolName="([^"]*)""#).expect("valid regex"));
static RE_ENGINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<Strategy\s+name="[^"]*"\s+engine="([^"]*)""#).expect("valid regex")
});
static RE_INDICATORS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<(Entry|Exit)Indicators\s+type="String">([^<]+)</(?:Entry|Exit)Indicators>"#)
        .expect("valid regex")
});
static RE_MM_TYPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<MoneyManagement\s+type="([^"]+)""#).expect("valid regex"));
static RE_MM_SIZE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r##"<Param\s+key="#Size#"[^>]*>([^<]*)</Param>"##).expect("valid regex")
});
static RE_SLPT_VALUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<(globalSL|globalPT)>[\s\S]*?<values[^>]*>[\s\S]*?<value>([^<]+)</value>"#)
        .expect("valid regex")
});
static RE_ITEM_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<Item\b[^>]*\bkey="([^"]+)""#).expect("valid regex"));
/// Atributos de fitness del `<Fitnesses>` del `settings.xml` (p.ej. `IS="0.91453"`).
static RE_FITNESS_ATTR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<Fitnesses\b([^>]*)>"#).expect("valid regex")
});
static RE_ATTR_VALUE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\b(IS|FS|OOS)="([0-9.]+)""#).expect("valid regex"));

/// Lee un atributo numérico de fitness (IS/FS/OOS) del `<Fitnesses>`.
fn parse_fitness(text: &str, which: &str) -> Option<f64> {
    let tag = RE_FITNESS_ATTR.captures(text)?;
    for cap in RE_ATTR_VALUE.captures_iter(&tag[1]) {
        if &cap[1] == which {
            return cap[2].parse::<f64>().ok();
        }
    }
    None
}

/// Bloque de estadísticas SQX: nombre del atributo `stats_*` y su base64.
static RE_SQSTATS_BLOB: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<(stats_[A-Za-z0-9_]+)[^>]*>.*?<SQStats[^>]*>(.*?)</SQStats>"#)
        .expect("valid regex")
});

/// Extrae las métricas que SQX guardó en el `.sqx` (blobs `SQStats` del
/// `settings.xml`, uno por segmento: dirección/muestra).
///
/// El blob es binario propio de SQX; las entradas nombradas siguen el patrón
/// `[0x67][longitud u16 BE][nombre ASCII][f32 BE]`. Se elige el segmento de la
/// dirección de la estrategia prefiriendo la muestra principal (`_DD_10_`) y,
/// en su defecto, el primero con métricas.
///
/// `RecoveryFactor` se mapea a la clave canónica para poder compararlo con
/// los reportes de MetaTrader; el resto conserva su nombre SQX con prefijo.
pub fn parse_sqx_stats(text: &str, direction: Option<Direction>) -> Vec<BacktestMetric> {
    let mut blobs: Vec<(String, Vec<(String, f32)>)> = Vec::new();
    for cap in RE_SQSTATS_BLOB.captures_iter(text) {
        let attr = cap[1].to_string();
        let Ok(bytes) = B64.decode(cap[2].trim()) else {
            continue;
        };
        let entries = scan_sqstats_entries(&bytes);
        if !entries.is_empty() {
            blobs.push((attr, entries));
        }
    }
    if blobs.is_empty() {
        return Vec::new();
    }

    let want_dir = match direction {
        Some(Direction::Long) => Some("_DD_1_"),
        Some(Direction::Short) => Some("_DD_0_"),
        _ => None,
    };
    let pick = blobs
        .iter()
        .filter(|(attr, _)| want_dir.map(|d| attr.contains(d)).unwrap_or(true))
        .find(|(attr, _)| attr.contains("_DD_10_"))
        .or_else(|| {
            blobs
                .iter()
                .find(|(attr, _)| want_dir.map(|d| attr.contains(d)).unwrap_or(true))
        })
        .or_else(|| blobs.first())
        .map(|(_, entries)| entries);

    let Some(entries) = pick else {
        return Vec::new();
    };
    entries
        .iter()
        .map(|(name, value)| {
            let key = if name == "RecoveryFactor" {
                METRIC_RECOVERY_FACTOR.to_string()
            } else {
                format!("SQX_{name}")
            };
            BacktestMetric {
                key,
                value: *value as f64,
                raw: format!("{value}"),
            }
        })
        .collect()
}

/// Escanea un blob `SQStats` decodificado buscando entradas nombradas
/// `[0x67][longitud u16 BE][nombre][f32 BE]`. Ignora lo demás (cabeceras,
/// registros numéricos sin nombre, fechas, cadenas no ASCII).
fn scan_sqstats_entries(bytes: &[u8]) -> Vec<(String, f32)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 7 < bytes.len() {
        if bytes[i] == 0x67 && bytes[i + 1] == 0x00 {
            let len = bytes[i + 2] as usize;
            if (3..=64).contains(&len) && i + 3 + len + 4 <= bytes.len() {
                let name = &bytes[i + 3..i + 3 + len];
                if name
                    .iter()
                    .all(|c| c.is_ascii_alphanumeric() || *c == b'_')
                {
                    let raw = &bytes[i + 3 + len..i + 7 + len];
                    let value = f32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]);
                    if value.is_finite() {
                        out.push((String::from_utf8_lossy(name).into_owned(), value));
                        i += 7 + len;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out
}

const MAX_SQX_XML_ENTRY_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SQX_XML_TOTAL_BYTES: usize = 32 * 1024 * 1024;

/// Nombre legible del instrumento (`uSymbolName` del `lastSettings.xml`).
/// El atributo solo existe en la definición del símbolo, así que se busca
/// directamente en el texto.
fn parse_instrument_name(text: &str) -> Option<String> {
    let name = RE_USYMBOL_NAME.captures(text)?.get(1)?.as_str().trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

/// Símbolo base sin el postfix del broker (`uSymbol`, p.ej. "USATECHIDXUSD").
fn parse_instrument_base(text: &str) -> Option<String> {
    let base = RE_USYMBOL.captures(text)?.get(1)?.as_str().trim();
    if base.is_empty() {
        None
    } else {
        Some(base.to_string())
    }
}

/// Plataforma para la que se generó la estrategia (`engine`).
fn parse_engine(text: &str) -> Option<String> {
    RE_ENGINE
        .captures(text)
        .map(|c| c[1].trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Indicadores de entrada o salida (`EntryIndicators` / `ExitIndicators`).
fn parse_indicators(text: &str, which: &str) -> Option<String> {
    for cap in RE_INDICATORS.captures_iter(text) {
        if cap[1].trim() == which {
            let value = cap[2].trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// Método de gestión de dinero (`MoneyManagement type`).
fn parse_money_management_type(text: &str) -> Option<String> {
    RE_MM_TYPE
        .captures(text)
        .map(|c| c[1].trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Tamaño de lote de la gestión de dinero (param `#Size#`).
fn parse_money_management_size(text: &str) -> Option<f64> {
    RE_MM_SIZE
        .captures(text)
        .and_then(|c| c[1].trim().parse::<f64>().ok())
}

/// SL/PT globales en puntos (`<globalSL>/<globalPT>` del portfolio).
fn parse_global_slpt(text: &str, which: &str) -> Option<f64> {
    for cap in RE_SLPT_VALUE.captures_iter(text) {
        if cap[1].trim() == which {
            return cap[2].trim().parse::<f64>().ok();
        }
    }
    None
}

/// Firma de bloques: claves únicas de todos los `<Item>` de la estrategia.
fn parse_logic_blocks(text: &str) -> Vec<String> {
    let mut blocks: Vec<String> = RE_ITEM_KEY
        .captures_iter(text)
        .map(|c| c[1].trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    blocks.sort();
    blocks.dedup();
    blocks
}

/// Instrumento subyacente: `instrumentName` del SymbolInfo (o `instrument`).
fn parse_instrument(text: &str) -> Option<String> {
    RE_INSTRUMENT_NAME
        .captures(text)
        .or_else(|| RE_INSTRUMENT.captures(text))
        .map(|c| c[1].trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Broker: resuelve el `broker="N"` del símbolo contra `<Brokers>` del
/// `lastSettings.xml` (`<Broker id="N" name="[Exness]" description="Exness">`).
/// Si no hay id, usa el primer broker definido.
fn parse_broker(text: &str) -> Option<String> {
    let symbol_id = RE_SYMBOL_BROKER_ID
        .captures(text)
        .map(|c| c[1].to_string())
        .unwrap_or_default();
    let mut fallback: Option<String> = None;
    for cap in RE_BROKER.captures_iter(text) {
        let name = cap[2]
            .trim()
            .trim_matches('[')
            .trim_matches(']')
            .to_string();
        if name.is_empty() {
            continue;
        }
        if fallback.is_none() {
            fallback = Some(name.clone());
        }
        if cap[1] == symbol_id {
            return Some(name);
        }
    }
    fallback
}

/// Deduce la dirección a partir de las órdenes de entrada encontradas.
fn parse_direction(text: &str) -> Option<Direction> {
    let mut has_long = false;
    let mut has_short = false;

    for item in RE_ORDER_ITEM.captures_iter(text) {
        let body = &item["body"];
        // Las salidas (CloseAllPositions) usan returnType="none", así que aquí
        // solo llegan órdenes de entrada (EnterAt*, MarketOrder).
        if !body.contains("EnterAt") && !body.contains("MarketOrder") {
            continue;
        }
        if let Some(dir) = RE_DIR_PARAM.captures(body) {
            match dir["value"].trim() {
                "1" => has_long = true,
                "-1" => has_short = true,
                _ => {}
            }
        }
    }

    // Backup: reglas llamadas "… entry" cuyo Then contiene una orden.
    if !has_long && !has_short {
        for rule in RE_ENTRY_RULE.captures_iter(text) {
            let name = rule["name"].to_lowercase();
            let body = &rule["body"];
            if body.contains("returnType=\"order\"") {
                if name.contains("long") {
                    has_long = true;
                } else if name.contains("short") {
                    has_short = true;
                }
            }
        }
    }

    match (has_long, has_short) {
        (true, true) => Some(Direction::Both),
        (true, false) => Some(Direction::Long),
        (false, true) => Some(Direction::Short),
        _ => Some(Direction::Unknown),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    /// Construye un `.sqx` en memoria con la estructura real de SQX.
    fn build_sample_sqx(long_active: bool, short_active: bool) -> Vec<u8> {
        let settings = r#"<?xml version="1.0"?>
<ResultsGroup ResultName="Strategy 2.15.42">
  <ResultsMap><Results><Result resultKey="Main: USATECHIDXUSD_exness/H4" special="false"><ValuesMap><Timeframe type="String">H4</Timeframe><Symbol type="String">USATECHIDXUSD_exness</Symbol></ValuesMap></Result></Results></ResultsMap>
  <SymbolsMap><SymbolInfo symbolName="USATECHIDXUSD_exness" instrumentName="US100_NASDAQ_exness"><InstrumentInfo instrument="US100_NASDAQ_exness" description="NASDAQ" /></SymbolInfo></SymbolsMap>
</ResultsGroup>"#;

        let long_then = if long_active {
            r##"<Then><Item key="EnterAtStop" returnType="order" name="(STOP) Enter at stop"><Param key="#Direction#" controlType="combo" type="int" values="Long=1,Short=-1">1</Param><Param key="#Symbol#" type="string">Current</Param></Item></Then>"##
        } else {
            r#"<Then />"#
        };
        let short_then = if short_active {
            r##"<Then><Item key="EnterAtLimit" returnType="order" name="(LIMIT) Enter at limit"><Param key="#Direction#" controlType="combo" type="int" values="Long=1,Short=-1">-1</Param><Param key="#Symbol#" type="string">Current</Param></Item></Then>"##
        } else {
            r#"<Then />"#
        };

        let portfolio = format!(
            r#"<?xml version="1.0"?>
<StrategyFile>
  <Strategy>
    <Rules><Events><Event key="OnBarUpdate">
      <Rule type="IfThen" name="Long entry"><If><Item key="BooleanVariable" /></If>{long_then}</Rule>
      <Rule type="IfThen" name="Short entry"><If><Item key="BooleanVariable" /></If>{short_then}</Rule>
    </Event></Events></Rules>
  </Strategy>
</StrategyFile>"#
        );

        let last_settings = r#"<?xml version="1.0"?>
<Workspace>
  <Symbols>
    <Symbol name="USATECHIDXUSD_exness" source="2" barType="1" precision="M1" timezone="Etc/UCT" dateFrom="1326931200000" dateTo="1786320000000" uSymbol="USATECHIDXUSD" uSymbolName="USA 100 Technical Index" removeWeekends="false" broker="12">
      <InstrumentInfo instrument="US100_NASDAQ_exness" description="NASDAQ" tickSize="0.1" tickStep="0.01" minDistance="0.0" tickValueInMoney="0.0" dateFrom="0" dateTo="0" rows="0" totalDays="0" defaultSpread="36.0" defaultSlippage="0.0" decimals="2" commissions="" pointValue="1.0" dataType="6" recognizedFromOrders="false" exchange="" country="" sector="" orderSizeMultiplier="1.0" orderSizeStep="0.0" broker="12" />
    </Symbol>
  </Symbols>
  <Brokers>
    <Broker id="12" name="[Exness]" description="Exness" timezone="Etc/UCT" postfix="_exness" mtUse="true" spUse="true" />
  </Brokers>
</Workspace>"#;

        let mut buf = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let opts = SimpleFileOptions::default();
            writer.start_file("settings.xml", opts).expect("start");
            writer.write_all(settings.as_bytes()).expect("write");
            writer.start_file("lastSettings.xml", opts).expect("start");
            writer.write_all(last_settings.as_bytes()).expect("write");
            writer
                .start_file("strategy_Portfolio.xml", opts)
                .expect("start");
            writer.write_all(portfolio.as_bytes()).expect("write");
            writer.finish().expect("finish");
        }
        buf
    }

    #[test]
    fn parses_symbol_and_timeframe_from_zip() {
        let bytes = build_sample_sqx(true, false);
        let meta = SqxParserImpl.parse(&bytes).expect("parse");
        assert_eq!(meta.symbol.as_deref(), Some("USATECHIDXUSD_exness"));
        assert_eq!(meta.timeframe.as_deref(), Some("H4"));
        assert_eq!(meta.instrument.as_deref(), Some("US100_NASDAQ_exness"));
        assert_eq!(meta.broker.as_deref(), Some("Exness"));
    }

    #[test]
    fn parses_long_only() {
        let meta = SqxParserImpl.parse(&build_sample_sqx(true, false)).unwrap();
        assert_eq!(meta.direction, Some(Direction::Long));
    }

    #[test]
    fn parses_both_directions() {
        let meta = SqxParserImpl.parse(&build_sample_sqx(true, true)).unwrap();
        assert_eq!(meta.direction, Some(Direction::Both));
    }

    #[test]
    fn parses_unknown_when_no_active_entries() {
        let meta = SqxParserImpl
            .parse(&build_sample_sqx(false, false))
            .unwrap();
        assert_eq!(meta.direction, Some(Direction::Unknown));
    }

    #[test]
    fn parses_plain_xml_fallback() {
        let xml = br#"<Result resultKey="Main: EURUSD/M15"><Timeframe type="String">M15</Timeframe><Symbol type="String">EURUSD</Symbol></Result>"#
            .to_vec();
        let meta = SqxParserImpl.parse(&xml).unwrap();
        assert_eq!(meta.symbol.as_deref(), Some("EURUSD"));
        assert_eq!(meta.timeframe.as_deref(), Some("M15"));
    }

    #[test]
    fn parses_fitness_from_settings() {
        let xml = br#"<ResultsGroup ResultName="S">
          <Fitnesses IS="0.91453" FS="0.954218" IST="0.737336" OOS="0.920228" />
        </ResultsGroup>"#
            .to_vec();
        let meta = SqxParserImpl.parse(&xml).unwrap();
        assert_eq!(meta.fitness_is, Some(0.91453));
        assert_eq!(meta.fitness_fs, Some(0.954218));
        assert_eq!(meta.fitness_oos, Some(0.920228));
    }

    /// Construye un blob SQStats sintético con el formato real:
    /// `[0x67][len u16 BE][nombre][f32 BE]`.
    fn build_sqstats_blob(entries: &[(&str, f32)]) -> String {
        use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
        let mut bytes = vec![0x01, 0x0C, 0x00, 0x00, 0x00, 0x02, 0x03, 0x15];
        bytes.extend_from_slice(&42.5f32.to_be_bytes());
        for (name, value) in entries {
            bytes.push(0x67);
            bytes.extend_from_slice(&(name.len() as u16).to_be_bytes());
            bytes.extend_from_slice(name.as_bytes());
            bytes.extend_from_slice(&value.to_be_bytes());
        }
        B64.encode(&bytes)
    }

    #[test]
    fn parses_sqx_stats_from_main_sample() {
        let main_blob = build_sqstats_blob(&[("RecoveryFactor", 47.87), ("TotalMFE", 38523.15)]);
        let other_blob = build_sqstats_blob(&[("RecoveryFactor", 8.32), ("TotalMFE", 1000.0)]);
        let xml = format!(
            r#"<ResultsGroup><Results><Result resultKey="Main: XAUUSD/H4"><ValuesMap>
              <stats_LQ1_direction_DD_1_L1_pl_DD_10_L1_sample_DD_10_L1__RQ1_ type="x"><SQStats version="2" e="b64">{main_blob}</SQStats></stats_LQ1_direction_DD_1_L1_pl_DD_10_L1_sample_DD_10_L1__RQ1_>
              <stats_LQ1_direction_DD_0_L1_pl_DD_10_L1_sample_DD_20_L1__RQ1_ type="x"><SQStats version="2" e="b64">{other_blob}</SQStats></stats_LQ1_direction_DD_0_L1_pl_DD_10_L1_sample_DD_20_L1__RQ1_>
            </ValuesMap></Result></Results></ResultsGroup>"#
        );
        // Sin dirección detectable: prefiere la muestra principal (_DD_10_).
        let meta = SqxParserImpl
            .parse(xml.as_bytes())
            .expect("parse");
        let rf = meta
            .sqx_metrics
            .iter()
            .find(|m| m.key == "RECOVERY_FACTOR")
            .expect("recovery factor canónico");
        assert!((rf.value - 47.87).abs() < 0.01);
        assert!(meta.sqx_metrics.iter().any(|m| m.key == "SQX_TotalMFE"));
        assert_eq!(meta.fitness_is, None);
    }

    #[test]
    fn parses_sqx_stats_without_direction_uses_first() {
        let blob = build_sqstats_blob(&[("RecoveryFactor", 2.5)]);
        let xml = format!(
            r#"<Result resultKey="Main: EURUSD/M15"><ValuesMap>
              <stats_x type="x"><SQStats version="2" e="b64">{blob}</SQStats></stats_x>
            </ValuesMap></Result>"#
        );
        let meta = SqxParserImpl.parse(xml.as_bytes()).unwrap();
        let rf = meta
            .sqx_metrics
            .iter()
            .find(|m| m.key == "RECOVERY_FACTOR")
            .unwrap();
        assert!((rf.value - 2.5).abs() < 0.001);
    }
}

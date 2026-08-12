//! Parser de metadatos de archivos de estrategia SQX.
//!
//! Formato real (verificado con muestra de StrategyQuant X):
//! - Los archivos `.sqx` son archivos ZIP que contienen `settings.xml`
//!   (resultados + símbolo/timeframe) y `strategy_Portfolio.xml`
//!   (reglas de la estrategia, de donde se deduce la dirección).
//! - Los `.xml` planos se aceptan como fallback (parseo directo del texto).

use std::io::{Cursor, Read};
use std::sync::LazyLock;

use regex::Regex;
use sqx_application::ports::SqxParser;
use sqx_domain::strategy::{Direction, StrategyMetadata};

/// Implementación del parser basada en el formato real de SQX.
#[derive(Debug, Default)]
pub struct SqxParserImpl;

impl SqxParser for SqxParserImpl {
    fn parse(&self, bytes: &[u8]) -> Option<StrategyMetadata> {
        let text = read_strategy_text(bytes);
        Some(parse_metadata(&text))
    }
}

/// Extrae el texto XML útil (settings + portfolio) de los bytes del archivo.
/// Si es un ZIP, lee las entradas correspondientes; si no, lo trata como texto.
fn read_strategy_text(bytes: &[u8]) -> String {
    if let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes)) {
        let mut settings = String::new();
        let mut portfolio = String::new();

        for entry_name in ["settings.xml", "strategy_Portfolio.xml"] {
            if let Ok(mut entry) = zip.by_name(entry_name) {
                let mut buf = String::new();
                if entry.read_to_string(&mut buf).is_ok() {
                    if settings.is_empty() && entry_name.starts_with("settings") {
                        settings = buf;
                    } else if portfolio.is_empty() {
                        portfolio = buf;
                    }
                }
            }
        }

        if settings.is_empty() && portfolio.is_empty() {
            return String::from_utf8_lossy(bytes).to_string();
        }
        format!("{settings}\n{portfolio}")
    } else {
        String::from_utf8_lossy(bytes).to_string()
    }
}

fn parse_metadata(text: &str) -> StrategyMetadata {
    StrategyMetadata {
        symbol: parse_symbol(text),
        timeframe: parse_timeframe(text),
        direction: parse_direction(text),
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

        let mut buf = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let opts = SimpleFileOptions::default();
            writer.start_file("settings.xml", opts).expect("start");
            writer.write_all(settings.as_bytes()).expect("write");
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
}

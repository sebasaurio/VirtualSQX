//! Parser de reportes HTML de backtest de MetaTrader (MT4/MT5).
//!
//! Los reportes generados por el Strategy Tester («Save as Report») son HTML
//! con una tabla de pares etiqueta -> valor. El parser extrae las filas de dos
//! celdas, normaliza las etiquetas (inglés/español, MT4/MT5) a claves
//! canónicas de métrica y resuelve los metadatos (símbolo, timeframe, modelo,
//! depósito, rango de fechas).

use std::sync::LazyLock;

use regex::Regex;
use sqx_application::ports::MtReportParser;
use sqx_domain::backtest_result::{
    BacktestMetric, BacktestSource, ParsedBacktestReport, METRIC_ABSOLUTE_DRAWDOWN,
    METRIC_AVERAGE_LOSS_TRADE, METRIC_AVERAGE_PROFIT_TRADE, METRIC_EXPECTED_PAYOFF,
    METRIC_GROSS_LOSS, METRIC_GROSS_PROFIT, METRIC_LARGEST_LOSS_TRADE, METRIC_LARGEST_PROFIT_TRADE,
    METRIC_LONG_TRADES, METRIC_LOSS_TRADES, METRIC_MAX_CONSECUTIVE_LOSSES,
    METRIC_MAX_CONSECUTIVE_WINS, METRIC_MAXIMAL_DRAWDOWN, METRIC_NET_PROFIT,
    METRIC_PROFIT_FACTOR, METRIC_PROFIT_TRADES, METRIC_RECOVERY_FACTOR,
    METRIC_RELATIVE_DRAWDOWN, METRIC_SHARPE_RATIO, METRIC_SHORT_TRADES, METRIC_TOTAL_TRADES,
};

/// Implementación del parser de reportes MT4/MT5.
#[derive(Debug, Default)]
pub struct MtReportParserImpl;

impl MtReportParser for MtReportParserImpl {
    fn parse(&self, bytes: &[u8]) -> Option<ParsedBacktestReport> {
        let html = decode_text(bytes);
        let pairs = extract_label_value_pairs(&html);
        if pairs.is_empty() {
            return None;
        }
        let source = detect_source(&html, &pairs);
        Some(build_report(source, &pairs))
    }
}

/// Decodifica el texto del reporte. MT4/MT5 guardan el HTML en UTF-8, pero
/// el «Save as Report» de MT5 a veces escribe UTF-16LE con BOM.
fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

// ---------------------------------------------------------------------------
// Extracción de pares etiqueta -> valor del HTML
// ---------------------------------------------------------------------------

static RE_ROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<tr[^>]*>(.*?)</tr>").expect("valid regex"));
static RE_CELL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<t[dh][^>]*>(.*?)</t[dh]>").expect("valid regex")
});
static RE_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<[^>]+>").expect("valid regex")
});
/// Timeframe MT5 con rango empaquetado: "H4 (2026.01.01 - 2026.09.03)".
static RE_TF_RANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*([A-Za-z0-9]+)\s*\(\s*([0-9.]+)\s*-\s*([0-9.]+)\s*\)\s*$").expect("valid regex")
});

/// Normaliza un texto de celda HTML: quita tags, decodifica entidades y
/// colapsa espacios.
fn clean_cell(raw: &str) -> String {
    let stripped = RE_TAG.replace_all(raw, " ");
    let decoded = stripped
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&ndash;", "-")
        .replace("&mdash;", "-")
        .replace("&times;", "x");
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_label_value_pairs(html: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for row in RE_ROW.captures_iter(html) {
        let body = &row[1];
        let cells: Vec<String> = RE_CELL
            .captures_iter(body)
            .map(|c| clean_cell(&c[1]))
            .filter(|c| !c.is_empty())
            .collect();
        // Los reportes MT5 agrupan varias métricas por fila (2, 4, 6+ celdas):
        // se leen como pares consecutivos etiqueta -> valor. Las filas de trades
        // (timestamps y valores) se descartan porque sus celdas no parecen etiquetas.
        if cells.len() >= 2 && cells.len().is_multiple_of(2) {
            for pair in cells.chunks(2) {
                if looks_like_label(&pair[0]) {
                    pairs.push((pair[0].clone(), pair[1].clone()));
                }
            }
        }
    }
    pairs
}

// ---------------------------------------------------------------------------
// Detección de plataforma (MT4 / MT5)
// ---------------------------------------------------------------------------

fn detect_source(html: &str, pairs: &[(String, String)]) -> BacktestSource {
    let text = html.to_lowercase();
    if text.contains("metatrader 5")
        || text.contains("metatrader5")
        || pairs
            .iter()
            .any(|(l, _)| contains_any(l, &["recovery factor", "sharpe ratio", "lR correlation", "balance drawdown", "equity drawdown"]))
    {
        BacktestSource::Mt5
    } else if text.contains("metatrader 4")
        || text.contains("metatrader4")
        || pairs.iter().any(|(l, _)| contains_any(l, &["maximal drawdown", "relative drawdown", "absolute drawdown"]))
    {
        BacktestSource::Mt4
    } else {
        BacktestSource::Unknown
    }
}

fn contains_any(label: &str, needles: &[&str]) -> bool {
    let label = label.to_lowercase();
    needles.iter().any(|n| label.contains(n))
}

// ---------------------------------------------------------------------------
// Reconocimiento de etiquetas y construcción del reporte
// ---------------------------------------------------------------------------

/// Términos de metadatos (EN/ES) que identifican una etiqueta de reporte.
const META_NEEDLES: &[&str] = &[
    "symbol",
    "símbolo",
    "simbolo",
    "period",
    "timeframe",
    "período",
    "periodo",
    "model",
    "initial deposit",
    "depósito inicial",
    "deposito inicial",
    "deposit",
    "from",
    "to",
    "spread",
];

/// (clave canónica, [términos EN, ...], [términos ES, ...])
const RULES: &[(&str, &[&str], &[&str])] = &[
    (METRIC_NET_PROFIT, &["total net profit"], &["beneficio neto total", "beneficio neto"]),
    (METRIC_GROSS_PROFIT, &["gross profit"], &["beneficio bruto"]),
    (METRIC_GROSS_LOSS, &["gross loss"], &["pérdida bruta", "perdida bruta"]),
    (METRIC_PROFIT_FACTOR, &["profit factor"], &["factor de beneficio", "factor beneficio"]),
    (METRIC_EXPECTED_PAYOFF, &["expected payoff"], &["recompensa esperada", "retorno esperado"]),
    (METRIC_RECOVERY_FACTOR, &["recovery factor"], &["factor de recuperación", "factor recuperacion"]),
    (METRIC_SHARPE_RATIO, &["sharpe ratio"], &["ratio de sharpe", "ratio sharpe"]),
    (METRIC_ABSOLUTE_DRAWDOWN, &["absolute drawdown", "balance drawdown absolute"], &["disminución absoluta", "disminucion absoluta"]),
    (METRIC_MAXIMAL_DRAWDOWN, &["maximal drawdown", "balance drawdown maximal"], &["disminución máxima", "disminucion maxima"]),
    (METRIC_RELATIVE_DRAWDOWN, &["relative drawdown", "equity drawdown relative"], &["disminución relativa", "disminucion relativa"]),
    (METRIC_TOTAL_TRADES, &["total trades"], &["total de operaciones", "operaciones totales"]),
    (METRIC_SHORT_TRADES, &["short trades", "short positions"], &["operaciones cortas", "posiciones cortas"]),
    (METRIC_LONG_TRADES, &["long trades", "long positions"], &["operaciones largas", "posiciones largas"]),
    (METRIC_PROFIT_TRADES, &["profit trades"], &["operaciones ganadoras", "transacciones rentables", "operaciones con beneficio"]),
    (METRIC_LOSS_TRADES, &["loss trades"], &["operaciones perdedoras", "transacciones con pérdidas", "transacciones con perdidas"]),
    (METRIC_LARGEST_PROFIT_TRADE, &["largest profit trade"], &["operación ganadora más grande", "mayor operación ganadora", "mayor transacción rentable"]),
    (METRIC_LARGEST_LOSS_TRADE, &["largest loss trade"], &["operación perdedora más grande", "mayor operación perdedora"]),
    (METRIC_AVERAGE_PROFIT_TRADE, &["average profit trade"], &["operación ganadora promedio", "ganancia media por operación"]),
    (METRIC_AVERAGE_LOSS_TRADE, &["average loss trade"], &["operación perdedora promedio", "pérdida media por operación", "perdida media por operacion"]),
    (METRIC_MAX_CONSECUTIVE_WINS, &["maximum consecutive wins", "maximal consecutive profit"], &["racha máxima de ganancias", "máxima cantidad de ganancias consecutivas"]),
    (METRIC_MAX_CONSECUTIVE_LOSSES, &["maximum consecutive losses", "maximal consecutive loss"], &["racha máxima de pérdidas", "máxima cantidad de pérdidas consecutivas"]),
];

/// Determina si una celda parece una etiqueta de reporte (y no un dato suelto
/// de la tabla de trades): termina en `:` o coincide con un término conocido.
fn looks_like_label(label: &str) -> bool {
    let t = label.trim();
    if t.ends_with(':') {
        return true;
    }
    if contains_any(t, META_NEEDLES) {
        return true;
    }
    RULES
        .iter()
        .any(|(_, en, es)| contains_any(t, en) || contains_any(t, es))
}

// ---------------------------------------------------------------------------
// Construcción del reporte a partir de los pares
// ---------------------------------------------------------------------------

fn build_report(source: BacktestSource, pairs: &[(String, String)]) -> ParsedBacktestReport {
    let mut report = ParsedBacktestReport {
        source,
        ..Default::default()
    };

    for (label, value) in pairs {
        let clean_value = value.trim().to_string();

        // Metadatos
        if contains_any(label, &["symbol", "símbolo", "simbolo"]) && report.symbol.is_none() {
            report.symbol = Some(clean_value.clone());
            push_raw(&mut report.raw_labels, label, &clean_value);
            continue;
        }
        if (contains_any(label, &["period", "timeframe", "período", "periodo"]))
            && !contains_any(label, &["test"])
            && report.timeframe.is_none()
        {
            // MT5 empaqueta el rango: "H4 (2026.01.01 - 2026.09.03)".
            if let Some(caps) = RE_TF_RANGE.captures(&clean_value) {
                report.timeframe = Some(caps[1].to_string());
                report.test_from = Some(caps[2].to_string());
                report.test_to = Some(caps[3].to_string());
            } else {
                report.timeframe = Some(clean_value.clone());
            }
            push_raw(&mut report.raw_labels, label, &clean_value);
            continue;
        }
        if contains_any(label, &["model"]) && report.model.is_none() {
            report.model = Some(clean_value.clone());
            push_raw(&mut report.raw_labels, label, &clean_value);
            continue;
        }
        if label.trim().eq_ignore_ascii_case("from") || contains_any(label, &["from date"]) {
            report.test_from = Some(clean_value.clone());
            push_raw(&mut report.raw_labels, label, &clean_value);
            continue;
        }
        if label.trim().eq_ignore_ascii_case("to") || contains_any(label, &["to date"]) {
            report.test_to = Some(clean_value.clone());
            push_raw(&mut report.raw_labels, label, &clean_value);
            continue;
        }
        if contains_any(label, &["initial deposit", "depósito inicial", "deposito inicial", "deposit"])
    && report.deposit.is_none()
{
            report.deposit = parse_number(&clean_value);
            push_raw(&mut report.raw_labels, label, &clean_value);
            continue;
        }
        if contains_any(label, &["spread"]) {
            push_raw(&mut report.raw_labels, label, &clean_value);
            continue;
        }

        // Métricas canónicas
        if let Some((key, _, _)) = RULES
            .iter()
            .find(|(_, en, es)| contains_any(label, en) || contains_any(label, es))
        {
            if !report.metrics.iter().any(|m| m.key == *key) {
                report.metrics.push(BacktestMetric {
                    key: (*key).to_string(),
                    value: parse_number(&clean_value).unwrap_or(0.0),
                    raw: clean_value.clone(),
                });
            }
        }

        push_raw(&mut report.raw_labels, label, &clean_value);
    }

    report
}

fn push_raw(raw_labels: &mut Vec<(String, String)>, label: &str, value: &str) {
    if !raw_labels.iter().any(|(l, _)| l == label) {
        raw_labels.push((label.to_string(), value.to_string()));
    }
}

// ---------------------------------------------------------------------------
// Parseo numérico liberal
// ---------------------------------------------------------------------------

static RE_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"-?[0-9][0-9., ]*[0-9]|-?[0-9]").expect("valid regex")
});

/// Extrae el primer número de un texto tipo "1 234.56 (7.77%)" o "-670,686.95".
fn parse_number(raw: &str) -> Option<f64> {
    let candidate = RE_NUMBER.find(raw)?.as_str().to_string();
    // Elimina espacios y símbolos de moneda.
    let cleaned: String = candidate
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-')
        .collect();
    if cleaned.is_empty() || cleaned == "-" {
        return None;
    }
    let normalized = normalize_decimal(&cleaned)?;
    normalized.parse::<f64>().ok()
}

/// Resuelve la ambigüedad de separadores decimales/miles.
/// - Si hay punto y coma, el último de ellos es el decimal.
/// - Si solo hay comas: si coincide con `N,NN` al final, es decimal; si no, miles.
fn normalize_decimal(num: &str) -> Option<String> {
    if num.contains('.') && num.contains(',') {
        let last_dot = num.rfind('.')?;
        let last_comma = num.rfind(',')?;
        if last_comma > last_dot {
            // "1.234,56" -> "1234.56"
            let (int_part, dec_part) = num.rsplit_once(',')?;
            Some(format!("{}.{}", int_part.replace(['.', ','], ""), dec_part))
        } else {
            // "1,234.56" -> "1234.56"
            Some(num.replace(',', ""))
        }
    } else if num.contains('.') {
        if num.matches('.').count() > 1 {
            // "1.234.567" -> miles sin decimales
            Some(num.replace('.', ""))
        } else {
            Some(num.to_string())
        }
    } else if num.contains(',') {
        // Coma única: decimal si a su derecha hay 1-2 dígitos, miles si no.
        if num.matches(',').count() == 1 {
            let digits_after = num.len() - num.find(',').unwrap() - 1;
            if (1..=2).contains(&digits_after) {
                Some(num.replace(',', "."))
            } else {
                Some(num.replace(',', ""))
            }
        } else {
            Some(num.replace(',', ""))
        }
    } else {
        Some(num.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mt4_html() -> &'static str {
        r#"<html><body>
        <table>
          <tr><td>Symbol</td><td>EURUSD</td></tr>
          <tr><td>Period</td><td>M15</td></tr>
          <tr><td>Model</td><td>Every tick</td></tr>
          <tr><td>Initial Deposit</td><td>10 000.00</td></tr>
          <tr><td>Total Net Profit</td><td>1 234.56</td></tr>
          <tr><td>Gross Profit</td><td>2 345.67</td></tr>
          <tr><td>Gross Loss</td><td>-1 111.11</td></tr>
          <tr><td>Profit Factor</td><td>2.11</td></tr>
          <tr><td>Expected Payoff</td><td>12.34</td></tr>
          <tr><td>Absolute Drawdown</td><td>100.00</td></tr>
          <tr><td>Maximal Drawdown</td><td>200.00 (2.00%)</td></tr>
          <tr><td>Relative Drawdown</td><td>3.00%</td></tr>
          <tr><td>Total Trades</td><td>100</td></tr>
          <tr><td>Short Trades (won %)</td><td>40 (60.00%)</td></tr>
          <tr><td>Long Trades (won %)</td><td>60 (50.00%)</td></tr>
          <tr><td>Profit Trades (% of total)</td><td>55</td></tr>
          <tr><td>Loss trades</td><td>45</td></tr>
        </table>
        </body></html>"#
    }

    fn mt5_html() -> &'static str {
        r#"<html><body>
        <table class="reportParameterTable">
          <tr><td>Symbol</td><td>XAUUSD</td></tr>
          <tr><td>Timeframe</td><td>H1</td></tr>
          <tr><td>Initial Deposit</td><td>100000.00</td></tr>
          <tr><td>Balance Drawdown Absolute</td><td>5 000.00</td></tr>
          <tr><td>Balance Drawdown Maximal</td><td>26 114.54 (7.77%)</td></tr>
          <tr><td>Equity Drawdown Relative</td><td>9.25%</td></tr>
          <tr><td>Profit Factor</td><td>1.44</td></tr>
          <tr><td>Expected Payoff</td><td>478.72</td></tr>
          <tr><td>Recovery Factor</td><td>9.34</td></tr>
          <tr><td>Sharpe Ratio</td><td>0.88</td></tr>
          <tr><td>Total Trades</td><td>611</td></tr>
        </table>
        </body></html>"#
    }

    fn find_metric<'a>(report: &'a ParsedBacktestReport, key: &str) -> Option<&'a BacktestMetric> {
        report.metrics.iter().find(|m| m.key == key)
    }

    #[test]
    fn parses_mt4_report() {
        let report = MtReportParserImpl.parse(mt4_html().as_bytes()).unwrap();
        assert_eq!(report.source, BacktestSource::Mt4);
        assert_eq!(report.symbol.as_deref(), Some("EURUSD"));
        assert_eq!(report.timeframe.as_deref(), Some("M15"));
        assert_eq!(report.model.as_deref(), Some("Every tick"));
        assert_eq!(report.deposit, Some(10_000.0));
        assert_eq!(find_metric(&report, METRIC_NET_PROFIT).unwrap().value, 1_234.56);
        assert_eq!(find_metric(&report, METRIC_GROSS_LOSS).unwrap().value, -1_111.11);
        assert_eq!(find_metric(&report, METRIC_PROFIT_FACTOR).unwrap().value, 2.11);
        assert_eq!(find_metric(&report, METRIC_TOTAL_TRADES).unwrap().value, 100.0);
        assert!(report.raw_labels.len() >= 16);
    }

    #[test]
    fn parses_mt5_report_and_detects_source() {
        let report = MtReportParserImpl.parse(mt5_html().as_bytes()).unwrap();
        assert_eq!(report.source, BacktestSource::Mt5);
        assert_eq!(report.symbol.as_deref(), Some("XAUUSD"));
        assert_eq!(report.timeframe.as_deref(), Some("H1"));
        assert_eq!(find_metric(&report, METRIC_MAXIMAL_DRAWDOWN).unwrap().value, 26_114.54);
        assert_eq!(find_metric(&report, METRIC_RECOVERY_FACTOR).unwrap().value, 9.34);
        assert_eq!(find_metric(&report, METRIC_SHARPE_RATIO).unwrap().value, 0.88);
        assert_eq!(find_metric(&report, METRIC_RELATIVE_DRAWDOWN).unwrap().value, 9.25);
    }

    #[test]
    fn parses_spanish_labels() {
        let html = r#"<table>
          <tr><td>Símbolo</td><td>EURUSD</td></tr>
          <tr><td>Período</td><td>H4</td></tr>
          <tr><td>Depósito inicial</td><td>10.000,00</td></tr>
          <tr><td>Beneficio neto total</td><td>5.432,10</td></tr>
          <tr><td>Factor de beneficio</td><td>1,85</td></tr>
          <tr><td>Disminución máxima</td><td>300,00 (3,00%)</td></tr>
        </table>"#;
        let report = MtReportParserImpl.parse(html.as_bytes()).unwrap();
        assert_eq!(report.symbol.as_deref(), Some("EURUSD"));
        assert_eq!(report.timeframe.as_deref(), Some("H4"));
        assert_eq!(report.deposit, Some(10_000.0));
        assert_eq!(find_metric(&report, METRIC_NET_PROFIT).unwrap().value, 5_432.10);
        assert_eq!(find_metric(&report, METRIC_PROFIT_FACTOR).unwrap().value, 1.85);
        assert_eq!(find_metric(&report, METRIC_MAXIMAL_DRAWDOWN).unwrap().value, 300.0);
    }

    #[test]
    fn parses_utf16_le_report_with_bom() {
        // El «Save as Report» de MT5 puede escribir HTML en UTF-16LE con BOM.
        let html = r#"<table>
          <tr align="right"><td>Symbol:</td><td><b>XAUUSD.sa</b></td></tr>
          <tr align="right"><td>Total Net Profit:</td><td><b>2 029.83</b></td></tr>
          <tr align="right"><td>Profit Factor:</td><td><b>2.77</b></td></tr>
          <tr align="right"><td>Recovery Factor:</td><td><b>1.98</b></td></tr>
          <tr align="right"><td>Total Trades:</td><td><b>20</b></td></tr>
        </table>"#;
        let mut bytes = vec![0xFF, 0xFE]; // BOM UTF-16LE
        for u in html.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        let report = MtReportParserImpl.parse(&bytes).unwrap();
        assert_eq!(report.source, BacktestSource::Mt5);
        assert_eq!(report.symbol.as_deref(), Some("XAUUSD.sa"));
        assert_eq!(find_metric(&report, METRIC_NET_PROFIT).unwrap().value, 2_029.83);
        assert_eq!(find_metric(&report, METRIC_PROFIT_FACTOR).unwrap().value, 2.77);
        assert_eq!(find_metric(&report, METRIC_TOTAL_TRADES).unwrap().value, 20.0);
    }

    #[test]
    fn returns_none_for_non_report_html() {
        assert!(MtReportParserImpl.parse(b"<html><body><p>Hello</p></body></html>").is_none());
    }

    #[test]
    fn parses_mt5_multi_column_rows_and_skips_trades() {
        // Estructura real de MT5: filas con 2, 4 o 6 celdas (label, value, ...)
        // y tablas de Orders/Deals con muchas celdas que no son etiquetas.
        let html = r##"<html><body><table cellspacing="1" cellpadding="3" border="0">
          <tr align="right"><td nowrap colspan="3">Expert:</td><td nowrap colspan="10" align="left"><b>Strategy EMA</b></td></tr>
          <tr align="right"><td nowrap colspan="3">Symbol:</td><td nowrap colspan="10" align="left"><b>XAUUSD.sa</b></td></tr>
          <tr align="right"><td nowrap colspan="3">Period:</td><td nowrap colspan="10" align="left"><b>H4 (2026.01.01 - 2026.09.03)</b></td></tr>
          <tr align="right"><td nowrap colspan="3">Initial Deposit:</td><td nowrap colspan="10" align="left"><b>10 000.00</b></td></tr>
          <tr align="right">
            <td nowrap colspan="3">Total Net Profit:</td><td nowrap><b>2 029.83</b></td>
            <td nowrap colspan="3">Balance Drawdown Absolute:</td><td nowrap><b>0.00</b></td>
            <td nowrap colspan="3">Equity Drawdown Absolute:</td><td nowrap colspan="2"><b>0.00</b></td>
          </tr>
          <tr align="right">
            <td nowrap colspan="3">Gross Profit:</td><td nowrap><b>3 176.82</b></td>
            <td nowrap colspan="3">Balance Drawdown Maximal:</td><td nowrap><b>784.43 (6.42%)</b></td>
            <td nowrap colspan="3">Equity Drawdown Maximal:</td><td nowrap colspan="2"><b>1 024.92 (8.27%)</b></td>
          </tr>
          <tr align="right">
            <td nowrap colspan="3">Profit Factor:</td><td nowrap><b>2.77</b></td>
            <td nowrap colspan="3">Expected Payoff:</td><td nowrap><b>101.49</b></td>
            <td nowrap colspan="3">Recovery Factor:</td><td nowrap colspan="2"><b>1.98</b></td>
          </tr>
          <tr align="right">
            <td nowrap colspan="3">Total Trades:</td><td nowrap><b>20</b></td>
            <td nowrap colspan="3">Short Trades (won %):</td><td nowrap><b>0 (0.00%)</b></td>
            <td nowrap colspan="3">Long Trades (won %):</td><td nowrap colspan="2"><b>20 (55.00%)</b></td>
          </tr>
        </table>
        <table><tr align="center" bgcolor="#E5F0FC">
          <td nowrap><b>Open Time</b></td><td nowrap><b>Order</b></td><td nowrap><b>Symbol</b></td>
          <td nowrap><b>Type</b></td><td nowrap><b>Volume</b></td><td nowrap><b>Price</b></td>
        </tr>
        <tr align="right"><td>2026.01.02 04:00:00</td><td>2</td><td>XAUUSD.sa</td><td>buy stop</td><td>0.03 / 0</td><td>4549.70</td></tr>
        </table>
        </body></html>"##;
        let report = MtReportParserImpl.parse(html.as_bytes()).unwrap();
        assert_eq!(report.source, BacktestSource::Mt5);
        assert_eq!(report.symbol.as_deref(), Some("XAUUSD.sa"));
        // El rango empaquetado se separa en timeframe y fechas.
        assert_eq!(report.timeframe.as_deref(), Some("H4"));
        assert_eq!(report.test_from.as_deref(), Some("2026.01.01"));
        assert_eq!(report.test_to.as_deref(), Some("2026.09.03"));
        assert_eq!(report.deposit, Some(10_000.0));
        assert_eq!(find_metric(&report, METRIC_NET_PROFIT).unwrap().value, 2_029.83);
        assert_eq!(find_metric(&report, METRIC_MAXIMAL_DRAWDOWN).unwrap().value, 784.43);
        assert_eq!(find_metric(&report, METRIC_PROFIT_FACTOR).unwrap().value, 2.77);
        assert_eq!(find_metric(&report, METRIC_RECOVERY_FACTOR).unwrap().value, 1.98);
        assert_eq!(find_metric(&report, METRIC_TOTAL_TRADES).unwrap().value, 20.0);
        assert_eq!(find_metric(&report, METRIC_SHORT_TRADES).unwrap().value, 0.0);
        assert_eq!(find_metric(&report, METRIC_LONG_TRADES).unwrap().value, 20.0);
        // Las filas de trades no deben contaminar las etiquetas crudas.
        assert!(!report
            .raw_labels
            .iter()
            .any(|(l, _)| l.contains("buy stop") || l.contains("4549.70")));
    }

    #[test]
    fn ignores_trade_table_rows_with_many_cells() {
        let html = r#"<table>
          <tr><td>Symbol</td><td>EURUSD</td></tr>
          <tr><td>Total Net Profit</td><td>100.00</td></tr>
          <tr><td>1</td><td>2020.01.01</td><td>buy</td><td>1.1000</td><td>1.2000</td><td>10.00</td></tr>
        </table>"#;
        let report = MtReportParserImpl.parse(html.as_bytes()).unwrap();
        assert_eq!(report.symbol.as_deref(), Some("EURUSD"));
        assert_eq!(report.metrics.len(), 1);
        // El par suelto "buy -> 1.1000" no debe llegar a las etiquetas crudas.
        assert!(!report
            .raw_labels
            .iter()
            .any(|(l, _)| l.contains("buy") || l.contains("1.1000")));
    }
}
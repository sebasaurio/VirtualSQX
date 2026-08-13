//! Test de integración contra un archivo `.sqx` real generado por
//! StrategyQuant X (fixture proveniente de `D:\Trading\Strategies\...`).
//! Valida que el parser sigue funcionando con el formato real de SQX.

use sqx_application::ports::SqxParser;
use sqx_domain::strategy::Direction;
use sqx_infrastructure::SqxParserImpl;

#[test]
fn parses_real_sqx_sample() {
    let bytes = std::fs::read("tests/fixtures/sample.sqx").expect("fixture present");
    let meta = SqxParserImpl.parse(&bytes).expect("should parse real .sqx");

    assert_eq!(meta.symbol.as_deref(), Some("USATECHIDXUSD_exness"));
    assert_eq!(meta.timeframe.as_deref(), Some("H4"));
    assert_eq!(meta.direction, Some(Direction::Long));
    assert_eq!(meta.instrument.as_deref(), Some("US100_NASDAQ_exness"));
    assert_eq!(meta.broker.as_deref(), Some("Exness"));
}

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
    assert_eq!(
        meta.instrument_name.as_deref(),
        Some("USA 100 Technical Index")
    );
    assert_eq!(meta.instrument_base.as_deref(), Some("USATECHIDXUSD"));
    assert_eq!(meta.engine.as_deref(), Some("MetaTrader5 (hedged)"));
    assert_eq!(meta.entry_indicators.as_deref(), Some("TrueRange"));
    assert_eq!(meta.exit_indicators.as_deref(), Some("BollingerBands"));
    assert_eq!(meta.money_management.as_deref(), Some("FixedSize"));
    assert_eq!(meta.lot_size, Some(0.1));
    assert_eq!(meta.global_sl, Some(0.0));
    assert_eq!(meta.global_pt, Some(0.0));
    assert_eq!(meta.fitness_is, Some(0.91453));
    // Métricas del blob SQStats (muestra principal, dirección long).
    let rf = meta
        .sqx_metrics
        .iter()
        .find(|m| m.key == "RECOVERY_FACTOR")
        .expect("recovery factor SQX");
    assert!((rf.value - 47.87).abs() < 0.01);
    assert!(meta.sqx_metrics.iter().any(|m| m.key == "SQX_TotalMFE"));
    for block in [
        "TrueRange",
        "EnterAtStop",
        "CloseAllPositions",
        "MarketPositionIsLong",
    ] {
        assert!(
            meta.logic_blocks.iter().any(|b| b == block),
            "falta el bloque {block}"
        );
    }
}

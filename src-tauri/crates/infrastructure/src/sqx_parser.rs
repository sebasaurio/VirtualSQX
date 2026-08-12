//! Parser de metadatos de archivos de estrategia SQX.
//!
//! STUB: devuelve `None` hasta disponer de una muestra real generada por
//! StrategyQuant X. La infraestructura queda lista para reemplazarlo.

use sqx_application::ports::SqxParser;
use sqx_domain::strategy::StrategyMetadata;

pub struct SqxParserStub;

impl SqxParser for SqxParserStub {
    fn parse(&self, _content: &str) -> Option<StrategyMetadata> {
        None
    }
}

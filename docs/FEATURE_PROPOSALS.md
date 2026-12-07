# Propuestas de funcionalidades para SQX Strategy Organizer

**Fecha de investigación:** 12 de octubre de 2026  
**Objetivo:** convertir hallazgos del repositorio, herramientas relacionadas y referencias públicas en opciones concretas para una sesión posterior de planificación.  
**Estado:** propuestas para discusión; no constituyen un compromiso de implementación.

## Resumen

VirtualSQX ya resuelve la organización local de estrategias y proyectos `.cfx`: escaneo de archivos, metadatos SQX, carpetas, colecciones, tags, estados, notas, búsqueda, deduplicación, historial y versiones de proyectos. La siguiente etapa puede mejorar tres trabajos que hoy quedan entre esas capacidades:

1. **Recuperar y mantener segura la biblioteca:** papelera reversible y backups que se puedan restaurar y verificar.
2. **Encontrar subconjuntos sin rehacer filtros:** vistas guardadas con criterios y columnas configurables.
3. **Conectar organización con evaluación:** conservar procedencia y adjuntar resultados de SQXTools, SQXPlugins o MetaTrader Analyzer sin duplicar sus motores cuantitativos.

La recomendación es planificar primero la papelera (ya figura como pendiente), respaldo/restauración fiable y vistas guardadas. Las integraciones de análisis deben comenzar como importación de artefactos con formato definido; no conviene incorporar de inmediato los motores externos al proceso Tauri.

## Estado observado

- El [README](../README.md) describe una app local de solo lectura para los archivos de estrategias y proyectos, con SQLite, filtros combinados, estados, colecciones, tags, exportación CSV, duplicados, huérfanos e historial.
- El parser de estrategias consume `settings.xml`, `lastSettings.xml` y `strategy_Portfolio.xml` ([`sqx_parser.rs`](../src-tauri/crates/infrastructure/src/sqx_parser.rs)); no se observó una capa de métricas de backtest comparable a los analizadores de los repos vecinos.
- Los `.cfx` guardan tareas, databanks, snapshots, favoritos, tags e historial. La restauración de una versión crea previamente un snapshot de seguridad ([`use_cases.rs`](../src-tauri/crates/application/src/use_cases.rs)).
- La papelera aparece expresamente en el roadmap del README. Hoy existe quitar de la biblioteca y la vista de huérfanos, pero no una papelera con retención y restauración.
- Hay exportación de backup, pero el comando copia el archivo `database.sqlite` directamente con `std::fs::copy` ([`lib.rs`](../src-tauri/src/lib.rs)). La base se abre en modo WAL ([`sqlite.rs`](../src-tauri/crates/infrastructure/src/sqlite.rs)); SQLite documenta el Online Backup API y `VACUUM INTO` para crear snapshots consistentes mientras la base está activa.
- La paginación actual reduce elementos renderizados, pero el backend aún devuelve la lista completa; esto ya está identificado en [`AUDIT.md`](../AUDIT.md). Las mejoras de escala deberían considerar paginación SQL/cursor además de la UI.

## Referencias a los demás repositorios

Se revisaron los repositorios hermanos disponibles junto a `VirtualSQX`. La tabla indica qué patrón puede informar una propuesta y cuándo la referencia no aporta un feature directo al Organizer.

| Repositorio | Capacidades observadas | Posible aporte a VirtualSQX |
|---|---|---|
| [BlockSettings](../../BlockSettings/README.md) | Calibra rangos de bloques `.sqb` según símbolo, timeframe, volatilidad y modo de estrategia. | Enlazar/exportar artefactos de calibración desde una ficha o proyecto; dejar la calibración en su herramienta especializada. |
| [MetatraderAnalysis](../../MetatraderAnalysis/metatrader-analyzer/README.md) | Importa CSV/HTML y ofrece métricas, equity, riesgo, análisis temporal, MAE/MFE y optimización de portafolio. | Adjuntar reporte/importación de resultados a una estrategia; no replicar sus visualizaciones y simulaciones. |
| [SQXPlugins](../../SQXPlugins/README.md) | Plugins SQX para costos, drawdown, edge genuino, degradación OOS, walk-forward, sesiones, rachas y calidad/timing de trades. | Mantener vínculos a análisis y resultados/versiones; usar su catálogo para decidir qué resúmenes mostrar. |
| [SQXTools](../../SQXTools/README.md) | Evaluación de cohortes, reportes Markdown/dashboards, correlación y portafolios, validación anti-overfit, pipelines y telemetría. | Integración por importación de reportes/manifiestos, procedencia y grupos de estrategias; evitar acoplar el Organizer al runtime Python/GPU. |
| [ToolsManager](../../ToolsManager/README.md) | Aplicación Next.js de plantilla inicial. | No se identificó una capacidad de producto reutilizable en el estado documental revisado. |
| [TradeToTelegram](../../TradeToTelegram/README.md) | Alertas y control de MT5, resúmenes, monitoreo de drawdown, circuit breaker y enrutamiento multicuenta. | Referencia potencial para notificaciones opt-in en una fase futura; no introducir control de trading en una biblioteca de archivos. |
| [antigravity-rtk](../../antigravity-rtk/README.md) | Herramientas de terminal/agentes, recall de salida y configuración RTK. | Infraestructura de desarrollo; sin feature de usuario para este producto. |
| [antigravity-statusline](../../antigravity-statusline/README.md) | Estado de agentes, cuotas, contexto y Git en terminal. | Infraestructura de desarrollo; sin feature de usuario para este producto. |
| [broker-sync-sqx](../../franco/broker-sync-sqx/README.md) | Autoridad de especificaciones de broker, sesiones, spreads y datos M1 con MT5/SQX. | Mostrar procedencia/especificaciones importadas si existe un caso; no crear una segunda fuente de verdad de brokers. |
| [bff-orchestrator-sqx](../../franco/bff-orchestrator-sqx/README.md) | Estado de proyectos y jobs, historial, API agregadora, SSE y resiliencia de integraciones. | Referencia para mostrar estado/procedencia de ejecuciones externas; es una integración de mayor costo. |
| [custom-project-sqx](../../franco/custom-project-sqx/README.md) | Genera `.cfx`, ejecuta pipelines, versiona proyectos y expone telemetría. | Comparar versiones de configuración y enlazar estrategia ↔ proyecto ↔ tarea/ejecución. |
| [web-orchestrator-sqx](../../franco/web-orchestrator-sqx/README.md) | Builder, handoff de presets, cockpit, ciclo de vida y vistas Kanban/tabla. | Reutilizar patrones de handoff y ciclo de vida, manteniendo el Organizer local y enfocado en catálogo. |

## Propuestas priorizadas

La prioridad ordena qué conviene llevar primero a planificación. Los tamaños son una primera estimación relativa, no un compromiso.

| Prioridad | Propuesta | Tamaño | Motivo |
|---|---|---:|---|
| P0 | Papelera reversible para estrategias y proyectos | M | Pendiente explícito; reduce el costo de errores al limpiar o reorganizar. |
| P1 | Backup consistente, restauración y verificación | M | Existe exportación, pero no restauración visible; el archivo usa WAL y la copia actual no invoca la API de snapshot de SQLite. |
| P1 | Vistas guardadas (filtros, orden y columnas) | M | Aprovecha búsqueda/facetas existentes y evita repetir filtros habituales. |
| P1 | Comparador semántico de versiones `.cfx` | M | Ya hay snapshots y restore; falta convertir versiones en cambios comprensibles para el usuario. |
| P2 | Procedencia estrategia–proyecto–ejecución | L | Une el catálogo con `.cfx` y los pipelines del ecosistema sin perder el rastro del origen. |
| P2 | Importar dossiers y resultados de evaluación | L | Permite consultar evidencia cuantitativa desde la biblioteca reutilizando SQXTools/Plugins/Analyzer. |
| P2 | Centro de salud de biblioteca y escaneos | M | Hace visibles errores, archivos modificados, fuentes desconectadas y cobertura de metadatos. |
| P3 | Colecciones de portafolio y diversificación | L | Valioso para seleccionar grupos, pero requiere datos de trades/equity o importar análisis, más allá de la metadata actual. |

### P0 — Papelera reversible

**Problema:** “quitar” registros puede borrar la referencia organizativa; la vista de huérfanos resuelve archivos ausentes, no una eliminación accidental.  
**Propuesta:** enviar estrategias/proyectos a una papelera lógica con fecha, origen de la eliminación y acción de restaurar. La purga sería explícita y separada. Mantener la regla de que los originales `.sqx` y `.cfx` no se mueven ni eliminan.

**MVP y criterios para planificar:**

- Restaurar un elemento conserva carpetas, colecciones, tags y notas cuando sea posible; registrar el evento en el historial.
- La purga permanente requiere confirmación explícita y expone cuántos registros serán afectados.
- Escaneos posteriores no recrean silenciosamente elementos enviados a papelera; definir una política por ruta/hash.
- Aplicar primero a estrategias y proyectos, o especificar con claridad si un solo modelo de papelera cubre ambos.

**Decisiones abiertas:** retención indefinida o configurable; tratamiento de registros duplicados por contenido; restauración cuando la ruta ya está ocupada por otro archivo.

### P1 — Backup consistente, restauración y verificación

**Problema:** el usuario puede exportar la base, pero Settings no ofrece restauración y el exportador copia el archivo principal mientras SQLite está configurado en WAL.  
**Propuesta:** reemplazar la copia directa por un snapshot consistente (Online Backup API o alternativa SQLite equivalente), y ofrecer restaurar después de validar integridad y versión de esquema. Crear un snapshot de seguridad antes de sustituir la base activa.

**MVP y criterios para planificar:**

- Exportar un backup que incluya una base consistente aunque existan escrituras activas.
- Validar el archivo seleccionado antes de restaurar: apertura, `integrity_check`, esquema reconocido y versión compatible.
- Mantener copia previa, mostrar resumen de lo que se restaurará y fallar sin alterar la base si la validación no pasa.
- Documentar si rutas absolutas siguen siendo válidas en otro equipo; los archivos fuente no forman parte del backup.

SQLite describe el Online Backup API como snapshot de la base en el momento de inicio y también menciona `VACUUM INTO` como alternativa. Véase [SQLite Online Backup API](https://sqlite.org/backup.html).

### P1 — Vistas guardadas

**Problema:** hay filtros combinados, ordenación y vistas lista/tarjetas/tablero, pero el usuario vuelve a configurar el mismo subconjunto de estrategias.  
**Propuesta:** permitir guardar una vista con nombre: filtros, orden, modo y columnas visibles. Ofrecer edición, duplicación, fijar como predeterminada y exportar/importar junto con el esquema de organización.

**MVP y criterios para planificar:**

- Guardar/restaurar combinaciones existentes (estado, instrumento, broker, tag, búsqueda y carpeta/colección) sin duplicar la semántica de tags o colecciones.
- Mostrar claramente cuándo una vista está modificada respecto a su definición guardada.
- Persistir columnas y orden para estrategias; definir por separado qué campos tiene sentido guardar para proyectos.
- Si la biblioteca crece, conectar paginación y conteos al backend SQL, no sólo recortar el DOM.

La inspiración es la combinación de vistas configurables de databank de SQX ([Databanks](https://strategyquant.com/doc/strategyquant/databank/)) y las vistas de tabla/tarjetas/Kanban basadas en propiedades de Obsidian Bases ([Bases](https://obsidian.md/help/bases)).

### P1 — Comparador semántico de versiones `.cfx`

**Problema:** se conservan versiones y se puede restaurar una, pero una secuencia de snapshots no explica de un vistazo qué cambió entre configuraciones.  
**Propuesta:** comparar dos versiones por tarea y sección, resaltando cambios en datos, instrumentos, fechas, bloques, ranking, gestión monetaria, criterios de aceptación y pipeline. Mantener acceso al XML crudo para diagnóstico.

**MVP y criterios para planificar:**

- Seleccionar cualquier par de versiones y mostrar tareas añadidas, quitadas, reordenadas o modificadas.
- Comparar campos parseados cuando estén disponibles; marcar contenido sin interpretar en lugar de ocultarlo.
- Desde cada cambio, abrir el detalle de la tarea y ofrecer restaurar la versión usando el flujo de snapshot de seguridad existente.

La inspiración interna son el versionado/diff de perfiles de SQXTools y la historia/snapshots de `custom-project-sqx`. Evitar mostrar diferencias textuales ruidosas si el orden XML no cambia semántica.

### P2 — Procedencia estrategia–proyecto–ejecución

**Problema:** estrategias y proyectos `.cfx` son módulos útiles por separado, pero el usuario puede perder qué proyecto/tarea generó una estrategia y con qué configuración.  
**Propuesta:** modelar una referencia de procedencia, inicialmente importada desde un manifiesto o reporte: identificador del proyecto, hash/versión del `.cfx`, tarea, fecha/ID de ejecución y archivo de estrategia resultante.

**MVP y criterios para planificar:**

- Mostrar desde el detalle de estrategia sus enlaces de origen y abrir el proyecto/tarea enlazados.
- Detectar referencias rotas cuando un archivo fuente cambie o ya no exista, sin borrar el registro.
- Conservar método manual de enlazado por si el artefacto no tiene un manifiesto disponible.
- Definir un formato estable de manifiesto con SQXTools/custom-project-sqx antes de desarrollar una integración de red.

El BFF y el Web Orchestrator documentan un ciclo de vida con proyectos, jobs y telemetría; aquí se recomienda empezar por importar la relación, no por replicar su cockpit/SSE.

### P2 — Importación de dossiers de evaluación

**Problema:** la biblioteca indexa metadata estructural de estrategia, pero las herramientas vecinas calculan evidencia de rendimiento, robustez y riesgo que no aparece en la ficha actual.  
**Propuesta:** adjuntar y resumir un reporte exportado de SQXTools, MetaTrader Analyzer o un plugin SQX. Mostrar origen, fecha, versión/hash evaluado y un conjunto pequeño de resultados; abrir el reporte completo externamente.

**MVP y criterios para planificar:**

- Elegir un contrato inicial, preferiblemente reporte Markdown/JSON generado por SQXTools con ID/hash del `.sqx` y versión del evaluador.
- Relacionar resultados por hash; si sólo hay coincidencia por nombre/ruta, indicarla como débil y pedir confirmación.
- Presentar campos nulos como “no evaluado”, no como cero ni fallo.
- Conservar el archivo de reporte original como adjunto/referencia y registrar reimportaciones en el historial.
- No calcular Sharpe, Monte Carlo, walk-forward o correlaciones en la app hasta acordar si la autoridad será un motor externo.

Las referencias de dominio incluyen los reportes de cohorte/robustez de [SQXTools](../../SQXTools/README.md), los análisis de trades de [MetaTrader Analyzer](../../MetatraderAnalysis/metatrader-analyzer/README.md), y funciones de análisis dentro de [ResultsPlugins](../../SQXPlugins/README.md). SQX también describe análisis de portafolio y vistas configurables en su documentación de [databanks](https://strategyquant.com/doc/strategyquant/databank/) y [features](https://strategyquant.com/features).

### P2 — Centro de salud de biblioteca y escaneos

**Problema:** escaneo, watcher y vista de huérfanos cubren el ciclo normal, pero falta una pantalla que resuma el estado de fuentes, errores de parsing, cambios de hash y cobertura de metadatos.  
**Propuesta:** panel de salud por carpeta fuente con último escaneo, duración, añadidos/actualizados/omitidos, errores, archivos inaccesibles, huérfanos y campos de metadata faltantes; permitir reintentar errores.

**MVP y criterios para planificar:**

- Registrar un resultado resumido por ejecución de escaneo y conservar historial limitado.
- Distinguir error de acceso, archivo inválido, límite de ZIP, hash cambiado y elemento excluido.
- Acciones de reintento seguras y visibles; ninguna corrección debe mover o borrar archivos fuente.
- Añadir conteo de metadatos por campos para orientar futuras mejoras del parser.

### P3 — Colecciones de portafolio y diversificación

**Problema:** las colecciones actuales agrupan estrategias manualmente, pero no indican si son redundantes o cómo se comporta el conjunto.  
**Propuesta:** ofrecer una vista de portafolio para una colección que consuma métricas/importaciones existentes y muestre exposición por símbolo/timeframe/dirección, solapamiento/correlación cuando el reporte lo contenga y notas de decisión.

**Condición previa:** definir el origen y cobertura de equity/trades. Sin resultados comparables, una vista de exposición por metadata sería sólo un resumen descriptivo y no debe presentarse como evaluación de diversificación.

SQXTools ya documenta correlación, trade clashing y construcción de subportafolios; por eso la dirección recomendada es consumir un artefacto de evaluación, no copiar algoritmos del proyecto al Organizer.

## Secuencia sugerida para la sesión de planificación

1. Acordar política y alcance de la papelera (estrategias, proyectos y rutas restauradas).
2. Resolver seguridad del backup/restauración aprovechando que ya hay exportación y SQLite WAL.
3. Definir qué estado guarda una vista guardada y su serialización/importación.
4. Elegir contrato de reporte/manifiesto antes de implementar procedencia o resultados cuantitativos.
5. Tomar decisión explícita sobre qué propuestas quedan fuera del siguiente ciclo: análisis cuantitativo dentro de la app, sincronización multiusuario y control/alertas de trading.

## Referencias externas

- StrategyQuant, [Databanks: guardar, analizar, exportar y configurar vistas](https://strategyquant.com/doc/strategyquant/databank/).
- StrategyQuant, [Features: robustez, fit-to-portfolio y análisis personalizado](https://strategyquant.com/features).
- SQLite, [Online Backup API y snapshots de bases activas](https://sqlite.org/backup.html).
- Obsidian, [Bases: vistas de tabla, lista, tarjetas y Kanban sobre propiedades locales](https://obsidian.md/help/bases).
- TradingView, [Pine Screener: escaneo de watchlists con indicadores personalizados](https://www.tradingview.com/support/solutions/43000742436-tradingview-pine-screener-key-features-and-requirements/). Referencia secundaria para vistas persistentes sobre un conjunto de instrumentos; no implica que SQX Organizer deba integrar Pine Script.

## Límites de esta investigación

- Los repos vecinos se compararon por sus READMEs y documentación local disponible; no se auditó cada implementación ni se verificó que todas las capacidades documentadas estén habilitadas en producción.
- Las funciones externas se usaron como referencias de interacción/capacidad, no como prueba de que su adopción sea adecuada para esta app.
- El documento no estima esfuerzo en días ni fija contratos API/formatos: eso corresponde a la planificación posterior tras elegir las propuestas.

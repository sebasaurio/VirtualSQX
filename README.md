# SQX Strategy Organizer

Aplicación de escritorio para Windows que **organiza virtualmente** las
estrategias generadas con StrategyQuant X **sin mover ni modificar los
archivos originales**.

```
        SQX
         │
         ▼
   Physical Files
         │
         ▼
┌─────────────────────┐
│   SQX Organizer     │
│                     │
│ 📥 Unorganized      │
│ 📁 Virtual Folders  │
│ ⭐ Collections      │
│ 🏷 Tags             │
│ 📦 Custom Projects  │
│ 🔍 Search           │
└─────────────────────┘
```

La aplicación organiza la información; Windows conserva los archivos.

## Estado del proyecto

MVP en construcción (V0.4). Funcionalidad actual:

- Añadir carpeta fuente (dónde SQX genera las estrategias) y escanearla, con hash SHA-256 y sin duplicar registros; **escanear todas** de una vez; quitar carpetas fuente sin borrar archivos.
- Extracción de metadatos reales del formato SQX (ZIP con `settings.xml` + `lastSettings.xml` + `strategy_Portfolio.xml`): símbolo, timeframe, dirección (Long/Short/Both), **instrumento** y **broker** (resuelto desde `<Brokers>` del `.sqx`), **nombre legible del instrumento**, **motor** (p.ej. "MetaTrader5 (hedged)"), **indicadores de entrada/salida**, **gestión de dinero** (método, lote y SL/PT globales) y **firma de bloques** de lógica (buscable).
- **Historial por estrategia**: registro de tags añadidos/quitados, movimientos de carpeta y colección, cambios de estado, notas y aperturas, con botón de historial en cada tarjeta.
- **Carpetas virtuales** jerárquicas + **drag & drop** de estrategias entre carpetas (los archivos físicos jamás se mueven), y **reordenar** carpetas/colecciones con flechas.
- **Colecciones** (agrupaciones planas tipo Favoritos): crear/renombrar/eliminar, arrastrar estrategias, y quitar de una colección.
- **Tags** por estrategia (creación automática, filtrado por tag, gestión en el sidebar).
- **Abrir archivo y mostrar en el Explorador** desde cada tarjeta (doble clic abre; Ctrl+F enfoca la búsqueda).
- **Workflow de estados**: marcar estrategias como Candidate / Reviewing / Validated / Rejected / Archived, **filtrar por estado** con chips con contadores, y **vista tipo tablero (Kanban)** por estado con drag & drop entre columnas.
- **Filtros combinados**: estado + instrumento + broker + tag + búsqueda, con selectores de instrumento/broker basados en los valores reales de la biblioteca.
- **Panel de detalle lateral**: metadatos completos, estado, tags, notas, archivo y **historial** de una estrategia con un clic.
- **Auto-tags al escanear**: se etiquetan automáticamente por broker e instrumento (p.ej. `#exness`, `#XAUUSD`).
- **Operaciones en lote**: seleccionar varias estrategias y cambiar estado, mover a carpeta o añadir a colección de una vez.
- **Notas por estrategia**: anotar observaciones directamente en cada tarjeta.
- **Estadísticas de biblioteca** (totales y por estado) y **exportar backup** de la base de datos.
- **Exportar a CSV** la vista actual (con carpeta, tags, notas, estado, instrumento y broker).
- **Vigilancia automática**: se re-escanea la carpeta afectada al detectar cambios en los archivos `.sqx` (con debounce), y la biblioteca se refresca sola.
- **Backtests de MetaTrader**: importar reportes HTML del Strategy Tester (MT4/MT5), historial de resultados, tabla comparativa con objetivos por métrica, marcas bueno/malo y veredictos, y evaluación de criterios de aceptación del `.cfx` vinculado.
- **Detección de duplicados**: vista que agrupa estrategias con el mismo contenido (mismo hash SHA-256) y **archiva en bloque** las copias sobrantes.
- Vista **Unorganized**, **Recientes** (las 20 últimas abiertas) y **Huérfanos** (registros cuyo archivo ya no existe, con opción de quitar de la biblioteca) + búsqueda por nombre, símbolo o timeframe, **ordenación** por varios campos y **vista compacta en columnas** (toggle en el header).
- **Exportar/importar el esquema de organización** (carpetas, colecciones y tags) en JSON, idempotente por nombre.
- Base de datos local SQLite en `%APPDATA%\SQXOrganizer\`.

### Proyectos personalizados (.cfx)

Los proyectos del **Builder de StrategyQuant X** (`.cfx`, un ZIP con `config.xml`
y un XML por tarea) se gestionan como un módulo propio, con la misma filosofía
de "solo lectura": los archivos jamás se modifican salvo al restaurar/duplicar.

- **Carpeta fuente de proyectos** (p.ej. `D:\Trading\CustomProjects`): añadir,
  escanear (todas o por carpeta) y **vigilancia automática** con snapshot en el
  historial cuando el archivo cambia en disco.
- **Extracción de configuración por tarea** desde el formato `.cfx`: datos de
  backtest (símbolo · timeframe, rango de fechas, motor, slippage, spread),
  gestión de dinero (método, capital inicial, max drawdown), ranking/fitness,
  **criterios de aceptación** de los cross-checks (p.ej. `ProfitFactor > 1.1`,
  `WFPctOfProfitableRuns > 70`), broker e instrumentos, **firma de bloques** del
  Build (totales/activos/categorías) y configuración de Optimize.
- **Pipeline de tareas** en orden (Build / Retest / Optimize / SaveToFiles /
  ClearDatabanks / GoToTask) con detalle expandible por secciones, badges de
  activas/inactivas y notas del Builder (HTML sanitizado).
- **Historial de versiones**: cada cambio detectado se guarda como versión
  (blob del `.cfx`); permite **restaurar** cualquier versión (con snapshot de
  seguridad previo) y **duplicar** el proyecto junto al original renombrando el
  `name` interno del XML.
- **Favoritos y tags** por proyecto: marcar como favorito (con contador y filtro
  "Favoritos"), añadir/quitar tags, todo persistido y buscable.
- **Vistas tarjeta y lista** (preferencia recordada en `localStorage`), panel de
  detalle con pestañas Resumen / Pipeline / Historial / Notas.
- El **panel izquierdo** está separado en dos secciones: **Estrategias** y
  **Proyectos**.

### Backtests (reportes de MetaTrader)

Sección **Backtests** para importar y comparar los reportes HTML que genera el
**Strategy Tester de MetaTrader 4/5** («Save as Report»).

- **Importación multi-archivo** de reportes `.html`/`.htm` con diálogo nativo,
  deduplicación por hash de contenido y **historial cronológico** de todos los
  reportes importados.
- **Parser tolerante**: extrae los pares etiqueta→valor del HTML con alias en
  inglés y español (MT4 y MT5), normaliza las métricas a claves canónicas y
  resuelve números con separadores mixtos (p.ej. `1 234.56`, `5.432,10`).
- **Vinculación manual** de cada reporte a una estrategia `.sqx` y/o a un
  proyecto `.cfx` de la biblioteca (para enriquecer la comparativa).
- **Tabla comparativa**: filas = métricas (Beneficio neto, Profit Factor,
  Drawdown, Trades, etc.), columnas = reportes seleccionados con casillas,
  resaltando el **mejor valor por fila** y el cumplimiento de **objetivos**
  (`>`, `>=`, `<`, `<=`) editables por métrica. Se puede abrir **en grande**
  (pantalla completa) para verla entera.
- **Referencia SQX sin proyecto**: basta vincular la estrategia; la app lee del
  `.sqx` su fitness (IS/FS/OOS) y sus métricas (blob `SQStats`: RecoveryFactor,
  TotalMFE, drawdowns, úlcera…) y las muestra como referencia junto a los
  reportes de MT.
- **Columna SQX de referencia**: el fitness que SQX reportó para la estrategia
  vinculada (IS/FS/OOS del `settings.xml` del `.sqx`, también visible en su
  ficha) y el **criterio de aceptación del `.cfx` vinculado** por métrica
  (p.ej. `ProfitFactor > 1.1`), con ✓/✗ por celda.
- **Marcar bueno/malo** por métrica (manual, por reporte) y **evaluación
  automática de los criterios de aceptación** del proyecto `.cfx` vinculado
  (p.ej. `ProfitFactor > 1.1`) contra los números del reporte.
- **Veredicto** por reporte (Sin evaluar / Aprobado / Rechazado), notas y tags
  por reporte, y detalle lateral con todo lo extraído del HTML.

Pendiente (roadmap):
- Papelera.

## Stack

- **Tauri 2** (ventana, dialogs, packaging) + **Rust** (dominio, aplicación, infraestructura)
- **React + TypeScript + Vite**, Tailwind CSS, TanStack Query, Zustand
- **SQLite** (rusqlite)

## Arquitectura

Hexagonal (puertos y adaptadores). El dominio no conoce Tauri, React,
SQLite ni Windows.

```
src-tauri/
├── Cargo.toml            # binario Tauri + workspace raíz
└── crates/
    ├── domain/           # entidades, value objects, enums — sin deps externas
    ├── application/      # casos de uso y puertos (traits)
    ├── infrastructure/   # adaptadores: SQLite, filesystem, hashing, parser SQX (.sqx) y CFX (.cfx), formato ZIP
    └── shared/           # tipos de error compartidos
```

## Desarrollo

Requisitos: Node 22+, Rust (MSVC toolchain), [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```sh
npm install
npm run tauri dev        # arranca la app de escritorio
```

Comandos útiles:

```sh
npm test                 # tests de UI (Vitest)
npm run lint             # typecheck TS
npm run version:bump     # incrementa la versión de la app (tauri.conf.json + package.json)
npm run build:app        # bumpea la versión automáticamente y compila el binario Tauri
cd src-tauri && cargo test --workspace
cd src-tauri && cargo clippy --workspace --all-targets
```

## Datos locales

- Base de datos: `%APPDATA%\SQXOrganizer\database.sqlite`
- Logs: `%APPDATA%\SQXOrganizer\logs\app.log`

Los archivos de estrategia del usuario jamás se almacenan en la carpeta de
la aplicación. Para proyectos `.cfx`, el historial de versiones guarda los
bytes del archivo (ya comprimidos) en la base de datos local.
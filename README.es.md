# VirtualSQX — SQX Strategy Organizer

[English](README.md) | **Español**

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Aplicación de escritorio para Windows que **organiza virtualmente** las estrategias generadas con StrategyQuant X **sin mover ni modificar los archivos originales**.

```text
        SQX
         │
         ▼
   Archivos físicos
         │
         ▼
┌─────────────────────┐
│  SQX Strategy Org.  │
│                     │
│ 📥 Sin organizar    │
│ 📁 Carpetas         │
│ ⭐ Colecciones      │
│ 🏷 Tags             │
│ 📦 Proyectos        │
│ 🔍 Búsqueda         │
└─────────────────────┘
```

La aplicación organiza la información; Windows conserva los archivos.

## Estado del proyecto

MVP en construcción (v0.4.2). Funcionalidad actual:

- Añadir carpeta fuente (dónde SQX genera las estrategias) y escanearla, con hash SHA-256 y sin duplicar registros; **escanear todas** de una vez; quitar carpetas fuente sin borrar archivos.
- Extracción de metadatos reales del formato SQX (ZIP con `settings.xml` + `lastSettings.xml` + `strategy_Portfolio.xml`): símbolo, timeframe, dirección (Long/Short/Both), **instrumento** y **broker** (resuelto desde `<Brokers>` del `.sqx`), **nombre legible del instrumento**, **motor** (p. ej. "MetaTrader5 (hedged)"), **indicadores de entrada/salida**, **gestión de dinero** (método, lote y SL/TP globales) y **firma de bloques** de lógica (buscable).
- **Historial por estrategia**: registro de tags añadidos/quitados, movimientos de carpeta y colección, cambios de estado, notas y aperturas, con botón de historial en cada tarjeta.
- **Carpetas virtuales** jerárquicas + **drag & drop** de estrategias entre carpetas (los archivos físicos jamás se mueven), y **reordenar** carpetas/colecciones con flechas.
- **Colecciones** (agrupaciones planas tipo Favoritos): crear/renombrar/eliminar, arrastrar estrategias y quitar de una colección.
- **Tags** por estrategia (creación automática, filtrado por tag, gestión en el sidebar).
- **Abrir archivo y mostrar en el Explorador** desde cada tarjeta (doble clic abre; `Ctrl+F` enfoca la búsqueda).
- **Workflow de estados**: Candidate / Reviewing / Validated / Rejected / Archived, **filtrar por estado** con chips y contadores, y **vista tipo tablero (Kanban)** por estado con drag & drop entre columnas.
- **Filtros combinados**: estado + instrumento + broker + tag + búsqueda, con selectores de instrumento/broker basados en los valores reales de la biblioteca.
- **Panel de detalle lateral**: metadatos completos, estado, tags, notas, archivo e **historial** de una estrategia con un clic.
- **Auto-tags al escanear**: se etiquetan automáticamente por broker e instrumento (p. ej. `#exness`, `#XAUUSD`).
- **Operaciones en lote**: seleccionar varias estrategias y cambiar estado, mover a carpeta o añadir a colección de una vez.
- **Notas por estrategia**: anotar observaciones directamente en cada tarjeta.
- **Estadísticas de biblioteca** (totales y por estado) y **exportar backup** de la base de datos.
- **Exportar a CSV** la vista actual (con carpeta, tags, notas, estado, instrumento y broker).
- **Vigilancia automática**: se re-escanea la carpeta afectada al detectar cambios en los archivos `.sqx` (con debounce) y la biblioteca se refresca sola.
- **Detección de duplicados**: vista que agrupa estrategias con el mismo contenido (mismo hash SHA-256) y **archiva en bloque** las copias sobrantes.
- Vistas **Unorganized**, **Recientes** (las 20 últimas abiertas) y **Huérfanos** (registros cuyo archivo ya no existe, con opción de quitar de la biblioteca) + búsqueda por nombre, símbolo o timeframe, **ordenación** por varios campos y **vista compacta en columnas** (toggle en el header).
- **Exportar/importar el esquema de organización** (carpetas, colecciones y tags) en JSON, idempotente por nombre.
- Base de datos local SQLite en `%APPDATA%\SQXOrganizer\`.

### Proyectos personalizados (.cfx)

Los proyectos del **Builder de StrategyQuant X** (`.cfx`, un ZIP con `config.xml` y un XML por tarea) se gestionan como un módulo propio, con la misma filosofía de "solo lectura": los archivos jamás se modifican salvo al restaurar o duplicar.

- **Carpeta fuente de proyectos** (p. ej. `D:\Trading\CustomProjects`): añadir, escanear (todas o por carpeta) y **vigilancia automática** con snapshot en el historial cuando el archivo cambia en disco.
- **Extracción de configuración por tarea** desde el formato `.cfx`: datos de backtest (símbolo · timeframe, rango de fechas, motor, slippage, spread), gestión de dinero (método, capital inicial, max drawdown), ranking/fitness, **criterios de aceptación** de los cross-checks (p. ej. `ProfitFactor > 1.1`, `WFPctOfProfitableRuns > 70`), broker e instrumentos, **firma de bloques** del Build (totales/activos/categorías) y configuración de Optimize.
- **Pipeline de tareas** en orden (Build / Retest / Optimize / SaveToFiles / ClearDatabanks / GoToTask) con detalle expandible por secciones, badges de activas/inactivas y notas del Builder (HTML sanitizado).
- **Historial de versiones**: cada cambio detectado se guarda como versión (blob del `.cfx`); permite **restaurar** cualquier versión (con snapshot de seguridad previo) y **duplicar** el proyecto junto al original renombrando el `name` interno del XML.
- **Favoritos y tags** por proyecto: marcar como favorito (con contador y filtro "Favoritos"), añadir/quitar tags, todo persistido y buscable.
- **Vistas tarjeta y lista** (preferencia recordada en `localStorage`), panel de detalle con pestañas Resumen / Pipeline / Historial / Notas.
- El **panel izquierdo** está separado en dos secciones: **Estrategias** y **Proyectos**.

### Repositorio compartido de SQXTools

VirtualSQX consulta el catálogo que SQXTools sirve desde Supabase y descarga desde su Vault (R2) proyectos `.cfx` y estrategias `.sqx`. La conexión se configura en **Ajustes → Repositorio compartido SQXTools** con la URL del Hub y un token API de solo lectura. VirtualSQX no publica archivos ni modifica el repositorio compartido. El token permanece en memoria durante la sesión; también se puede inyectar al iniciar con `SQXTOOLS_HUB_TOKEN`. No se deben usar claves de Supabase ni credenciales R2 en la aplicación de escritorio.

Al importar, VirtualSQX descarga el artefacto mediante un endpoint `GET` del Hub, valida su SHA-256 antes de guardarlo en `%APPDATA%\SQXOrganizer\shared-repository` y lo indexa en la biblioteca local.

Roadmap:
- Papelera.

## Stack

- **Tauri 2** (ventana, dialogs, packaging) + **Rust** (dominio, aplicación, infraestructura)
- **React + TypeScript + Vite**, Tailwind CSS, TanStack Query, Zustand
- **SQLite** (rusqlite)

## Arquitectura

Hexagonal (puertos y adaptadores). El dominio no conoce Tauri, React, SQLite ni Windows.

```text
src-tauri/
├── Cargo.toml            # binario Tauri + workspace raíz
└── crates/
    ├── domain/           # entidades, value objects, enums — sin deps externas
    ├── application/      # casos de uso y puertos (traits)
    ├── infrastructure/   # adaptadores: SQLite, filesystem, hashing, parsers SQX (.sqx) y CFX (.cfx), ZIP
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
npm run version:bump     # incrementa la versión (tauri.conf.json + package.json)
npm run build:app        # bumpea la versión y compila el binario Tauri
cd src-tauri && cargo test --workspace
cd src-tauri && cargo clippy --workspace --all-targets
```

## Datos locales

- Base de datos: `%APPDATA%\SQXOrganizer\database.sqlite`
- Logs: `%APPDATA%\SQXOrganizer\logs\app.log`

Los archivos de estrategia del usuario jamás se almacenan en la carpeta de la aplicación. Para proyectos `.cfx`, el historial de versiones guarda los bytes del archivo (ya comprimidos) en la base de datos local.

## Licencia

[MIT](LICENSE)

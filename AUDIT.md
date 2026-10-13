# Auditoría técnica y mejoras

**Alcance:** revisión estática de React/Tailwind y Rust/Tauri. Se aplicaron las correcciones de accesibilidad, filtros, carga diferida, errores y límites ZIP descritas abajo. No se pudo compilar este entorno: faltan las herramientas instaladas `tsc` y `cargo`; tampoco se inspeccionó la interfaz en ejecución.

## Estado tras las correcciones

| Dimensión | Nota | Estado |
|---|---:|---|
| Accesibilidad | 3/4 | Acciones primarias con semántica de botón y nombre; foco visible y arrastre de estrategias con teclado. |
| Rendimiento | 2/4 | Filtros de faceta en SQLite, proyectos bajo demanda y 100 elementos renderizados por página; el backend aún devuelve la lista completa. |
| Adaptación | 3/4 | Shell y paneles reducen ancho en ventanas comprimidas; grids responden a breakpoints. |
| Theming | 3/4 | Foco, selección y scroll usan los tokens de la interfaz; se mantiene la paleta existente. |
| Integridad de implementación | 3/4 | Errores visibles, límites al XML descomprimido y parsing XML estructural de `config.xml`; quedan expresiones regulares para varios campos. |
| **Total** | **14/20** | **Mejorado; quedan límites identificados abajo.** |

## Correcciones aplicadas

- **Teclado y semántica:** selección de carpetas y colecciones usa botones; títulos de proyectos abren el detalle con teclado; botones de favoritos, vistas y acciones tienen nombres accesibles y estado anunciado. El arrastre de estrategias acepta teclado además de puntero.
- **Ventanas estrechas:** sidebar y paneles de detalle se contraen en tamaños intermedios; tarjetas y listas mantienen el diseño adaptable.
- **Errores de operaciones:** los errores de mutaciones se notifican globalmente. Las acciones directas de organización, archivos y watcher usan el mismo aviso, que ofrece contexto y permite cerrarse.
- **Escaneo:** los errores de recorrido de filesystem ya no se ignoran ni se presentan como escaneo completo.
- **ZIP:** los parsers limitan el tamaño descomprimido por entrada y acumulado, y omiten entradas no XML que no se usan. Los fallos de lectura de tareas se muestran en el panel del proyecto.
- **XML de proyecto:** `config.xml` ahora se procesa con `quick-xml`, acepta variaciones en el orden de atributos y decodifica entidades; se agregaron casos unitarios para esos formatos y para XML mal formado.
- **Facetas en SQL:** filtros de instrumento y broker se aplican en SQLite, respetando mayúsculas/minúsculas.
- **Listas grandes:** la consulta de proyectos se activa al abrir esa vista; sus contadores se obtienen mediante `COUNT` en SQLite. Estrategias y proyectos muestran páginas de hasta 100 elementos para limitar el DOM.
- **Exportación y controles:** CSV protege celdas interpretables como fórmulas; el texto vuelve a ser seleccionable; foco y selección respetan el tema; la animación de carga se reduce cuando el sistema solicita movimiento reducido.
- **Ciclo de vida:** el desmontaje limpia listeners Tauri incluso si la suscripción asíncrona todavía no ha terminado.

## Riesgos pendientes

### P2 — La paginación no limita la carga del backend

La paginación actual limita las filas montadas en React, pero `list_strategies` y `list_custom_projects` aún serializan la lista completa. Los filtros SQL evitan cargar filas descartadas por instrumento y broker; para bibliotecas muy grandes, queda pendiente añadir `LIMIT`/cursor a los comandos y conservar el conjunto completo solo para exportar cuando haga falta.

### P2 — Parsing estructural XML parcial

El `config.xml` de proyectos ya usa un parser XML. La extracción de configuración de tareas CFX y varios campos de estrategia SQX aún depende de expresiones regulares, por lo que XML válido con variantes estructurales puede perder campos. Conviene migrar esos campos gradualmente y ampliar fixtures de versiones de SQX.

## Verificación

- El detector mecánico de interfaz no reportó hallazgos en los archivos revisados.
- No fue posible ejecutar `npm run typecheck` ni `cargo check --workspace` en este entorno porque faltan `tsc` y `cargo`.
- El repo tiene pruebas unitarias y de componentes; no se ejecutaron en esta pasada.

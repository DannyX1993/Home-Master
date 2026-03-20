## Context

El proyecto HomeMaster será un Sistema Operativo Domótico basado en Rust, ECS, WASM y Tokio. Para soportar el desarrollo escalable de las futuras fases (motor ECS, anfitrión WASM, etc.), se requiere una base sólida y modular desde el día cero. Esto implica configurar un Cargo Workspace y dotar al sistema base de observabilidad asíncrona mediante la librería `tracing`, dado que el uso intensivo de concurrencia requerirá herramientas precisas para la depuración de tareas.

## Goals / Non-Goals

**Goals:**
- Establecer un Cargo Workspace con al menos un módulo ejecutable (`core_bin`).
- Configurar `tracing` para emitir logs estructurados legibles en consola.
- Proveer un "Hola Mundo" asíncrono que demuestre que Tokio y Tracing funcionan juntos.

**Non-Goals:**
- Implementar el ECS (se hará en fases posteriores).
- Implementar la carga de WASM (se hará en fases posteriores).
- Enviar logs a un sistema externo (e ej. Jaeger, Elastic). Por ahora solo consola.

## Decisions

**Workspace Modular:**
- Se usará un Cargo Workspace virtual (sin código en la raíz).
- Se creará un módulo `core_bin` que servirá como el binario principal.
- *Razón:* Aislar el core_bin permite que en el futuro los motores (ECS, WASM) sean librerías independientes (`ecs_engine`, `wasm_host`) facilitando el testeo y la reutilización.

**Observabilidad (Tracing):**
- Se utilizarán las crates `tracing` y `tracing-subscriber`.
- Se configurará `EnvFilter` para controlar el nivel de log mediante la variable de entorno `RUST_LOG`.
- Se usará un `fmt::layer()` para la salida estándar legible.
- *Razón:* `tracing` es el estándar de facto en el ecosistema Tokio para entender el contexto (spans) de las tareas asíncronas, muy superior a un simple `log`.

## Risks / Trade-offs

- **Complejidad Inicial:** Configurar workspaces y tracing desde el día uno añade un poco de fricción antes de escribir código de dominio.
  - *Mitigación:* Se compensará con una depuración mucho más ágil cuando se introduzca el ECS asíncrono.

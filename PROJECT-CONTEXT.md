# NextGen Smart Home Core

**Arquitectura:** Rust, WASM Component Model (Wasmtime), ECS (hecs/bevy_ecs), SurrealDB (Grafo), Tokio (Async).**Metodología:** Desarrollo guiado por especificaciones (OpenSpec) asistido por IA.

## 🌟 Visión General y Resumen Ejecutivo

Este documento define la hoja de ruta arquitectónica para construir un **Sistema Operativo Domótico de Nueva Generación** basado en una arquitectura de **Micro-Linux Appliance**. El objetivo es superar las limitaciones de los hubs tradicionales mediante un cambio de paradigma:

- **Rendimiento y Concurrencia:** Motor **ECS (Entity Component System)** en Rust para evaluar miles de estados en microsegundos sin bloqueos (Lock-Free).
- **Aislamiento y Seguridad:** Plugins en **WebAssembly (WASM/WASI)** aislados criptográficamente y red controlada mediante **eBPF** (Zero-Trust).
- **I/O de Baja Latencia:** Uso de **io_uring** para una comunicación con el hardware y red sin copias innecesarias en el kernel.
- **Inteligencia Espacial:** Grafo 3D y motor **Neuro-Simbólico** para una gestión del hogar basada en metas (Homeostasis), no en simples reglas.

### 🎯 La Estrategia MVP: Del Binario al "Applice Mode"

Para garantizar la viabilidad y la potencia técnica, el proyecto seguirá una evolución lógica:

1. **Fase MVP (Binario sobre OS):** El Core se construye como un binario de Rust de alto rendimiento que corre sobre distribuciones Linux estándar. Esto permite validar el motor ECS, WASM y el Grafo de datos rápidamente.
2. **Fase Appliance (Micro-Linux PID 1):** El binario evoluciona para ejecutarse como el proceso inicial (**PID 1**) de un Kernel de Linux ultra-optimizado y "pelado" (distribución tipo Buildroot/Yocto). El binario de Rust asume las responsabilidades de init y gestiona directamente los recursos del sistema (red, almacenamiento, procesos) mediante eBPF e io_uring.
    📝 Metodología para el Agente IA (OpenSpec Framework)

---

Para cada una de las siguientes fases, el flujo de trabajo con el Agente IA será:

1. **Definir el Dominio (Domain):** Qué entidades y conceptos existen en esta fase.
2. **Definir el Estado (State):** Estructuras de datos puras (structs en Rust).
3. **Definir Transiciones (Transitions):** Sistemas ECS o funciones asíncronas que mutan el estado.
4. **Definir Interfaces (Interfaces):** APIs públicas, canales de Tokio o contratos WIT.

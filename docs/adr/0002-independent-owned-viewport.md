---
status: accepted
---

# Keep the user viewport independent of physics and sensor cameras

GPUI owns the interaction and presentation of a separately controlled visualization camera, rendered by a native worker from the simulator's authoritative resolved scene and live transforms. Sensor generation stays with the simulator; moving the user camera cannot alter sensor poses or data, and viewport frame dropping cannot alter the sensor/recording transport.

The accepted [runtime contract](../product/runtime-architecture.md) starts with bounded shared-memory frame transport and an owned image copy into GPUI, retaining a possible Metal-sharing optimization behind the same ownership contract. This accepts scene synchronization and transfer costs to provide an application-owned interface without embedding the simulator desktop; the [release gates](../product/release-gates.md) require generic scene consistency, cleanup and actual presentation performance.

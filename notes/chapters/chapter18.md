# Chapter 18: noise on the GPU (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- `GpuBackend` and `NoiseGenerationTask` are public, because the ore and cave phases request their noise with them; `Mode`
  and all fields are private (retroactive, task `standalone-plugins`). They share a file with `GpuPlugin`, because its
  systems need all fields of the backend.

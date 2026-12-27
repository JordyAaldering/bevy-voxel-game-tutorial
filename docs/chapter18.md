# Shader programming

In chapter 9 I said noise is a perfect candidate for the GPU, and with ores and caves we now sample a lot of 3D noise.
For every chunk, each ore samples a Voronoi value for all $65536$ voxels, and the caves sample OpenSimplex2S noise for all of them again.
Every one of those samples is independent of all the others, which is exactly the kind of work a GPU is made for.

In this chapter, we'll write a _compute shader_ that generates a chunk's worth of 3D noise on the GPU, and send the results back to the CPU.
The ore and cave rules themselves stay on the CPU: the GPU only produces the noise values.
Height and biome sampling also stay on the CPU, since those are 2D and much cheaper.

Fair warning: this is the most low-level chapter so far.
Bevy's rendering is built on [wgpu](https://wgpu.rs), and for this chapter we'll use it more or less directly.
If you've never written a shader, the [WGSL tour](https://google.github.io/tour-of-wgsl/) is a good introduction, and [Learn Wgpu](https://sotrh.github.io/learn-wgpu/) explains how the CPU side works.

## WGSL and WESL

Shaders for wgpu are written in [WGSL](https://www.w3.org/TR/WGSL/), the WebGPU shading language.
Bevy also supports [WESL](https://wesl-lang.dev), which extends WGSL with modules and imports; Bevy compiles it to WGSL for us.

The shader consists of three parts:

- A Voronoi sampler, a direct translation of our Rust function.
- An OpenSimplex2S sampler, likewise.
- An entry point, `noise_batch`, which computes one voxel per _invocation_.

A compute shader runs in _workgroups_, groups of invocations that run together; I use workgroups of $64$.
Every invocation gets its own `global_invocation_id`, which we use as the voxel's index.
From the index we compute the voxel's position, in the same order as our voxel array: `x + CHUNK_WIDTH * (y + CHUNK_HEIGHT * z)`.
Then we sum the octaves exactly like `NoiseSettings::sample3`, and write the result into an output array.
Dispatch enough workgroups to cover the chunk: the number of voxels divided by $64$, rounded up, and let invocations beyond the last voxel return immediately.

The shader has two storage buffers: one with the parameters (chunk origin, chunk size, seed, and the noise settings), and one for the results.
An array in WGSL has a single element type, so I pass all parameters as `u32` words, and use `bitcast` in the shader to turn them back into floats and signed integers.
The gradient table of OpenSimplex2S goes into the same parameter buffer.

### Matching the CPU

The GPU and CPU should give the same world, so the shader must use the same seeds, hash constants, and gradients as the Rust code.
WGSL's `u32` arithmetic wraps around on overflow, just like the `wrapping_*` operations we used, which makes the hashes easy to port.

Even then, the results are close, but not guaranteed to be bit-identical.
GPUs are allowed to compute some floating-point operations slightly differently.
For voxels right at a cave's threshold, that can make the difference between stone and air.
I accept that, but it means that switching between CPU and GPU can change a few voxels at the edges of caves and ores.

> I keep a test that compares the GPU and CPU output for a few chunks, and checks that they're within a small tolerance.
> It catches most mistakes in the translation, which are otherwise very hard to spot in the world.

## Compiling the pipeline

Before we can run a shader, it has to be compiled into a _pipeline_.
Bevy has a `PipelineCache` for this, which compiles pipelines in the background, but it lives in the render world, not the main world.

1. At startup, in the main world, add the shader to `Assets<Shader>` with `Shader::from_wesl`.
   I embed the three files with `include_str!`, so the game doesn't need to find them at runtime.
2. In a system in the render app's `Render` schedule, queue a compute pipeline with `queue_compute_pipeline`, with a bind group layout for the two buffers.
3. Every frame, check the pipeline's state, until it's either ready or failed.

The main world and the render world can't access each other's resources, so I share the result through an `Arc<Mutex<...>>` that's inserted as a resource in both.
The main world picks up the pipeline once it's ready.

## Running a batch

For each request:

1. Create a buffer with the parameters, an output buffer, and a _readback_ buffer.
   The GPU can't give us the output buffer directly; we copy it into a buffer that the CPU is allowed to map.
2. Create a bind group with the two buffers, record a compute pass that dispatches the workgroups, and record a copy from the output buffer to the readback buffer.
3. Submit the commands to the queue.
4. Call `map_async` on the readback buffer.
   Its callback fires once the GPU is done and the data is available.

Bevy's `RenderDevice` and `RenderQueue` give us the underlying wgpu device and queue, so we don't need to create our own.
A system in `Update` checks the outstanding jobs every frame, without blocking.
When a job's buffer is mapped, read the floats from it, unmap it, and send them to whoever asked.

I limit the number of batches in flight to four, and queue the rest.
Otherwise a burst of new chunks would allocate hundreds of buffers at once.

## Fitting it into the phases

The generation tasks shouldn't care whether the noise comes from the CPU or the GPU.
So a `GpuBackend` resource has an `area3` function, just like `NoiseSettings`, but instead of a `Vec<f32>` it returns a `NoiseGenerationTask`.
That's essentially the receiving end of a channel (I use [async-channel](https://crates.io/crates/async-channel)), with an async `result` function.
On the CPU, the backend simply spawns a task that computes `area3` and sends the result.
On the GPU, it queues a request, and the poll system sends the result once it's read back.

> The wgpu types are nested so deeply that nightly Rust warns about the recursion limit here.
> If you see that warning, add `#![recursion_limit = "256"]` at the top of your `main.rs`.

The ore and cave phases now request their noise from the backend when they start, and the phase's task awaits all noise results before applying the ore or cave rules.
If the chunk is unloaded, its task is dropped, which drops the receivers.
The backend notices that nobody is listening any more, and skips the request, or throws away the result.

## Choosing a backend

Not every computer has a GPU that can do this, so the `GpuPlugin` has a mode:

- `Auto` (the default) uses the GPU if possible.
  On a software adapter, which emulates a GPU on the CPU, there's no point, so it uses the CPU instead.
  If compiling the pipeline or reading back a result fails, it logs the error, and runs all queued work on the CPU from then on.
- `Cpu` always uses the CPU.
- `Gpu` requires the GPU, and panics instead of falling back.
  That's useful to make sure you're actually testing the GPU path.

At startup, also check the device's limits: we need workgroups of at least $64$ invocations, two storage buffers, and buffers large enough for a whole chunk.

Is it faster?
Measure it on your machine, with the telemetry dashboard or a profiler: for small amounts of work, the overhead of copying data to and from the GPU can be larger than the work itself.

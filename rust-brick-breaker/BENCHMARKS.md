# Runtime performance benchmarks

This document records CPU-side performance data for the native 2D runtime. Box2D tables are **historical measurements captured before the 2026-11-14 migration to Jolt Physics**; they must not be interpreted as Jolt measurements. Criterion numbers are microbenchmark results, not whole-game FPS claims.

## OGM-100 — Ogma vs QuickJS-NG

The active scripting comparison uses the pinned `assets/game.js` bytes for both backends. QuickJS-NG remains the reference implementation; Ogma parses/compiles the source to verified OGMB and executes it through an owned Runtime/Context. The comparison separates startup/compile work from steady-state hooks and host calls.

| Criterion group | Benchmark | Workload |
|---|---|---|
| `scripting_quickjs` | `context_create_and_evaluate` | Create QuickJS runtime/context and evaluate a small lifecycle script |
| `scripting_quickjs` | `noop_hook_update` | Invoke a cached no-op update hook |
| `scripting_ogma` | `context_create_compile_load_and_evaluate` | Create Runtime/Context, parse, compile+verify OGMB, load and evaluate a small lifecycle script |
| `scripting_ogma` | `noop_hook_update` | Invoke a cached no-op update hook |
| `ogma_compile` | `brick_breaker_parse_compile_verify` | Parse and compile the exact pinned Brick Breaker JavaScript to verified OGMB |
| `host_api_quickjs` / `host_api_ogma` | `batch_read_positions/{16,64,256}` | Read 16/64/256 entity positions through the same `engine.entities.readPositions` API into reusable ordinary JS Arrays; sum all components and query input/time |
| `gameplay_quickjs` / `gameplay_ogma` | `brick_breaker_steady_update` | Execute the same pinned Brick Breaker `game.js` update with equivalent pre-populated host position maps |

The host API comparison deliberately uses ordinary Arrays so the exact same source is accepted by both backends. QuickJS additionally retains its existing `Float32Array` path; that typed-array support is not currently an Ogma compatibility claim. The benchmark primes the gameplay update once before timing and drains host commands per iteration. It measures script execution plus the adapter boundary, not Jolt stepping, Flecs synchronization, rendering or presentation.

The Ogma startup number includes its parse/compile/verify/load pipeline. It is therefore not a like-for-like comparison with QuickJS source evaluation alone; use the separate `ogma_compile` group to inspect compile cost, and compare steady-state hook / host / gameplay groups for runtime execution. Do not subtract one benchmark from another or describe their difference as a pure interpreter overhead without further phase-isolated measurements.

## Reproduction

Run from `rust-brick-breaker/` on the same machine, using the same power profile and without competing CPU-heavy workloads:

    cargo bench --offline --bench runtime --locked -- --noplot

Before timing, build the benchmark binary without running measurements:

    cargo bench --offline --bench runtime --locked --no-run

For OGM-100 collect three independent named rounds without changing source, toolchain, power profile or background load:

    cargo bench --offline --bench runtime --locked -- --save-baseline ogm100-round-1 --noplot
    cargo bench --offline --bench runtime --locked -- --save-baseline ogm100-round-2 --noplot
    cargo bench --offline --bench runtime --locked -- --save-baseline ogm100-round-3 --noplot

Run a focused subset using a Criterion filter when diagnosing one phase, but use the same filter for all rounds. Preserve `target/criterion/` until raw outputs have been copied into the experiment record. The baseline directories and raw samples are build artifacts and are not committed. Record the exact command, commit IDs, source hashes, `rustc -Vv`, `cargo -V`, OS/build, CPU, power mode, Criterion settings and any competing load alongside every result set.

For comparisons between two implementations, use distinct named baselines and Criterion's confidence intervals; do not overwrite the historical QuickJS or Box2D baselines. Report per-operation latency distributions (p50/p95/p99 where raw samples support them) and Criterion's estimate/95% confidence interval. If a percentile cannot be reconstructed from the retained raw samples, mark it unavailable instead of estimating it from the mean. Three rounds are independent repetitions, not three sets of Criterion iterations pooled into one artificial sample.

## Measurement environment

| Item | Value |
|---|---|
| OS | Windows 11 IoT Enterprise LTSC, build 26100 |
| CPU | AMD Ryzen 5 5600H, 6 cores / 12 logical processors |
| Rust target | x86_64-pc-windows-msvc |
| Rust compiler | rustc 1.99.1 |
| Benchmark framework | Criterion 0.8.2 |
| Workload | Native CPU microbenchmarks; no GPU frame capture |

### OGM-100 measurement environment

This environment was recorded for the 2026-12-03 Ogma/QuickJS-NG experiment; the older environment table above belongs to the historical benchmark runs.

| Item | OGM-100 value |
|---|---|
| OS | Windows 11 IoT Enterprise LTSC, build 26100 |
| CPU | AMD Ryzen 5 5600H with Radeon Graphics, 6 cores / 12 logical processors |
| Installed RAM | 59.9 GiB |
| Rust target | x86_64-pc-windows-msvc |
| Rust compiler | rustc 1.100.0 (0ef1bc386, 2026-11-09) |
| Cargo | cargo 1.100.0 (3acc79c0c, 2026-11-05) |
| Benchmark framework | Criterion 0.8.2 |
| Profile / settings | Optimized, 1 s warm-up, 2 s measurement target, 30 samples |
| GPU | Not used by these benchmarks |

Pinned consumer baseline: `cge-experiments` commit `91dfa48300f6ba3f0bc4f2a9db9b7ac298dc508c`. The tested inputs are unchanged: `scripts/game.ts` SHA-1 `404916d5416077528920d9dbbf5a4769f5c8a502` and generated `assets/game.js` SHA-1 `4fddc001d9ff946280309d72e38c0c72a0f57f31`. Both runtime backends consume the same JavaScript bytes in the gameplay benchmark.

### OGM-100 results — three independent rounds

Criterion's estimate column is the arithmetic mean of the three round-specific point estimates. The CI column is the outer range spanning the lower and upper bounds of the three separate 95% confidence intervals; it is **not** a pooled confidence interval. p50/p95/p99 are calculated from 90 normalized Criterion sample means (30 per round, elapsed sample time divided by that sample's iteration count). They describe the distribution of batch-mean observations, not individual invocation traces.

| Workload | Criterion mean / outer 95% CI | p50 / p95 / p99 of normalized sample means |
|---|---:|---:|
| QuickJS context create + evaluate | 188.736 µs (162.976–219.269) | 183.752 / 221.588 / 298.961 µs |
| Ogma context create + parse/compile/load/evaluate | 8,674.626 µs (8,060.324–9,738.869) | 8,464.714 / 11,126.171 / 13,173.186 µs |
| Ogma Brick Breaker parse + compile + verify | 77,303.828 µs (63,767.494–104,040.623) | 69,352.800 / 117,453.600 / 160,462.100 µs |
| QuickJS no-op lifecycle update | 0.154 µs (0.145–0.172) | 0.150 / 0.181 / 0.214 µs |
| Ogma no-op lifecycle update | 158.944 µs (149.312–172.770) | 151.944 / 200.850 / 259.705 µs |
| QuickJS host batch, 16 positions | 8.426 µs (7.701–10.253) | 8.132 / 10.474 / 18.409 µs |
| Ogma host batch, 16 positions | 7,245.997 µs (6,612.305–7,878.595) | 7,205.520 / 8,450.036 / 8,922.225 µs |
| QuickJS host batch, 64 positions | 24.279 µs (21.937–27.091) | 23.557 / 31.289 / 40.539 µs |
| Ogma host batch, 64 positions | 22,064.409 µs (20,702.696–23,526.643) | 21,833.250 / 24,462.300 / 28,515.200 µs |
| QuickJS host batch, 256 positions | 83.820 µs (69.972–107.045) | 78.232 / 117.489 / 143.499 µs |
| Ogma host batch, 256 positions | 84,247.304 µs (77,873.493–91,155.574) | 82,613.100 / 98,199.600 / 105,756.700 µs |
| QuickJS Brick Breaker steady update | 0.941 µs (0.854–1.057) | 0.909 / 1.168 / 1.392 µs |
| Ogma Brick Breaker steady update | 645.291 µs (589.126–713.670) | 637.066 / 767.211 / 878.778 µs |

The measured Brick Breaker update on Ogma is approximately **686×** the QuickJS point estimate, but its absolute mean is 0.645 ms and its normalized p99 is 0.879 ms. Against a 16.667 ms 60 Hz frame interval, that is approximately 3.9% of the nominal frame budget at the mean and 5.3% at p99. This benchmark includes the JS update and script-to-host adapter calls; it excludes Jolt stepping, Flecs synchronization, GPU work, event polling and presentation, so it is not a full-frame budget result.

The generic batch host API is a separate stress workload, not the exact call mix used by Brick Breaker. Ogma's managed-array batch path scales poorly in this implementation (about 7.2 ms at 16 positions and 84.2 ms at 256), while QuickJS handles the same JS Array source in microseconds. Treat this as a significant host/Heap API limitation for larger data-oriented consumers. The actual sample game uses scalar entity position calls rather than this batch API, which is why the steady gameplay measurement is substantially lower.

The startup numbers are intentionally not a pure interpreter comparison: Ogma includes parse, compile, verify and OGMB load, while QuickJS evaluates source. The separate Ogma compile benchmark isolates the compiler phase. Likewise, the no-op hook difference includes the current cross-runtime lifecycle dispatch and execution APIs.

All three named baseline directories and their `sample.json`/ `estimates.json` files were retained under `target/criterion/` for this experiment. They are build artifacts and are not committed. Gnuplot was unavailable; Criterion used its Plotters backend.

Results are machine-specific. Comparisons are meaningful only when the same binary target, workload, hardware, power mode and background-load conditions are used.

## What is measured

| Group | Benchmark | Workload |
|---|---|---|
| `scripting_quickjs` | context_create_and_evaluate | Create QuickJS runtime/context and evaluate lifecycle source |
| `scripting_ogma` | context_create_compile_load_and_evaluate | Create Ogma Runtime/Context, parse, compile/verify OGMB, load and evaluate lifecycle source |
| `scripting_quickjs` / `scripting_ogma` | noop_hook_update | Invoke the cached update lifecycle hook |
| `ogma_compile` | brick_breaker_parse_compile_verify | Parse and compile the pinned Brick Breaker JavaScript to verified OGMB |
| `host_api_quickjs` / `host_api_ogma` | batch_read_positions/{16,64,256} | Read entity transforms into reusable JS Arrays and execute the same input/time workload |
| `gameplay_quickjs` / `gameplay_ogma` | brick_breaker_steady_update | Execute the same pinned Brick Breaker `game.js` update with equivalent frame state |
| Jolt Physics (current) | jolt/fixed_step/{40,256,1024} | Step a world containing active moving dynamic bodies |
| Jolt Physics (current) | jolt/positions_snapshot/{40,256,1024} | Copy cached transforms into a reusable positions map |
| Jolt Physics (current) | jolt/positions_cache_borrow/{40,256,1024} | Borrow the current transform cache without traversing it |
| Jolt Physics + Flecs (current) | jolt_frame_sync/step_and_sync | Step physics and synchronize only changed transforms in sparse and dense scenes |
| Flecs | draw_rectangles_snapshot/{40,256,1024} | Extract rectangle render data into a reusable vector |

The OGM-100 host benchmark pre-allocates the JS entity ID and output arrays; those script-side allocations are not charged to each measured frame. Frame-state Rust buffers are handed to either backend by swapping ownership and are restored after the synchronous update. The exact same source text is used for QuickJS and Ogma. The OGM-100 gameplay benchmark primes the script once and times steady-state updates; it does not include physics stepping, Flecs sync, rendering or presentation. The Jolt and Flecs benchmarks likewise reuse output buffers. The historical Box2D results below describe active-body workloads and are not empty-world measurements.

## Historical results — Box2D backend (before Jolt migration)

The following results and interpretation describe the former Box2D 3 backend only. Source references to Box2D body-move events, Box2D contact processing and the old adaptive synchronization path are retained as an engineering record; that backend is no longer part of the active Cargo dependency graph. The current Jolt adapter has separate measurements appended below.

Times below are representative Criterion point estimates in microseconds per operation. The change column is Criterion's relative comparison estimate with its 95% confidence interval and significance assessment. It is not calculated by dividing the rounded times in the first two columns, because Criterion compares the sampled distributions.

| Subsystem / case | Before | After | Criterion change |
|---|---:|---:|---:|
| QuickJS context creation + source evaluation | 178.61 µs | 172.46 µs | −2.12% (95% CI −6.10% to +2.01%, p = 0.33; no change detected) |
| Empty cached update hook | 4.319 µs | 0.155 µs | **−96.48%** (95% CI −96.61% to −96.36%) |
| Host API, 16 transforms | 17.03 µs | 10.81 µs | **−42.04%** (95% CI −50.78% to −34.42%) |
| Host API, 64 transforms | 39.41 µs | 27.65 µs | **−32.36%** (95% CI −37.01% to −27.69%) |
| Host API, 256 transforms | 122.82 µs | 100.72 µs | **−22.50%** (95% CI −28.90% to −16.42%) |
| Brick Breaker TypeScript update | 6.338 µs | 0.756 µs | **−87.38%** (95% CI −88.30% to −86.47%) |
| Box2D fixed step, 40 bodies | 5.635 µs | 5.198 µs | **−10.20%** (95% CI −15.40% to −4.82%) |
| Box2D fixed step, 256 bodies | 24.37 µs | 22.36 µs | **−10.81%** (95% CI −15.97% to −5.55%) |
| Box2D fixed step, 1024 bodies | 94.85 µs | 89.81 µs | **−7.06%** (95% CI −10.62% to −3.46%; isolated repeat) |
| Box2D positions, 40 bodies | 3.413 µs | 3.049 µs | **−7.44%** (95% CI −11.31% to −3.48%) |
| Box2D positions, 256 bodies | 21.28 µs | 22.84 µs | +4.26% (95% CI −2.21% to +13.83%, p = 0.33; no change detected) |
| Box2D positions, 1024 bodies | 90.31 µs | 86.83 µs | −5.28% (Criterion classified this result as within its noise threshold) |
| Flecs rectangles, 40 entities | 1.012 µs | 0.927 µs | **−12.42%** (95% CI −16.57% to −8.13%) |
| Flecs rectangles, 256 entities | 1.477 µs | 1.134 µs | **−25.42%** (95% CI −32.47% to −18.16%) |
| Flecs rectangles, 1024 entities | 2.919 µs | 2.036 µs | **−25.51%** (95% CI −31.15% to −20.43%) |

Bold reductions were statistically significant at the 0.05 level in the Criterion comparison. The 1024-body Box2D step showed high variance in one full-suite run (118 µs); an isolated repeat returned 89.8 µs and showed a significant reduction versus baseline. Treat that large-scene result as more sensitive to host load than the other cases and repeat it on an otherwise idle system before using it as a strict regression gate.

## Interpretation

### Confirmed improvements

- **QuickJS hook invocation:** caching the game object and lifecycle functions as persistent QuickJS values removes source-string formatting and eval() from every lifecycle invocation. The empty update microbenchmark fell by about 96%.
- **Actual sample gameplay update:** Brick Breaker update fell by about 87%. This is the most relevant result for the current game workload.
- **Host boundary:** update_frame() temporarily swaps Rust frame buffers into host state instead of cloning the input sets, positions map and collision vector. The script reads many transforms with one readPositions(ids, Float32Array) call and one host-state lock. The measured synthetic workload improved by 22–42%.
- **Flecs extraction:** reusing output vectors reduced time by roughly 12–26% at 40–1024 rectangles.
- **Box2D contact processing:** reusing contact-pair and unique-entity scratch collections improved measured fixed-step cases by roughly 7–11%. Position extraction remains dominated by per-body Box2D transform access and map insertion.

### Limits and trade-offs

- **Startup cost:** context creation plus source evaluation showed no statistically significant change. Persistent lifecycle references do not provide a demonstrated startup improvement; their benefit is steady-state execution.
- **Round 1 transform snapshots did not materially improve:** retaining a HashMap allocation did not remove per-body Box2D transform access and map insertion. Round 2 replaces that scan with Box2D body-move events and a persistent transform cache; see the second-round results below.
- **No FPS claim:** these are CPU microbenchmarks. They do not measure SDL event latency, complete frame scheduling, GPU command submission, present/vsync wait, GPU upload time or end-to-end frame pacing. The reusable wgpu vertex buffer is compile/test checked but has not yet been measured with GPU timestamps or an interactive frame profiler.
- **No bytecode comparison:** JavaScript source evaluation remains the current load path. qjsc bytecode loading is not included in this optimization round; it would primarily target script packaging and load-time behavior, not presumed frame execution speed.

## Implemented changes covered by this round

- Cache the JS game object, engine object and initialize / update / shutdown functions using rquickjs::Persistent.
- Call cached hooks directly with the original this binding and engine argument.
- Add engine.entities.readPositions(ids, outputFloat32Array) for batched transform access.
- Add update_frame(), which swaps frame buffers into the host for the duration of the synchronous script update and restores them on both success and script-error paths.
- Reuse command vectors, physics position maps, collision scratch collections and ECS render-data vectors.
- Reuse text-label String capacity when refreshing ECS text render data.
- Retain the renderer's CPU vertex vector and grow a reusable GPU vertex buffer instead of recreating it every frame.

## Round 2 — Box2D body-move cache and adaptive Flecs synchronization

Round 2 uses the Box2D 3 CompletedStep body_events stream. Every registered body has an initial transform cached in PhysicsWorld; explicit set_transform updates it immediately, and each Box2D body-move event updates only that body's cache entry and emits a dirty transform record. The event stream includes the final transform when a body goes to sleep. A reverse BodyId to entity_id map connects Box2D events to runtime ECS identity.

The main loop now:
1. Borrows the cached transform map for the synchronous QuickJS update, avoiding a full transform query.
2. Advances Box2D fixed steps and applies body-move events directly to the transform cache.
3. Drains dirty transform records and selects incremental or full-query Flecs synchronization based on the number of unique moved entities.
4. Keeps the previous full positions() / positions_into() and full ECS synchronization APIs for compatibility.

The implementation intentionally does not copy Box2D move events into an intermediate scratch vector and does not coalesce them in PhysicsWorld. For adaptive path selection, EcsWorld reuses a HashSet only when the raw event count could reach the dense threshold; it counts unique entity IDs and stops as soon as half the physics bodies are confirmed moved. This avoids treating repeated events from multiple fixed substeps as distinct bodies.

### End-to-end Box2D to Flecs results

The box2d_frame_sync/step_and_sync benchmark measures the same semantic work before and after. The current path uses incremental entity updates below 50% unique moved bodies and a direct Flecs query at or above that threshold:
- Before: Box2D fixed step + full transform snapshot of all bodies + full Flecs physics synchronization.
- After: Box2D fixed step + transform-cache update from body-move events + adaptive incremental/direct-query Flecs synchronization.

All five scenarios were measured with Criterion on the same Windows / Ryzen 5 5600H host, 1 second warm-up, 2 seconds measurement, 30 samples. The round-1 baseline was captured before changing the physics runtime. Times are point estimates; the change column and confidence intervals come from Criterion's sample comparison.

| Scenario | Before | After | Criterion change |
|---|---:|---:|---:|
| 40 bodies, 2 moving | 9.051 \u00b5s | 3.873 \u00b5s | **\u221258.01%** (95% CI \u221259.41% to \u221256.60%) |
| 256 bodies, 2 moving | 32.037 \u00b5s | 2.611 \u00b5s | **\u221292.10%** (95% CI \u221292.29% to \u221291.90%) |
| 1024 bodies, 2 moving | 180.564 \u00b5s | 2.170 \u00b5s | **\u221298.73%** (95% CI \u221298.80% to \u221298.67%) |
| 256 bodies, 256 moving | 70.108 \u00b5s | 66.175 \u00b5s | \u22123.01% (95% CI \u22126.34% to +0.34%, p = 0.09; no change detected) |
| 1024 bodies, 1024 moving | 346.857 \u00b5s | 302.922 \u00b5s | **\u221211.97%** (95% CI \u221215.55% to \u22128.27%) |

The large sparse-scene gains are the important result for Brick Breaker: the workload has a small moving set (ball and paddle) among many static bricks. With adaptive synchronization, the dense 256-body case is statistically unchanged, while the dense 1024-body case improves by about 12%. The dense path performs a direct Flecs query against the already-populated transform cache; it does not invoke the legacy per-entity Mutex-backed system.

### Transform cache microbenchmarks

positions_snapshot still returns a complete map, but copies from the persistent cache rather than querying every Box2D body through the FFI. positions_cache_borrow only measures returning a borrowed reference; it does not traverse the map and must not be interpreted as the cost of reading every transform.

| Case | Before | After | Criterion change |
|---|---:|---:|---:|
| Snapshot, 40 bodies | 3.167 µs | 0.558 µs | **−82.19%** (95% CI −82.70% to −81.66%) |
| Snapshot, 256 bodies | 20.442 µs | 3.574 µs | **−82.63%** (95% CI −83.00% to −82.26%) |
| Snapshot, 1024 bodies | 89.093 µs | 15.385 µs | **−83.11%** (95% CI −83.60% to −82.46%) |
| Borrow cache, 40 / 256 / 1024 | — | about 0.52 ns | Separate access-cost benchmark; no historical pre-cache equivalent |

The isolated fixed_step diagnostic includes additional work in the new implementation: body-move event enumeration, transform-cache updates and dirty-record publication. It is not an apples-to-apples measurement of the Box2D solver alone. The diagnostic result is:

| Bodies | Before | After | Criterion change |
|---|---:|---:|---:|
| 40 | 5.213 µs | 8.716 µs | +59.72% (95% CI +51.45% to +67.28%) |
| 256 | 22.673 µs | 48.683 µs | +111.22% (95% CI +99.81% to +124.18%) |
| 1024 | 90.856 µs | 199.453 µs | +121.05% (95% CI +113.12% to +128.33%) |

This increase is the cost of maintaining a complete transform cache from the move-event stream. The end-to-end step_and_sync comparison includes the old full-snapshot/full-ECS work and is the correct measure of runtime impact. Sparse scenes improve dramatically; fully moving scenes are neutral to modestly slower, depending on size.

### Correctness coverage

New tests cover:
- Moving dynamic and kinematic bodies update the cache and emit dirty events while static bodies remain cached without move events.
- The final body-move event preserves the transform when a body goes to sleep.
- Explicit set_transform updates the cache immediately.
- Destroying a body removes its cache entry and queued transform updates.
- The full snapshot compatibility API reads from the cache and preserves caller-owned map capacity.
- Flecs applies sparse changed transforms directly, switches to a full query at 50% unique moved entities, and safely ignores already-destroyed entities on the incremental path.
- Existing contact, lifecycle, Brick Breaker and zero-copy scripting tests remain in the full suite.
The adaptive-path regression test covers repeated move records for one entity, the sparse update path, the 50% unique-entity threshold, and the empty-change fast path. Benchmark scenarios use one fixed step per measured iteration; the unit test separately verifies that duplicate records do not inflate the unique-entity count.

## Next profiling targets

1. Add whole-frame phase timings around input/event polling, host-state handoff, QuickJS update, command application, Box2D fixed steps, ECS synchronization/extraction, GPU buffer upload, render pass submission and presentation.
2. Add an interactive fixed-scene run with a stable number of entities and collect median / p95 / p99 frame time. Compare with vsync disabled for CPU-side profiling and enabled for pacing validation.
3. Investigate contiguous transform storage / extraction for larger Box2D worlds; do not optimize this path based on allocation reuse alone.
4. Measure the retained wgpu vertex buffer with GPU timestamps or a platform GPU profiler before attributing any frame-time gain to it.
5. Evaluate qjsc as a separate script-load/packaging experiment, not as a presumed FPS optimization.

## Jolt Physics migration — current backend measurements (2026-11-14)

The active runtime backend is now Jolt Physics 5.6.0 through `oxijolt 1.5.0+jolt-5.6.0`. These measurements were taken after the migration on the same Windows 11 / Ryzen 5 5600H machine above. The physics adapter uses Jolt's `PLANE_2D` degrees of freedom, a single-threaded job system and four collision steps per fixed 1/60 s update. Every scenario includes Jolt stepping and the adapter's transform-cache refresh; frame-sync scenarios additionally perform adaptive Flecs synchronization.

Commands:

    cargo bench --bench runtime -- 'jolt/fixed_step' --noplot
    cargo bench --bench runtime -- 'jolt/(positions_snapshot|positions_cache_borrow)' --noplot
    cargo bench --bench runtime -- 'jolt_frame_sync' --noplot

Criterion settings: 1 s warm-up, 2 s measurement, 30 samples. Values below are the reported point estimates (the middle estimate in Criterion's interval), not FPS.

### Jolt fixed-step adapter

| Bodies | Median estimate |
|---:|---:|
| 40 | 3.608 µs |
| 256 | 16.140 µs |
| 1024 | 131.49 µs |

The 1024-body case had a wide interval (101.55–183.21 µs) and should be repeated under a quieter host load before drawing a strong scaling conclusion.

### Jolt transform-cache access

| Bodies | positions_into snapshot | positions_ref borrow |
|---:|---:|---:|
| 40 | 0.642 µs | 0.509 ns |
| 256 | 4.113 µs | 0.528 ns |
| 1024 | 18.090 µs | 0.600 ns |

The borrow figures measure only returning the reference; they do not measure iterating over or consuming every transform.

### Jolt step + Flecs synchronization

| Scenario | Median estimate |
|---|---:|
| 40 bodies, 2 moving | 3.566 µs |
| 256 bodies, 2 moving | 16.120 µs |
| 1024 bodies, 2 moving | 72.457 µs |
| 256 bodies, 256 moving | 16.290 µs |
| 1024 bodies, 1024 moving | 519.37 µs |

The 1024-body dense case is noisy: the initial run estimated 492.38 µs with severe outliers; an isolated repeat estimated 519.37 µs (interval 357.34–705.31 µs), and Criterion detected no statistically significant change between the two runs (p = 0.69). Treat it as an indicative workload only, not a regression gate.

The small-scene case most closely resembling the sample game is 40 bodies with 2 moving: approximately 3.57 µs for Jolt step plus Flecs transform synchronization in this microbenchmark. This is not a complete-frame measurement and does not include wgpu presentation, GPU work, OS event processing or JavaScript update.

The Box2D tables earlier in this document are retained as historical measurements from before the backend replacement; they are not comparable Jolt measurements. No direct Box2D-vs-Jolt performance claim is made here.


## Jolt active-pose synchronization optimization (2026-11-14)

The adapter no longer queries every registered body after each fixed step. It now uses the Jolt/Oxijolt bulk active-pose API and body-deactivation events:

1. active_body_poses_into reads awake body IDs, positions and rotations through one multi-body read lock. Its output vector is retained between steps.
2. Static and sleeping bodies are not polled every frame. A Deactivated event triggers one final body-pose read so the transform that caused the body to sleep is not lost.
3. Runtime entity IDs are resolved through the reverse BodyId map. Deactivation events for a body already destroyed by the runtime are ignored safely.
4. Physics changes are coalesced by runtime entity ID until the next ECS synchronization. Multiple fixed substeps update one latest-value record instead of appending duplicate records.
5. The ECS adapter now selects its sparse or dense path directly from the count of unique changed entities. It no longer needs a per-frame HashSet to count duplicate move events.

The bulk pose API itself carries a full 3D position and quaternion. This vertical slice deliberately projects that pose to XY because its public physics cache, game host API and Flecs renderer are 2D. The synchronization algorithm is not inherently planar, but this does **not** make the current runtime a 3D engine: a 3D implementation still needs a 3D pose cache/change contract, XYZ + quaternion ECS transforms, 3D collider creation and 3D rendering.

### Sparse and dense scene results

The baseline was captured immediately before the active-pose optimization on the same Windows x64 / Ryzen 5 5600H host. Criterion settings were 1 s warm-up, 2 s measurement and 30 samples. The optimized values below are the follow-up run after removing the redundant ECS-side uniqueness HashSet; the second ECS-only change did not produce a statistically significant regression in any scenario.

| Scenario | Before | Optimized | Approx. ratio |
|---|---:|---:|---:|
| 40 bodies, 2 moving | 3.687 ?s | 1.271 ?s | 2.9? faster |
| 256 bodies, 2 moving | 16.959 ?s | 1.240 ?s | 13.7? faster |
| 1024 bodies, 2 moving | 73.932 ?s | 1.257 ?s | 58.8? faster |
| 256 bodies, 256 moving | 19.859 ?s | 1.239 ?s | 16.0? faster |
| 1024 bodies, 1024 moving | 509.79 ?s | 502.52 ?s | no proven change |

The first active-pose comparison reported statistically significant improvements for the first four workloads (Criterion p < 0.05). The second 1024-body dense measurement was noisy (323.33?699.26 ?s interval; 9 severe outliers across 30 samples) and detected no change. Do not use that dense result as a regression gate. A separate workload-validity test steps the 1024-body dense scene for 180 fixed steps and verifies all 1024 bodies remain awake.

### Jolt execution policy

PhysicsExecutionMode now lets the runtime select SingleThreaded or WorkerThreads(n) without exposing oxijolt internals to the game API. PhysicsWorld::new preserves the single-threaded default. Benchmarks compare both modes for 1024-body sparse and dense scenes:

| Scenario | Single-threaded | 1 worker | 2 workers | 4 workers |
|---|---:|---:|---:|---:|
| 1024 bodies, 2 moving | 1.248 ?s | 1.307 ?s | 1.306 ?s | 1.246 ?s |
| 1024 bodies, 1024 moving | 493.50 ?s | 785.94 ?s | 763.74 ?s | 513.64 ?s |

These are single-run point estimates, not a statistically controlled ranking; the dense intervals are wide. They do not demonstrate a benefit from enabling a worker pool on this workload. Keep the small-scene default single-threaded, but retain the explicit execution-mode option so larger projects can select and benchmark a policy against their own scene distributions and target hardware.

### Correctness coverage added

- Sleeping bodies retain their final transform without generating repeated per-step changes.
- Waking a sleeping body resumes transform synchronization.
- Destroying an awake body with a queued deactivation event does not access a stale Jolt body.
- Multiple transform writes to the same entity are coalesced to the latest value until drain.
- The dense benchmark velocity keeps all 1024 test bodies awake for 180 fixed steps.
- Worker-thread mode accepts a valid positive count and rejects zero workers.

## OGM-108 - Managed Array indexed access and host transfer

This section records the managed Array and `engine.entities.readPositions` measurements added for OGM-108. Measurements are CPU-side microbenchmarks on the same Windows machine; they are not whole-game frame-time or FPS results.

### Reproduction and environment

Run from `rust-brick-breaker/`:

    cargo bench --offline --bench runtime --locked -- host_transfer_ --save-baseline ogm108-host-transfer-final-round-1 --noplot

Use `ogm108-host-transfer-final-round-2` and `ogm108-host-transfer-final-round-3` for the two subsequent independent rounds. The managed Array VM, direct indexed Heap and fast-vs-generic element API groups use the same Criterion configuration and four sizes (16, 64, 256, 1024). The benchmark source is `benches/runtime.rs`; the host callback implementation remains unchanged in `src/scripting.rs`.

| Item | OGM-108 value |
|---|---|
| OS | Windows 11 IoT Enterprise LTSC, build 26100 |
| CPU | AMD Ryzen 5 5600H with Radeon Graphics, 6 cores / 12 logical processors |
| Rust target | `x86_64-pc-windows-msvc` |
| Rust compiler | `rustc 1.100.0 (0ef1bc386 2026-11-09)` |
| Cargo | `cargo 1.100.0 (3acc79c0c 2026-11-05)` |
| Criterion | 0.8.2 |
| Profile / settings | Optimized; 1 s warm-up; 2 s measurement target; 30 samples per round |
| Ogma base commit | `2894eb912434f57f9ec9005fa81925ebdc231769` (`origin/dev` at branch creation) |
| CGE base commit | `82c4ed45b9405c2ad7b153850be14f68c4dea3ae` (`origin/dev` at branch creation) |

For host-transfer and JS-level comparisons, the displayed mean is the arithmetic mean of the three round-specific point estimates. The outer 95% CI is the minimum lower bound and maximum upper bound across the three individual Criterion 95% CIs; it is **not** a pooled confidence interval. p50/p95/p99 are calculated from the 90 normalized Criterion sample means (30 per round, elapsed sample time divided by that sample's iteration count). They describe batch-mean observations, not individual invocation traces. Direct `read_array_element` / `write_array_element` figures below are from one 30-sample round. The dynamic fast-vs-generic element API comparison has three 30-sample rounds per case.

### Isolated host transfer

`host_transfer_*` executes one `engine.entities.readPositions(ids, output)` call in the update hook. The JS code does not scan/sum the output array and does not call the input or time APIs. The measured update still includes lifecycle dispatch, the host-call boundary, input ID reads, state lookup, output writes and frame handoff. Throughput is entity positions per update.

| Entities | QuickJS mean (µs) | QuickJS p50 / p95 / p99 (µs) | Ogma mean (µs) | Ogma p50 / p95 / p99 (µs) | Ogma / QuickJS |
|---:|---:|---:|---:|---:|---:|
| 16 | 2.359 | 2.257 / 3.058 / 3.843 | 218.552 | 206.852 / 272.874 / 320.936 | 92.6× |
| 64 | 7.443 | 7.303 / 8.749 / 9.174 | 223.244 | 212.130 / 276.556 / 316.405 | 30.0× |
| 256 | 28.911 | 28.368 / 33.705 / 41.212 | 254.740 | 247.114 / 317.263 / 407.895 | 8.8× |
| 1024 | 116.113 | 112.479 / 140.608 / 165.626 | 385.822 | 371.526 / 465.634 / 538.577 | 3.3× |

| Entities | QuickJS outer 95% CI (µs) | Ogma outer 95% CI (µs) |
|---:|---:|---:|
| 16 | 2.171–2.761 | 199.295–251.494 |
| 64 | 7.137–7.827 | 205.640–258.541 |
| 256 | 27.065–32.294 | 232.767–300.621 |
| 1024 | 107.165–135.161 | 363.124–410.936 |

The fixed cost of the Ogma update/host path dominates at small batches: the absolute time grows much more slowly than entity count, so the ratio to QuickJS narrows as the batch grows. These results are not a direct comparison with the older `host_api_*` workload, which also sums every output element and makes eight input checks plus a time call.

### JavaScript-level computed Array access

`managed_array_ogma` and `managed_array_quickjs` run identical JavaScript update source with indexed reads or indexed writes over pre-populated ordinary Arrays. Each update performs four passes over the selected size. The table compares one pre-change Ogma round with the mean of three independent rounds after both the dense/sparse representation and the single-lookup VM fast path were in place. This is a before/after point-estimate comparison, not a multi-round paired experiment.

| Operation | Elements | Before (ms) | Final mean (ms) | Improvement | p50 / p95 / p99 final (ms) | Outer 95% CI final (ms) |
|---|---:|---:|---:|---:|---:|---:|
| Read | 16 | 11.274 | 9.175 | 18.62% faster | 8.881 / 10.841 / 11.492 | 8.849–9.534 |
| Read | 64 | 39.447 | 34.895 | 11.54% faster | 33.147 / 42.886 / 48.802 | 32.766–38.240 |
| Read | 256 | 156.091 | 131.719 | 15.61% faster | 129.450 / 144.694 / 174.816 | 127.667–140.153 |
| Read | 1024 | 719.392 | 542.147 | 24.64% faster | 524.902 / 629.811 / 688.477 | 517.525–573.184 |
| Write | 16 | 11.201 | 8.671 | 22.59% faster | 8.464 / 9.996 / 11.767 | 8.293–9.320 |
| Write | 64 | 37.920 | 32.468 | 14.38% faster | 31.867 / 36.446 / 38.290 | 31.459–34.263 |
| Write | 256 | 152.072 | 130.115 | 14.44% faster | 125.088 / 152.808 / 176.035 | 124.161–142.375 |
| Write | 1024 | 649.447 | 532.041 | 18.08% faster | 507.873 / 626.961 / 646.054 | 498.245–578.183 |

QuickJS was measured in one final round. Its means at 16 / 64 / 256 / 1024 elements were 5.980 / 22.671 / 86.910 / 419.719 µs for reads and 7.698 / 28.499 / 130.653 / 441.269 µs for writes. Against the final Ogma means above, the remaining JS-level gap is approximately 996×–1,539×. The benchmark includes the VM's loop, arithmetic and property operations; it does not isolate a single GetElement/SetElement instruction. Do not interpret this gap as the cost of the Array storage representation alone.

The additional single-lookup fast path was measured in three new independent rounds. Compared with the preceding three-round optimized result, it improved all eight read/write-size combinations by 1.94%–9.30%. This supports retaining the helper as a measured follow-up optimization; the end-to-end absolute improvement relative to the original pre-change run is shown in the table above. The per-round sample files are named `ogm108-array-fastpath-round-1` through `ogm108-array-fastpath-round-3` under Criterion's output directory.
### Direct Runtime Heap Array access

`managed_array_heap_dense` and `managed_array_heap_sparse` call the public `Heap::read_array_element` / `Heap::write_array_element` API directly, without VM dispatch, bytecode execution, host callbacks or game-state lookup. Each Criterion iteration performs four passes over N elements. The array is initialized and rooted before timing. Sparse runs store the same N elements starting at index 1024, exercising the sparse representation. Each cell below reports one independent 30-sample round; values are per four-pass Criterion iteration.

**Read:**

| Elements | Dense mean µs (95% CI) | Dense p50 / p95 / p99 µs | Sparse mean µs (95% CI) | Sparse p50 / p95 / p99 µs |
|---:|---:|---:|---:|---:|
| 16 | 0.791 (0.770–0.811) | 0.801 / 0.867 / 0.905 | 1.050 (1.021–1.080) | 1.038 / 1.197 / 1.220 |
| 64 | 3.293 (3.204–3.380) | 3.311 / 3.679 / 3.714 | 5.107 (4.966–5.262) | 5.090 / 5.977 / 6.116 |
| 256 | 12.885 (12.474–13.289) | 13.106 / 14.662 / 15.095 | 22.837 (22.294–23.428) | 22.297 / 25.865 / 26.749 |
| 1024 | 50.363 (48.685–52.071) | 52.131 / 57.640 / 59.413 | 105.148 (102.432–108.148) | 102.553 / 119.155 / 126.687 |

**Write:**

| Elements | Dense mean µs (95% CI) | Dense p50 / p95 / p99 µs | Sparse mean µs (95% CI) | Sparse p50 / p95 / p99 µs |
|---:|---:|---:|---:|---:|
| 16 | 1.404 (1.376–1.437) | 1.369 / 1.549 / 1.675 | 1.823 (1.779–1.882) | 1.771 / 2.029 / 2.330 |
| 64 | 6.237 (5.981–6.598) | 6.030 / 7.138 / 9.554 | 8.913 (8.803–9.038) | 8.785 / 9.376 / 9.898 |
| 256 | 22.882 (22.394–23.451) | 22.498 / 25.889 / 27.201 | 45.037 (43.247–47.126) | 43.651 / 52.117 / 61.744 |
| 1024 | 100.577 (92.187–113.656) | 91.923 / 125.339 / 220.709 | 191.882 (188.706–195.798) | 188.469 / 216.880 / 224.213 |

The direct Heap results are far below the compiled-JavaScript update measurements, especially at 1024 elements. That establishes that the remaining JS-level cost is above the direct Heap API boundary, but does not identify the exact share attributable to instruction dispatch, register access, loop execution or other VM work. A dedicated profiler/instrumentation pass is still needed to separate those costs. The sparse representation is predictably more expensive than dense storage because it uses ordered sparse lookup.

### Dynamic element API versus generic property path

`managed_array_element_api_dense` and `managed_array_element_api_sparse` compare the new `Heap::get_element` / `Heap::set_element` fast paths with the previous dynamic-property sequence at the Heap boundary. The generic read path is `to_property_key(Value::number(index))` followed by `get_property`; the generic write path is the same conversion followed by `set_property_or_throw`. Both paths operate on the same initialized, rooted Array and execute four passes per Criterion iteration. This isolates the cost of numeric key conversion/interning plus generic property resolution from VM dispatch, JS loop execution and host callbacks. It does not recreate the original pre-change Array storage representation; the earlier JS-level before/after table remains the source for end-to-end change versus the original implementation.

Each row below is the arithmetic mean of three independent Criterion rounds (30 samples per round). Times are per four-pass iteration. Ratios are `generic / fast`.

**Dense elements (indices 0..N-1):**

| Elements | Fast get (us) | Generic get (us) | Read speedup | Fast set (us) | Generic set (us) | Write speedup |
|---:|---:|---:|---:|---:|---:|---:|
| 16 | 1.769 | 8.813 | 4.98x | 2.619 | 10.522 | 4.02x |
| 64 | 7.080 | 57.629 | 8.14x | 10.294 | 63.695 | 6.19x |
| 256 | 28.098 | 528.490 | 18.81x | 40.841 | 563.807 | 13.80x |
| 1024 | 116.387 | 7052.179 | 60.59x | 162.977 | 7093.473 | 43.52x |

**Sparse elements (indices 1024..1024+N-1):**

| Elements | Fast get (us) | Generic get (us) | Read speedup | Fast set (us) | Generic set (us) | Write speedup |
|---:|---:|---:|---:|---:|---:|---:|
| 16 | 2.004 | 11.833 | 5.91x | 2.937 | 14.041 | 4.78x |
| 64 | 7.761 | 87.000 | 11.21x | 13.479 | 90.899 | 6.74x |
| 256 | 33.853 | 731.009 | 21.59x | 60.571 | 752.669 | 12.43x |
| 1024 | 145.877 | 8926.523 | 61.19x | 261.339 | 8622.524 | 32.99x |

**p50 / p95 / p99 from all 90 normalized sample means (us):**

| Storage | Operation | Elements | Fast p50 / p95 / p99 | Generic p50 / p95 / p99 |
|---|---|---:|---:|---:|
| Dense | Read | 16 | 1.737 / 1.885 / 1.914 | 8.491 / 10.494 / 11.492 |
| Dense | Read | 64 | 7.075 / 7.467 / 7.658 | 56.469 / 64.698 / 69.197 |
| Dense | Read | 256 | 27.653 / 30.008 / 30.638 | 519.683 / 584.815 / 636.579 |
| Dense | Read | 1024 | 115.189 / 130.648 / 144.197 | 6601.858 / 9006.459 / 10837.940 |
| Dense | Write | 16 | 2.593 / 2.987 / 3.424 | 10.249 / 12.747 / 13.312 |
| Dense | Write | 64 | 10.342 / 11.184 / 11.714 | 61.681 / 78.224 / 83.521 |
| Dense | Write | 256 | 40.767 / 43.923 / 46.489 | 546.576 / 674.578 / 797.664 |
| Dense | Write | 1024 | 164.361 / 178.133 / 183.901 | 6586.719 / 10253.559 / 13090.241 |
| Sparse | Read | 16 | 1.893 / 2.675 / 2.956 | 11.562 / 13.634 / 15.202 |
| Sparse | Read | 64 | 7.629 / 8.685 / 9.134 | 81.255 / 113.170 / 137.567 |
| Sparse | Read | 256 | 33.057 / 39.652 / 44.635 | 705.103 / 854.822 / 977.903 |
| Sparse | Read | 1024 | 139.914 / 189.890 / 209.649 | 8617.713 / 10645.023 / 11603.593 |
| Sparse | Write | 16 | 2.924 / 3.232 / 3.442 | 13.550 / 16.690 / 19.087 |
| Sparse | Write | 64 | 13.256 / 14.982 / 18.199 | 88.010 / 104.427 / 116.800 |
| Sparse | Write | 256 | 59.348 / 67.841 / 76.356 | 723.505 / 915.477 / 1162.922 |
| Sparse | Write | 1024 | 260.449 / 282.925 / 293.516 | 8513.800 / 9192.911 / 11336.703 |

**Outer span of the three per-round 95% Criterion confidence intervals (us):**

| Storage | Operation | Elements | Fast outer 95% CI | Generic outer 95% CI |
|---|---|---:|---:|---:|
| Dense | Read | 16 | 1.731-1.817 | 8.221-9.505 |
| Dense | Read | 64 | 6.939-7.220 | 55.268-61.025 |
| Dense | Read | 256 | 27.420-29.039 | 518.429-552.039 |
| Dense | Read | 1024 | 110.941-127.024 | 6409.716-8078.746 |
| Dense | Write | 16 | 2.512-2.734 | 10.124-11.015 |
| Dense | Write | 64 | 10.055-10.556 | 60.734-69.901 |
| Dense | Write | 256 | 40.006-41.919 | 540.720-601.910 |
| Dense | Write | 1024 | 157.652-171.030 | 6426.225-8671.845 |
| Sparse | Read | 16 | 1.815-2.313 | 11.214-12.504 |
| Sparse | Read | 64 | 7.534-8.004 | 78.524-101.144 |
| Sparse | Read | 256 | 31.549-37.208 | 694.969-774.632 |
| Sparse | Read | 1024 | 138.176-154.851 | 8307.214-9539.623 |
| Sparse | Write | 16 | 2.859-3.026 | 13.175-15.025 |
| Sparse | Write | 64 | 12.950-14.444 | 85.024-96.576 |
| Sparse | Write | 256 | 58.074-64.194 | 724.782-827.977 |
| Sparse | Write | 1024 | 251.641-273.263 | 8405.690-9029.250 |

The p50/p95/p99 values describe the 90 normalized Criterion sample means, not 90 individual JavaScript invocations. The outer 95% CI is the minimum lower bound and maximum upper bound across the three separate round CIs; it is not a pooled interval. Generic-path tails/outliers rise at larger sizes, consistent with repeated number-to-property-key conversion and atom-table lookup. The speedup therefore measures the combined benefit of skipping key materialization and generic property resolution on the current dense/sparse storage. It does not separate the individual cost of formatting, atom interning and descriptor lookup.

The exact benchmark command for each independent round is:

    cargo bench --offline --bench runtime --locked -- managed_array_element_api_ --save-baseline ogm108-element-api-round-1 --noplot

Use the same command with `round-2` and `round-3` for the remaining runs.
### Allocation count: dynamic indexed API versus generic property path

`benches/array_allocations.rs` is a separate optimized executable with a counting wrapper over `System`. It is deliberately not part of the Criterion latency harness, so allocator instrumentation does not perturb the timing results. Counting is enabled only around the operation loops. The Array is initialized and rooted before measurement, and numeric property atoms are pre-interned before counting. Each case executes 128 passes. These are allocation counts, not latency measurements.

| Storage | Operation | Elements | Accesses | Fast allocations / frees | Generic allocations / frees | Generic allocated bytes / access |
|---|---|---:|---:|---:|---:|---:|
| Dense | Read | 16 | 2,048 | 0 / 0 | 2,048 / 2,048 | 7.563 B |
| Dense | Read | 64 | 8,192 | 0 / 0 | 8,192 / 8,192 | 7.891 B |
| Dense | Read | 256 | 32,768 | 0 / 0 | 32,768 / 32,768 | 7.973 B |
| Dense | Read | 1024 | 131,072 | 0 / 0 | 131,072 / 131,072 | 7.993 B |
| Dense | Write | 16 | 2,048 | 0 / 0 | 2,048 / 2,048 | 7.563 B |
| Dense | Write | 64 | 8,192 | 0 / 0 | 8,192 / 8,192 | 7.891 B |
| Dense | Write | 256 | 32,768 | 0 / 0 | 32,768 / 32,768 | 7.973 B |
| Dense | Write | 1024 | 131,072 | 0 / 0 | 131,072 / 131,072 | 7.993 B |
| Sparse | Read | 16 | 2,048 | 0 / 0 | 2,048 / 2,048 | 8.000 B |
| Sparse | Read | 64 | 8,192 | 0 / 0 | 8,192 / 8,192 | 8.000 B |
| Sparse | Read | 256 | 32,768 | 0 / 0 | 32,768 / 32,768 | 8.000 B |
| Sparse | Read | 1024 | 131,072 | 0 / 0 | 131,072 / 131,072 | 8.000 B |
| Sparse | Write | 16 | 2,048 | 0 / 0 | 2,048 / 2,048 | 8.000 B |
| Sparse | Write | 64 | 8,192 | 0 / 0 | 8,192 / 8,192 | 8.000 B |
| Sparse | Write | 256 | 32,768 | 0 / 0 | 32,768 / 32,768 | 8.000 B |
| Sparse | Write | 1024 | 131,072 | 0 / 0 | 131,072 / 131,072 | 8.000 B |

The measured generic sequence therefore performs one transient allocation and release for every numeric indexed access, despite reusing already-interned property atoms. The fast `get_element` / `set_element` path performs no allocation in any tested dense or sparse case. The byte figures are allocator-requested bytes accumulated by the wrapper, normalized by the number of accesses; they are target/build-specific and must not be generalized to other allocators or architectures. Heap growth during setup and atom-table first-use allocations are intentionally excluded.

Reproduce with:

    cargo bench --offline --bench array_allocations --locked
### Interpretation and limitations

* The managed Array representation and guarded VM paths reduce the measured JS-level read/write workload by approximately 7–17% relative to the recorded single pre-change round. This is a real but limited improvement; the remaining QuickJS gap is substantial.
* The isolated `readPositions` path is hundreds of microseconds in Ogma, not tens of milliseconds. Much of the older host benchmark's time is outside the callback itself, consistent with the slow JS-level Array traversal around the transfer.
* The dynamic Heap API comparison shows that bypassing numeric `ToPropertyKey` conversion plus generic property lookup is worth 4.0-61.2x at the Heap boundary in the tested synthetic indexed workload. The remaining JS-level cost is still much larger than direct Heap cost, so VM dispatch, register access and script-loop overhead require a dedicated profiler before any further optimization is selected.
* Bulk slice/borrowed-buffer API experiments were discarded: the measured results did not show a consistent advantage over the optimized indexed path at all tested sizes, and no additional public buffer ownership contract is justified by current evidence.
* Allocation counts were collected in the separate optimized `array_allocations` executable. The guarded fast get/set paths allocate zero times across all dense/sparse sizes; the generic numeric-key path performs one temporary allocation and free per access after atom-table warm-up (about 7.56–8.00 requested bytes per access on this Windows target). This allocation counter is not mixed into Criterion timing runs.
* For this earlier isolated Heap API experiment, no separate CPU flamegraph was collected. WPR ETW capture was rejected with `0xC5585011` because the current token lacks `SeSystemProfilePrivilege`; the Heap boundary measurements described above still isolate only the combined key-conversion/interning/property-resolution path. Subsequent OGM-109 CPU sampling results are documented below.
* No whole-game FPS claim is made. The measurements exclude physics stepping, ECS synchronization, rendering and presentation.

The raw Criterion `sample.json` and `estimates.json` files are retained under `target/criterion/` and are not committed. The allocation probe writes only aggregate counters to stdout and does not persist raw per-access records. Gnuplot is unavailable on this machine; Criterion used its Plotters backend.

## OGM-109 - Portable interpreter dispatch and lifecycle overhead

This section records the final OGM-109 comparison after the fixed-root VM implementation and the follow-up HeapSlot allocation-retry fix. Interpreter/runtime implementation is in the sibling `ogma` repository; all benchmark targets and this report are in `cge-experiments/rust-brick-breaker`. The pinned OGM-100 JavaScript input and host adapter were not changed.

### Reproduction and measurement rules

Run from `rust-brick-breaker/` in this repository with the sibling `ogma` checkout available at its Cargo path dependency.

```powershell
cargo check --bench portable_interpreter --locked --offline
cargo bench --bench portable_interpreter --locked --offline -- --test --noplot
cargo bench --bench runtime --locked --offline -- --test --noplot ''noop_hook_update|brick_breaker_steady_update''

# Final OGM-109 consumer rounds (after the HeapSlot GC retry fix)
cargo bench --bench runtime --locked --offline -- --save-baseline ogm109-final-consumer-round-1 --noplot ''noop_hook_update|brick_breaker_steady_update''
cargo bench --bench runtime --locked --offline -- --save-baseline ogm109-final-consumer-round-2 --noplot ''noop_hook_update|brick_breaker_steady_update''
cargo bench --bench runtime --locked --offline -- --save-baseline ogm109-final-consumer-round-3 --noplot ''noop_hook_update|brick_breaker_steady_update''

# Final direct portable-interpreter rounds
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-final-micro-round-1 --noplot
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-final-micro-round-2 --noplot
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-final-micro-round-3 --noplot

# Final startup/compiler/host-batch coverage
cargo bench --bench runtime --locked --offline -- --save-baseline ogm109-final-phase-round-1 --noplot ''scripting_ogma/context_create_compile_load_and_evaluate|ogma_compile/brick_breaker_parse_compile_verify|host_api_ogma/batch_read_positions''
cargo bench --bench runtime --locked --offline -- --save-baseline ogm109-final-phase-round-2 --noplot ''scripting_ogma/context_create_compile_load_and_evaluate|ogma_compile/brick_breaker_parse_compile_verify|host_api_ogma/batch_read_positions''
cargo bench --bench runtime --locked --offline -- --save-baseline ogm109-final-phase-round-3 --noplot ''scripting_ogma/context_create_compile_load_and_evaluate|ogma_compile/brick_breaker_parse_compile_verify|host_api_ogma/batch_read_positions''
```

Each Criterion round uses a 1 s warm-up, 2 s measurement target and 30 samples (some larger cases automatically took longer to complete the requested samples). The portable-interpreter harness calls an already loaded `ExecutableModule`; parsing, compilation, artifact verification and module loading are outside the timed section. Invocations are timed in batches of eight. The fixture explicitly runs GC between batches every 64 calls, outside the timed interval, to keep the long-lived fixture heap usable without allowing the pre-change implementation to exhaust it. These numbers measure invocation/dispatch latency under a live fixture, not latency including explicit GC pauses.

For each table row, before/after means are the arithmetic means of the three round-specific Criterion point estimates. The outer 95% CI is the minimum lower bound to maximum upper bound across those three round CIs; it is not a pooled confidence interval. p50/p95/p99 are calculated from the 90 normalized Criterion sample means (30 per round, elapsed sample time divided by that sample''s iteration count). They describe batch-mean observations, not individual invocation traces. Raw `sample.json` and `estimates.json` are in the ignored `target/criterion/` directory and are not committed.

### Consumer benchmark - pinned OGM-100 workload

| Workload | Before mean (us) | Final after mean (us) | Speedup | Before outer 95% CI (us) | Final after outer 95% CI (us) | After p50 / p95 / p99 (us) |
|---|---:|---:|---:|---:|---:|---:|
| Ogma no-op lifecycle update | 151.390 | 14.460 | 10.47x | 144.215-164.149 | 12.333-17.247 | 12.392 / 26.159 / 55.783 |
| Ogma Brick Breaker steady update | 611.826 | 52.442 | 11.67x | 583.698-662.669 | 44.954-61.236 | 46.286 / 80.148 / 104.196 |
| QuickJS no-op lifecycle update (control) | 0.150 | 0.143 | 1.04x | 0.144-0.156 | 0.139-0.150 | 0.141 / 0.181 / 0.196 |
| QuickJS Brick Breaker steady update (control) | 0.868 | 0.867 | 1.00x | 0.841-0.893 | 0.825-0.932 | 0.845 / 1.030 / 1.106 |

Across three independent runs, the two Ogma consumer cases improved by approximately 90.4% and 91.4%. The two QuickJS control cases remained effectively unchanged. Final Ogma is still roughly 101x slower than QuickJS on the no-op hook and 60x slower on this Brick Breaker update. OGM-109 closes a substantial portion of the measured gap; it does not establish QuickJS parity or general JavaScript performance.

### Direct portable-interpreter microbenchmarks

| Benchmark | Before mean (us) | Final after mean (us) | Speedup | Before outer 95% CI (us) | Final after outer 95% CI (us) | After p50 / p95 / p99 (us) |
|---|---:|---:|---:|---:|---:|---:|
| Cached callable no-op | 6.150 | 2.871 | 2.14x | 5.935-6.396 | 2.726-3.058 | 2.780 / 3.337 / 3.663 |
| Entry function no-op | 7.133 | 3.705 | 1.93x | 6.659-7.715 | 3.532-3.972 | 3.528 / 4.123 / 4.750 |
| Cached lifecycle callable | 6.206 | 2.962 | 2.09x | 5.986-6.482 | 2.796-3.142 | 2.838 / 3.563 / 4.353 |
| Lifecycle property lookup + call | 6.264 | 2.967 | 2.11x | 5.987-6.697 | 2.852-3.199 | 2.888 / 3.653 / 4.391 |
| Nested JavaScript call | 61.104 | 8.175 | 7.47x | 58.410-64.462 | 7.825-8.781 | 7.860 / 9.185 / 10.443 |
| Arithmetic loop / 1 | 167.844 | 9.542 | 17.59x | 158.679-180.857 | 9.153-9.968 | 9.546 / 10.753 / 12.006 |
| Arithmetic loop / 10 | 812.036 | 21.692 | 37.43x | 772.839-876.159 | 20.726-23.078 | 21.272 / 24.761 / 29.458 |
| Arithmetic loop / 100 | 7,824.657 | 142.597 | 54.87x | 7,181.221-8,432.216 | 133.260-156.973 | 141.611 / 174.191 / 194.601 |
| Arithmetic loop / 1,000 | 82,365.543 | 1,349.444 | 61.04x | 71,378.493-101,635.693 | 1,295.405-1,422.214 | 1,327.830 / 1,623.221 / 1,700.203 |
| Branch loop / 10 | 1,156.651 | 24.601 | 47.02x | 1,078.711-1,295.592 | 23.560-25.791 | 24.333 / 28.663 / 32.972 |
| Branch loop / 100 | 10,776.599 | 172.104 | 62.62x | 10,084.371-11,731.724 | 165.414-189.568 | 167.455 / 194.054 / 222.922 |
| Branch loop / 1,000 | 104,469.604 | 1,624.721 | 64.30x | 99,979.760-112,909.222 | 1,535.972-1,732.464 | 1,589.577 / 1,912.355 / 2,031.724 |
| Ordinary object field read | 31.203 | 5.743 | 5.43x | 28.371-38.003 | 5.496-6.047 | 5.528 / 6.599 / 7.239 |
| Array index read | 31.060 | 5.479 | 5.67x | 28.693-34.130 | 5.299-5.773 | 5.322 / 5.961 / 6.116 |
| Registered host callback | 25.849 | 7.556 | 3.42x | 24.151-29.654 | 7.151-8.434 | 7.245 / 8.905 / 11.175 |

The measured direct improvements are broad: roughly 2x for callable setup, 7.5x for nested calls, 5-6x for object/Array reads and 3.4x for a registered host callback. The 1,000-iteration arithmetic and branch cases improved by roughly 61x and 64x. Some synthetic cases still have visibly longer p95/p99 tails than p50; the results should not be read as whole-game frame-time guarantees.


### Startup, compiler and large host-batch validation

This is an apples-to-apples A/B against clean base commit `f9a1007` (OGM-108 already included), using the same consumer harness, machine and Release settings. The OGM-109 working tree was temporarily stashed to collect the base rounds, then restored before final verification.

| Workload | Base mean (us) | OGM-109 mean (us) | Base / OGM-109 | Base outer 95% CI (us) | OGM-109 outer 95% CI (us) | OGM-109 p50 / p95 / p99 (us) |
|---|---:|---:|---:|---:|---:|---:|
| Runtime/Context create + parse/compile/load/evaluate | 7,925.894 | 8,259.424 | 0.96x | 7,590.481-8,279.661 | 7,151.542-9,818.921 | 8,233.312 / 10,953.111 / 12,124.291 |
| Brick Breaker parse + compile + verify | 58,714.947 | 59,682.657 | 0.98x | 55,490.436-61,941.559 | 53,016.805-71,982.778 | 55,152.825 / 78,544.900 / 81,212.506 |
| Host batch, 16 positions | 6,695.002 | 226.829 | 29.52x | 6,471.725-6,964.573 | 194.391-265.531 | 202.429 / 336.267 / 413.022 |
| Host batch, 64 positions | 20,886.113 | 577.389 | 36.17x | 19,989.392-22,258.459 | 499.828-717.902 | 506.867 / 926.813 / 1,295.494 |
| Host batch, 256 positions | 75,795.772 | 2,331.705 | 32.51x | 72,895.410-80,965.957 | 2,020.279-2,778.153 | 2,052.137 / 3,449.903 / 4,510.844 |

The startup/context and compiler point estimates are 4.2% and 1.6% slower respectively, but their base and OGM-109 outer confidence ranges overlap substantially. These runs do not indicate a material startup/compiler regression. The host-batch results are a clear improvement against the OGM-108 base, and all three sizes now execute under the default Runtime allocation limits without panic. Unlike the earlier comparison to the old OGM-100 report, this phase A/B does not mix in OGM-108 changes.


### What changed in the interpreter/runtime

- Each VM frame owns a reusable temporary root scope. Its fixed prefix holds the lexical environment, receiver, function and one slot per register. The VM no longer opens/closes a scope and republishes the entire register file on every bytecode instruction.
- Register writes update the pre-reserved root slot. Managed values are published directly; token, cell and uninitialized slots are cleared. Per-dispatch scratch roots remain after the fixed prefix and are cleared at instruction boundaries.
- Temporary-scope roots use compact heap-local `(index, generation)` entries. Heap identity is implicit in the owning Heap; stale generations are still validated when roots are published and traversed.
- Runtime activation, environment and object-edge vectors reserve capacity before repeated appends. A quota retry may collect only after managed inputs are reachable through an active root provider. Generic `open_scope` and single-value root insertion do not silently collect.
- Environment construction first roots the parent and managed initial binding values, then reserves scratch capacity, then allocates the environment and mutable binding cells.
- When the HeapSlot table is full and its next backing allocation would exceed `max_allocation_bytes`, object/function/string and runtime cell allocation paths now collect and retry if there is no reusable slot. String payloads still pass the explicit single-allocation preflight first; genuinely oversized string payloads are rejected without collection.
- The VM retains the active function image and instruction offset while dispatching; it does not build a full source-location object on every opcode. Report materialization was initially performed once per completed call by default; the follow-up below adds an opt-out for hot consumers that do not inspect `ExecutionReport.last_location`.
- Added regressions for scratch-root capacity reuse, fixed roots surviving GC, quota retry with externally rooted inputs, GC recovery from a full HeapSlot table across Object/Array/Function/UTF-16 String/Rust String allocation paths, and 100,000 repeated entry invocations.

### Correctness and benchmark validation

Final-source commands in the `ogma` repository:

```powershell
cargo test -p ogma-runtime --locked
cargo test -p ogma-interpreter --locked
cargo check --workspace --locked
cargo clippy -p ogma-runtime -p ogma-interpreter --all-targets --locked -- -D warnings
cargo fmt --all -- --check
git diff --check
```

Confirmed final results after the HeapSlot allocation-retry fix: runtime **61 unit tests + 7 doc tests**; interpreter **7 unit tests + 38 integration tests + 3 doc tests**. The 100,000-entry regression passes and verifies all interpreter frame/scope roots are released after invocation. Workspace check and Clippy with warnings denied pass.

Root-slot capacity is charged to the Runtime heap budget while a frame is active; `close_scope` releases the scope vector's charged capacity. The capacity-reuse/close test checks that accounting, and the 100,000-entry regression confirms no active frame or temporary scope remains. A separate process RSS or peak-live-set A/B was not captured, so this work makes no claim that peak process memory decreased.

Final-source benchmark checks in `rust-brick-breaker`:

```powershell
cargo check --locked --offline
cargo check --bench portable_interpreter --locked --offline
cargo bench --bench portable_interpreter --locked --offline -- --test --noplot
cargo bench --bench runtime --locked --offline -- --test --noplot ''noop_hook_update|brick_breaker_steady_update''
```

All 15 direct microbench cases and all four selected consumer/control cases pass in Criterion test mode after the allocation fix. In addition, all three final startup/compiler/host-batch phase rounds completed, including the 256-position batch case that previously panicked.

### Dispatch profile evidence and limitations

An LLVM PGO instrumentation run on the fixed-root VM implementation (using the two Ogma consumer cases) showed that `root_frame_values` is absent from the new binary; the VM no longer traverses and republishes the entire register file at each dispatch. The profile uses instrumented IR basic-block counters, not CPU samples or self-time. Counters are workload-frequency evidence only and must not be interpreted as elapsed time.

Windows CPU sampling was captured with Very Sleepy 0.91 as a same-user, main-thread sampling fallback. WPR/ETW remained unavailable (`0xC5585011`) because the current token lacks `SeSystemProfilePrivilege`; the captures below are not ETW traces. The profiler was configured for a nominal 100 Hz throttle and observed approximately 89 samples/s. Builds used the optimized Cargo `bench` profile with PDB debug information and no stripping. Capture records contain symbolized native stacks, IP sample weights, and per-function exclusive/inclusive aggregation. Sampling overhead was not independently quantified, so these profiles are diagnostic attribution evidence rather than benchmark latency measurements.

| Workload | Capture duration | CPU samples | Resolved symbols | Unique stacks | Key exclusive/self samples | Key inclusive samples |
|---|---:|---:|---:|---:|---|---|
| No-op callable | 39.75 s | 3,550 | 1,422 | 2,315 | `RtlSizeHeap` 25.33%; `RtlFreeHeap` 13.77%; `run_loop` 2.14% | `ExecutionState::report` 47.65%; `FunctionImage::location` 47.48% |
| CGE Brick Breaker steady update | 59.94 s | 5,220 | 2,073 | 3,161 | `RtlSizeHeap` 19.61%; `RtlFreeHeap` 11.41%; `run_loop` 5.96%; `Heap::collect` 3.40% | `dispatch_call` 58.50%; `FunctionImage::location` 25.76%; `prepare_child_call` 20.57%; `VmFrame::new` 14.36% |

Inclusive percentages overlap along call paths and must not be summed. The real Brick Breaker capture follows the same benchmark setup as `gameplay_ogma/brick_breaker_steady_update` in `benches/runtime.rs`: it loads the pinned `assets/game.js`, initializes the script, builds the initial entity-position map, and repeatedly calls `OgmaScriptEngine::update_frame` with the benchmark's fixed-step/input/host buffers. The no-op capture repeatedly invokes a preloaded callable through `ExecutableModule::execute_callable`.

The most actionable fixed-cost finding is `ExecutionState::report -> FunctionImage::location`: `FunctionImage::location` performs source-map and metadata searches and clones source/file/lexical-scope/variable-location JSON into each returned `ExecutionReport`. Its inclusive share is about 47.5% in the no-op capture and 25.8% in the real Brick Breaker capture. The Brick Breaker profile also assigns material inclusive time to nested-call dispatch and frame preparation; heap allocation/free and GC are visible in exclusive samples. This points to report/source-location materialization, child-call/frame setup, and allocation pressure as optimization candidates, not just the register-root/dispatch work already addressed by OGM-109.

`VCRUNTIME140!_NLG_Return2` appeared in samples (3.99% exclusive in no-op, 8.14% in Brick Breaker, and 17.56% in a higher-frequency arithmetic capture). Its attribution varied by workload and sampling configuration; it is not an Ogma function and is not accepted as a direct optimization target without independent profiler validation. The temporary profiling driver was removed after capture. Raw `.sleepy` files remain in the profiling machine's `%TEMP%\ogma-profiler-investigation` directory and are not committed.

These captures are microbench/consumer script-runtime profiles, not a whole-game profile. They exclude physics stepping, ECS synchronization, rendering, GPU work, input polling and presentation. No whole-game FPS claim is made. The host-batch historical comparison predates OGM-108 and is deliberately not attributed to OGM-109.


### Follow-up — opt out of unused report source-location materialization

The CPU sample profiles above identified `ExecutionState::report -> FunctionImage::location` as a large fixed cost. A completed invocation retained only the function image and byte offset during dispatch, but `report()` then resolved the source-map entry, located its source-file descriptor, scanned lexical-scope and variable-location ranges, and cloned all metadata into `ExecutionReport.last_location`. Consumers that inspect only completion paid this cost anyway.

The follow-up adds `ExecutionOptions.capture_last_location` and the corresponding embedding `ExecutionRequest.capture_last_location`. Both default to `true`, preserving the existing public behavior. Setting the option to `false` omits only the report's `last_location` snapshot. It does **not** disable debugger stop/exception location resolution, host callback `HostCallContext::call_site()`, or explicit `ExecutableModule::source_location()` lookups. Regression tests exercise all three contracts with report capture disabled.

The Brick Breaker `OgmaScriptEngine::call_hook()` consumer now disables report location capture because it forwards only `report.completion` to its completion handler. The one-time top-level Program evaluation still uses the default diagnostic report.

#### Paired no-op microbenchmark

Three independent Criterion rounds measured the same loaded callable with default report capture and with `capture_last_location = false` in one benchmark harness. Each round used 1 s warm-up, 2 s measurement target and 30 samples.

| Variant | Round 1 point estimate (us) | Round 2 (us) | Round 3 (us) | Mean of round estimates (us) | Outer 95% CI (us) |
|---|---:|---:|---:|---:|---:|
| Default — include `last_location` | 3.2380 | 3.0944 | 3.2409 | 3.1911 | 2.9918–3.4089 |
| Skip report `last_location` | 0.9902 | 1.4743 | 1.0556 | 1.1734 | 0.9519–1.6489 |

The point-estimate ratio is approximately **2.72x** in favor of skipping report location materialization. The outer intervals do not overlap across these three runs. Round 2 of the opt-out variant was noisier than the other rounds; the table therefore preserves all three estimates rather than dropping the slow round.

Reproduce from `rust-brick-breaker/`:

```powershell
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-report-location-micro-r1 --noplot cached_callable_noop
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-report-location-micro-r2 --noplot cached_callable_noop
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-report-location-micro-r3 --noplot cached_callable_noop
```

#### Consumer validation

The actual `OgmaScriptEngine::call_hook()` path was benchmarked in three independent rounds with the new setting enabled. QuickJS controls were measured in the same run. The previous OGM-109 final consumer means are included as a reference, but these new rounds are not a paired clean-base A/B; their confidence ranges overlap the previous results.

| Workload | Round 1 (us) | Round 2 (us) | Round 3 (us) | Mean (us) | Outer 95% CI (us) | Previous OGM-109 mean (us) |
|---|---:|---:|---:|---:|---:|---:|
| Ogma no-op lifecycle hook | 14.112 | 12.730 | 12.712 | 13.185 | 10.830–16.252 | 14.460 |
| QuickJS no-op lifecycle hook (control) | 0.1603 | 0.1557 | 0.1528 | 0.1563 | 0.1476–0.1660 | 0.143 |
| Ogma Brick Breaker steady update | 54.344 | 58.237 | 49.078 | 53.886 | 42.840–66.166 | 52.442 |
| QuickJS Brick Breaker steady update (control) | 0.9427 | 1.1205 | 0.8792 | 0.9808 | 0.8405–1.1847 | 0.867 |

The consumer measurements do not establish a statistically reliable end-to-end speedup or regression relative to the previous OGM-109 runs: the intervals overlap substantially, and some rounds show elevated sample variance. The paired microbenchmark isolates the report-materialization cost more directly. These results do not imply whole-game FPS or frame-budget guarantees.

Reproduce from `rust-brick-breaker/`:

```powershell
cargo bench --bench runtime --locked --offline -- --save-baseline ogm109-report-location-consumer-r1 --noplot "noop_hook_update|brick_breaker_steady_update"
cargo bench --bench runtime --locked --offline -- --save-baseline ogm109-report-location-consumer-r2 --noplot "noop_hook_update|brick_breaker_steady_update"
cargo bench --bench runtime --locked --offline -- --save-baseline ogm109-report-location-consumer-r3 --noplot "noop_hook_update|brick_breaker_steady_update"
```

### Follow-up — lazy host callback source-location materialization

The host-call CPU path previously constructed `InstructionLocation` eagerly whenever a JavaScript function entered a registered host function or host capability. This work could include source-map lookup, file/scope/variable metadata scans and JSON cloning, even when the callback never inspected `HostCallContext::call_site()`.

`HostCallContext` now retains a borrowed `FunctionImage` plus the verified instruction offset and a `std::cell::OnceCell<Option<InstructionLocation>>`. The public `call_site(&self) -> Option<&InstructionLocation>` API is unchanged:
- callbacks that never call `call_site()` perform no source-location lookup or metadata cloning;
- the first call resolves and caches the location;
- repeated calls return the same cached reference;
- callbacks invoked without an active JavaScript call site continue to receive `None`.

The VM regression test `rust_host_callback_receives_verified_typescript_call_site_metadata` calls `call_site()` twice and checks pointer identity, in addition to checking the original TypeScript metadata. Debugger events and execution-report locations use independent paths and are not affected.

#### Registered host callback microbenchmark

The benchmark host validates its token and argument but intentionally does not inspect `call_site()`, making it representative of callbacks that do not need source diagnostics. Three independent Criterion rounds compared the eager implementation with lazy resolution. Each round used 1 s warm-up, a 2 s measurement target and 30 samples. Point estimates below are Criterion mean estimates in microseconds; the outer interval spans the low/high 95% bounds of the three separate rounds.

| Variant | Before rounds (us) | Before mean (us) | Before outer 95% CI (us) | After rounds (us) | After mean (us) | After outer 95% CI (us) | Point-estimate ratio |
|---|---|---:|---:|---|---:|---:|---:|
| Default report capture | 8.7798 / 9.8077 / 8.2782 | 8.9552 | 8.0695–10.8230 | 5.7035 / 5.5072 / 5.4619 | 5.5575 | 5.2480–6.1134 | **1.61x** |
| `capture_last_location = false` | 5.3757 / 5.8056 / 5.2329 | 5.4714 | 5.0686–6.0721 | 2.0519 / 1.9588 / 2.4659 | 2.1589 | 1.8914–2.6554 | **2.53x** |

Both comparisons show non-overlapping outer ranges across the three rounds. The no-report-location variant benefits from both optimizations: skipping report snapshot materialization and avoiding host-call source metadata when the callback does not ask for it. Do not attribute the whole improvement to the `OnceCell` change alone; the default-report-capture row isolates the lazy host call-site change more directly.

Reproduce from `rust-brick-breaker/`:

```powershell
cargo bench --bench portable_interpreter --locked -- --save-baseline ogm109-host-site-before-r1 --noplot registered_host_callback
cargo bench --bench portable_interpreter --locked -- --save-baseline ogm109-host-site-before-r2 --noplot registered_host_callback
cargo bench --bench portable_interpreter --locked -- --save-baseline ogm109-host-site-before-r3 --noplot registered_host_callback
cargo bench --bench portable_interpreter --locked -- --save-baseline ogm109-host-site-after-r1 --noplot registered_host_callback
cargo bench --bench portable_interpreter --locked -- --save-baseline ogm109-host-site-after-r2 --noplot registered_host_callback
cargo bench --bench portable_interpreter --locked -- --save-baseline ogm109-host-site-after-r3 --noplot registered_host_callback
```

#### Brick Breaker consumer validation

The real `OgmaScriptEngine::call_hook()` path and the pinned Brick Breaker steady-update benchmark were run with QuickJS controls in the same Criterion harness. The before rounds were recorded after the report-location opt-out and before lazy host call-site resolution; the after rounds include both optimizations.

| Workload | Before rounds (us) | Before mean (us) | Before outer 95% CI (us) | After rounds (us) | After mean (us) | After outer 95% CI (us) |
|---|---|---:|---:|---|---:|---:|
| Ogma no-op lifecycle hook | 14.345 / 13.221 / 12.470 | 13.345 | 10.594–17.551 | 14.918 / 13.849 / 15.664 | 14.811 | 11.699–18.872 |
| Ogma Brick Breaker steady update | 53.467 / 58.605 / 47.685 | 53.253 | 43.689–64.910 | 37.062 / 34.608 / 44.242 | 38.637 | 31.221–52.062 |
| QuickJS no-op lifecycle hook (after control) | — | — | — | 0.164 / 0.170 / 0.160 | 0.165 | 0.156–0.175 |
| QuickJS Brick Breaker steady update (after control) | — | — | — | 0.947 / 0.976 / 1.112 | 1.012 | 0.922–1.173 |

The Brick Breaker point estimate is about **27.5% lower** after the change (approximately **1.38x**), while the Ogma no-op hook shows no point-estimate improvement. The outer confidence ranges for the Brick Breaker before/after runs still overlap, so this consumer result is encouraging but **not statistically conclusive** as an end-to-end speedup. The isolated host-callback microbenchmark provides the clearer evidence for the lazy lookup optimization. These measurements are runtime script benchmarks, not whole-game FPS or frame-budget guarantees.

Reproduce from `rust-brick-breaker/`:

```powershell
cargo bench --bench runtime --locked -- --save-baseline ogm109-lazy-host-consumer-r1 --noplot "noop_hook_update|brick_breaker_steady_update"
cargo bench --bench runtime --locked -- --save-baseline ogm109-lazy-host-consumer-r2 --noplot "noop_hook_update|brick_breaker_steady_update"
cargo bench --bench runtime --locked -- --save-baseline ogm109-lazy-host-consumer-r3 --noplot "noop_hook_update|brick_breaker_steady_update"
```

### Follow-up — avoid clearing initially empty VM register roots

`VmFrame::new()` previously iterated over every register after `scope_reserve_root_slots()` and called `scope_clear_root()` for `Uninitialized`, `Cell` and `Token` registers. The scope API already initializes every reserved fixed slot to `ScopeRoot::EMPTY`. Those calls repeated scope/bounds validation and rewrote empty slots without changing the root set.

The frame setup now visits only the verified entry-register window (parameters followed by captures). It publishes `RegisterValue::Value` entries through `scope_set_root()`; `Cell` captures remain reachable through the already-rooted activation environment, and all non-entry registers stay empty until `write_register()` publishes a value. The heap API and bytecode format are unchanged. This relies on the existing `scope_reserve_root_slots()` contract that fixed slots are initialized to `EMPTY`.

#### Isolated wide-frame benchmark

The benchmark fixture adds a nested function with 32 local registers and compares the same invocation with report-location capture disabled. This keeps source-location materialization out of the latency being used to inspect frame initialization. Six independent Criterion rounds per variant used 1 s warm-up, 2 s measurement target and 30 samples. Values are means of Criterion's per-round `mean.point_estimate`; outer ranges span the low/high bounds of the individual 95% confidence intervals and are **not pooled confidence intervals**.

| Workload | Before rounds (us) | Before mean (us) | Before outer 95% CI (us) | After rounds (us) | After mean (us) | After outer 95% CI (us) |
|---|---|---:|---:|---|---:|---:|
| Nested wide frame, no last-location report | 37.224 / 34.719 / 50.473 / 41.055 / 45.935 / 36.655 | 41.010 | 33.170–59.540 | 38.299 / 36.866 / 40.114 / 39.288 / 37.592 / 43.227 | 39.231 | 34.847–46.319 |
| Nested JavaScript call, default report | 12.679 / 12.769 / 10.045 | 11.831 | 9.480–13.807 | 10.676 / 9.722 / 10.211 | 10.203 | 9.269–11.157 |

The wide-frame point estimate is **4.3% lower**; the default nested-call point estimate is **13.8% lower**. Both before/after outer ranges overlap, so neither result establishes a statistically conclusive latency improvement. The six wide-frame rounds also show substantial background variance; do not present the point-estimate deltas as guaranteed gains.

#### Brick Breaker consumer validation

The existing consumer harness was run in three rounds after this change. Ogma no-op lifecycle hook was 14.811 → 16.934 us (outer 95% CI 11.699–18.872 before, 13.100–23.768 after); steady update was 38.637 → 39.618 us (31.221–52.062 before, 32.117–50.010 after). The intervals overlap, and the no-op point estimate moved in the adverse direction. QuickJS controls in the after runs averaged 0.181 us for the no-op hook and 1.143 us for steady update; the runs also showed outliers. Consequently this consumer series does **not** demonstrate a reliable end-to-end speedup or a material regression.

The implementation removes redundant root-slot operations based on the heap's existing invariant, but the current measurements do not meet the issue's statistical-improvement acceptance criterion. No FPS or general interpreter-performance claim is made.

Reproduce from `rust-brick-breaker/`:

```powershell
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-wide-no-location-before-r1 --noplot "nested_javascript_call|nested_wide_frame_call_without_last_location"
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-wide-no-location-before-r2 --noplot "nested_javascript_call|nested_wide_frame_call_without_last_location"
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-wide-no-location-before-r3 --noplot "nested_javascript_call|nested_wide_frame_call_without_last_location"
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-wide-no-location-after-r1 --noplot "nested_javascript_call|nested_wide_frame_call_without_last_location"
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-wide-no-location-after-r2 --noplot "nested_javascript_call|nested_wide_frame_call_without_last_location"
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-wide-no-location-after-r3 --noplot "nested_javascript_call|nested_wide_frame_call_without_last_location"
```

The additional rounds 4–6 for the wide-frame case were captured as `ogm109-wide-no-location-before-r4..r6` and `ogm109-wide-no-location-after-r4..r6` using the same 2 s / 30 sample group configuration.

### Follow-up — lazily index per-function source maps

The CPU profiles showed `FunctionImage::location()` repeatedly scanning the source-map location array for the current byte offset, scanning the file table by ID, filtering lexical-scope and variable-location records by range, and parsing code-generation metadata. The result then cloned the selected JSON values into the public `InstructionLocation` snapshot.

The new `FunctionSourceMapIndex` builds a per-function lookup index on the first actual `location()` request and retains it in `std::cell::OnceCell`. It indexes verified instruction offsets to source-map record and file-array positions, groups adjacent lexical-scope / variable-location records with equal ranges, and caches code-generation ID/version strings. It preserves the original record order, so it does not assume that source-map location records are sorted by byte offset. The regression test `source_location_lookup_handles_permuted_source_map_records` reverses the location records and compares every resolved source record, file, lexical scope and variable location against the original linear lookup behavior.

The index is lazy by design: loading a module or invoking a hot path that never requests a source location does not build per-instruction index storage or scan its source-map tables. The returned `InstructionLocation` remains an owned snapshot; matching JSON values are still cloned as required by the existing API. The optimization removes repeated searches, not the public snapshot's ownership cost.

#### Paired portable-interpreter microbenchmarks

Three independent before/after Criterion rounds used the same benchmark filter, optimized profile, 1 s warm-up, 2 s measurement target and 30 samples per benchmark. Before rounds were collected before source-map indexing; after rounds include the lazy index. Point estimates and confidence bounds below use Criterion's `mean.point_estimate` and its per-round 95% confidence interval. The outer CI spans the lowest lower bound and highest upper bound across the three independent rounds; it is not a pooled interval. p50/p95/p99 are calculated from 90 normalized Criterion sample means per variant (30 per round, each sample's elapsed time divided by its iteration count), not individual invocation traces.

| Workload | Before rounds (us) | Before mean (us) | Before outer 95% CI (us) | Before p50 / p95 / p99 (us) | After rounds (us) | After mean (us) | After outer 95% CI (us) | After p50 / p95 / p99 (us) |
|---|---|---:|---:|---:|---|---:|---:|---:|
| No-op callable, default report location | 2.9682 / 3.0402 / 2.8834 | 2.9639 | 2.8345–3.1689 | 2.8469 / 3.5571 / 3.6936 | 2.3540 / 2.5797 / 2.4052 | 2.4463 | 2.2290–2.7473 | 2.2639 / 3.3737 / 3.7822 |
| No-op callable, report location disabled | 0.9590 / 1.2195 / 0.9985 | 1.0590 | 0.9369–1.2955 | 0.9875 / 1.4429 / 1.6204 | 1.2037 / 1.0754 / 0.9947 | 1.0913 | 0.9511–1.2729 | 1.0444 / 1.4685 / 1.6347 |
| Nested wide-frame call, default report location | 39.5472 / 34.4965 / 31.2678 | 35.1038 | 30.7791–42.5644 | 33.2535 / 44.9866 / 60.6220 | 32.0542 / 34.4174 / 33.6377 | 33.3698 | 30.9108–35.6886 | 31.7894 / 40.1265 / 45.9344 |
| Nested wide-frame call, report location disabled | 29.2022 / 35.1022 / 29.5537 | 31.2860 | 27.8107–39.2003 | 29.1658 / 42.3564 / 63.7300 | 28.9115 / 30.9282 / 39.3766 | 33.0721 | 28.1601–43.8907 | 30.7176 / 51.2930 / 66.5265 |

The default-report no-op case improved by **17.5%** by the arithmetic mean of the three round point estimates. Its before/after outer 95% intervals do not overlap, providing the clearest evidence that repeated report-location resolution was a material hot-path cost. The no-location no-op control moved by +3.1%, but its broad before/after intervals overlap substantially; the lazy index therefore does not show a statistically established regression in the path that does not request location metadata. The nested wide-frame cases are noisy and their outer intervals overlap; their point-estimate changes (−4.9% with report location, +5.7% without) are not evidence of a reliable improvement or regression.

The source-map optimization is retained for the isolated no-op report path result. It is not presented as a measured whole-game or general nested-call speedup. Debugger, explicit source-location and host call-site behavior remain covered by the existing regression suite.

Reproduce from `rust-brick-breaker/`:

```powershell
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-location-before-r1 --noplot "cached_callable_noop|nested_wide_frame_call"
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-location-before-r2 --noplot "cached_callable_noop|nested_wide_frame_call"
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-location-before-r3 --noplot "cached_callable_noop|nested_wide_frame_call"
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-location-after-r1 --noplot "cached_callable_noop|nested_wide_frame_call"
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-location-after-r2 --noplot "cached_callable_noop|nested_wide_frame_call"
cargo bench --bench portable_interpreter --locked --offline -- --save-baseline ogm109-location-after-r3 --noplot "cached_callable_noop|nested_wide_frame_call"
```

All six baseline directories and their `sample.json` / `estimates.json` files are retained under `target/criterion/` for this experiment; these local measurement artifacts are not committed.

### Environment

| Item | Value |
|---|---|
| OS | Windows 11 IoT Enterprise LTSC, build 26100 |
| CPU | AMD Ryzen 5 5600H with Radeon Graphics, 6 cores / 12 logical processors |
| Rust target | `x86_64-pc-windows-msvc` |
| Rust compiler | `rustc 1.100.0 (0ef1bc386 2026-11-09)` |
| Cargo | `cargo 1.100.0 (3acc79c0c 2026-11-05)` |
| Criterion | 0.8.2 |
| Profile/settings | Optimized Release; 1 s warm-up; 2 s measurement target; 30 samples |
| Ogma base commit | `f9a1007` (`origin/dev` at branch creation) |
| CGE base commit | `56ed954` (`origin/dev` at branch creation) |

All timings are machine-specific. The benchmark code and report belong to `cge-experiments`; interpreter/runtime implementation belongs to the separate `ogma` repository.

## OGM-100 process-memory acceptance evidence and decision (2026-12-08)

The earlier report explicitly lacked a process RSS / peak-working-set A/B. This section adds a reproducible Windows process-level comparison for the current Brick Breaker consumer integration. Raw per-process observations are committed in evidence/ogm100-memory-footprint-windows-2026-12-08.json.

### Method

- The probe is examples/memory_footprint_probe.rs; the Windows sampler is scripts/measure_memory_footprint.ps1.
- Build the same optimized consumer executable and run each backend in a fresh process:

      cargo build --release --example memory_footprint_probe --locked --offline
      .\scripts\measure_memory_footprint.ps1 -Rounds 3

- Each process uses the same assets/game.js, the same ScriptRuntime host-facing lifecycle/update API, a 32,768-entry audio queue, the same initial entity map and a 1/60-second fixed update. It initializes the game, sends one Space press, executes 10,000 update calls, drains/applies entity position and destroy commands, and holds the live runtime for five seconds while the parent samples process counters.
- The parent captures baseline WorkingSet64 and PrivateMemorySize64 before runtime construction, Windows Process.PeakWorkingSet64 (the process peak since launch), current PrivateMemorySize64 at the READY marker, PeakPagedMemorySize64, and a 10 ms sampled maximum after READY. The OS peak properties include startup/initialization; the sampled maximum is explicitly only the post-READY hold interval.
- Three independent fresh processes were run per backend. All six returned exit code 0 and reported 44 initialized entities. No renderer, GPU, Jolt stepping, Flecs world or presentation loop is involved.

### Results

Values are MiB (bytes divided by 1,048,576). Each cell lists the three independent process runs; medians are calculated across those three observations, without treating them as Criterion confidence intervals.

| Process metric | QuickJS runs | QuickJS median | Ogma runs | Ogma median |
|---|---:|---:|---:|---:|
| Baseline working set before runtime creation | 4.430 / 4.430 / 4.438 | 4.430 | 4.426 / 4.434 / 4.430 | 4.430 |
| Peak working set since process launch | 6.055 / 6.070 / 6.051 | 6.055 | 103.582 / 103.961 / 103.305 | 103.582 |
| Maximum sampled working set after READY | 6.055 / 6.059 / 6.051 | 6.055 | 70.105 / 70.617 / 70.184 | 70.184 |
| Private bytes at READY | 1.895 / 1.898 / 1.883 | 1.895 | 67.270 / 67.574 / 67.191 | 67.270 |
| Peak paged memory since process launch | 1.914 / 1.973 / 1.902 | 1.914 | 101.312 / 101.656 / 101.090 | 101.312 |

For this consumer path, Ogma's median process peak working set is about **17.1×** the QuickJS result, and private bytes at READY are about **35.5×**. Baseline process working sets are effectively equal. Windows' process-level peak working set is the principal resident-memory measure here; PeakPagedMemorySize64 is reported separately as the process peak paged-memory counter and is not relabelled as RSS or runtime heap. The lower post-READY sampled working-set maximum for Ogma does not override the larger process peak: the OS peak counter includes short-lived peaks during Ogma's source parse/compile/verify/load phase that a later 10 ms sample can miss.

### Interpretation and limits

This is an end-to-end **consumer process** measurement for the current integration. OgmaScriptEngine::from_source parses and compiles the pinned JavaScript to verified OGMB in-process before running the game. Consequently, the Ogma process footprint includes the OXC frontend/compiler and startup allocations as well as OGMB/runtime/host state; QuickJS does not execute that Ogma frontend. The result is valid evidence for the current source-at-launch consumer path, but it is **not** an isolated measurement of the interpreter's managed heap and must not be generalized to a consumer that compiles OGMB ahead of time and only loads the artifact. That precompiled-artifact process-memory A/B has not been measured. Runtime heap-budget accounting, allocator-requested-byte observations and capacity-release tests remain separate metrics; they are not numerically interchangeable with Windows private bytes or working set.

### Evidence-based M2 decision

**Conditional Go for the bounded interpreter-only Brick Breaker pilot; No-Go for replacing QuickJS-NG as the general or production runtime on the current evidence.**

The conditional pilot result is supported by the deterministic headless game tests, the selectable QuickJS reference backend, the supported TypeScript compile path, and a recorded desktop smoke that confirmed Ogma startup, initialization and clean shutdown. The desktop smoke did not visually inspect or manually play through every gameplay state; the deterministic headless tests remain the parity gate for launch, paddle input, collisions/brick scoring, lives, victory, game-over and restart.

The constraint is substantive, not cosmetic: final Ogma Brick Breaker steady-update latency is about 60× the QuickJS control, the generic 256-position host batch remains a serious scalability limitation, and the current source-at-launch consumer has materially higher process memory. The sample game remains runnable and testable on Ogma, but this evidence does not justify removing the QuickJS reference or claiming general ECMAScript/runtime parity. A production replacement decision requires, at minimum, a separate precompiled-OGMB process-memory run, work on the memory/startup footprint and large host-batch path, and interactive gameplay inspection beyond the startup/initialization/clean-shutdown smoke.

## OGM-100 process-memory acceptance evidence and decision (2026-12-08)

The earlier report explicitly lacked a process RSS / peak-working-set A/B. This section adds a reproducible Windows process-level comparison for the current Brick Breaker consumer integration. Raw per-process observations are committed in evidence/ogm100-memory-footprint-windows-2026-12-08.json.

### Method

- The probe is examples/memory_footprint_probe.rs; the Windows sampler is scripts/measure_memory_footprint.ps1.
- Build the same optimized consumer executable and run each backend in a fresh process:

      cargo build --release --example memory_footprint_probe --locked --offline
      .\scripts\measure_memory_footprint.ps1 -Rounds 3

- Each process uses the same assets/game.js, the same ScriptRuntime host-facing lifecycle/update API, a 32,768-entry audio queue, the same initial entity map and a 1/60-second fixed update. It initializes the game, sends one Space press, executes 10,000 update calls, drains/applies entity position and destroy commands, and holds the live runtime for five seconds while the parent samples process counters.
- The parent captures baseline WorkingSet64 and PrivateMemorySize64 before runtime construction, Windows Process.PeakWorkingSet64 (the process peak since launch), current PrivateMemorySize64 at the READY marker, PeakPagedMemorySize64, and a 10 ms sampled maximum after READY. The OS peak properties include startup/initialization; the sampled maximum is explicitly only the post-READY hold interval.
- Three independent fresh processes were run per backend. All six returned exit code 0 and reported 44 initialized entities. No renderer, GPU, Jolt stepping, Flecs world or presentation loop is involved.

### Results

Values are MiB (bytes divided by 1,048,576). Each cell lists the three independent process runs; medians are calculated across those three observations, without treating them as Criterion confidence intervals.

| Process metric | QuickJS runs | QuickJS median | Ogma runs | Ogma median |
|---|---:|---:|---:|---:|
| Baseline working set before runtime creation | 4.430 / 4.430 / 4.438 | 4.430 | 4.426 / 4.434 / 4.430 | 4.430 |
| Peak working set since process launch | 6.055 / 6.070 / 6.051 | 6.055 | 103.582 / 103.961 / 103.305 | 103.582 |
| Maximum sampled working set after READY | 6.055 / 6.059 / 6.051 | 6.055 | 70.105 / 70.617 / 70.184 | 70.184 |
| Private bytes at READY | 1.895 / 1.898 / 1.883 | 1.895 | 67.270 / 67.574 / 67.191 | 67.270 |
| Peak paged memory since process launch | 1.914 / 1.973 / 1.902 | 1.914 | 101.312 / 101.656 / 101.090 | 101.312 |

For this consumer path, Ogma's median process peak working set is about **17.1×** the QuickJS result, and private bytes at READY are about **35.5×**. Baseline process working sets are effectively equal. Windows' process-level peak working set is the principal resident-memory measure here; PeakPagedMemorySize64 is reported separately as the process peak paged-memory counter and is not relabelled as RSS or runtime heap. The lower post-READY sampled working-set maximum for Ogma does not override the larger process peak: the OS peak counter includes short-lived peaks during Ogma's source parse/compile/verify/load phase that a later 10 ms sample can miss.

### Interpretation and limits

This is an end-to-end **consumer process** measurement for the current integration. OgmaScriptEngine::from_source parses and compiles the pinned JavaScript to verified OGMB in-process before running the game. Consequently, the Ogma process footprint includes the OXC frontend/compiler and startup allocations as well as OGMB/runtime/host state; QuickJS does not execute that Ogma frontend. The result is valid evidence for the current source-at-launch consumer path, but it is **not** an isolated measurement of the interpreter's managed heap and must not be generalized to a consumer that compiles OGMB ahead of time and only loads the artifact. That precompiled-artifact process-memory A/B has not been measured. Runtime heap-budget accounting, allocator-requested-byte observations and capacity-release tests remain separate metrics; they are not numerically interchangeable with Windows private bytes or working set.

### Evidence-based M2 decision

**Conditional Go for the bounded interpreter-only Brick Breaker pilot; No-Go for replacing QuickJS-NG as the general or production runtime on the current evidence.**

The conditional pilot result is supported by the deterministic headless game tests, the selectable QuickJS reference backend, the supported TypeScript compile path, and a recorded desktop smoke that confirmed Ogma startup, initialization and clean shutdown. The desktop smoke did not visually inspect or manually play through every gameplay state; the deterministic headless tests remain the parity gate for launch, paddle input, collisions/brick scoring, lives, victory, game-over and restart.

The constraint is substantive, not cosmetic: final Ogma Brick Breaker steady-update latency is about 60× the QuickJS control, the generic 256-position host batch remains a serious scalability limitation, and the current source-at-launch consumer has materially higher process memory. The sample game remains runnable and testable on Ogma, but this evidence does not justify removing the QuickJS reference or claiming general ECMAScript/runtime parity. A production replacement decision requires, at minimum, a separate precompiled-OGMB process-memory run, work on the memory/startup footprint and large host-batch path, and interactive gameplay inspection beyond the startup/initialization/clean-shutdown smoke.

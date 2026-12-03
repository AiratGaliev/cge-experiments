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

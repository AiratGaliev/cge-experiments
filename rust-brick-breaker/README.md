# Codogma Native 2D Runtime — CGE Experiments

A minimal, scripting-first native 2D engine vertical slice. It uses Rust and focused native libraries for platform, rendering, ECS, physics and audio. The sample game is authored in TypeScript; QuickJS-NG remains the default/reference backend, and an experimental Ogma backend can be selected for the OGM-100 consumer pilot.

**Brick Breaker is the sample game, not the engine implementation.** Its entities, game rules, collision reactions, score, lives, victory/game-over states and restart flow live in `scripts/game.ts`. Rust provides reusable runtime services and does not contain Brick Breaker-specific gameplay.

This experiment is intentionally independent of the production Codogma Engine repository. It is a technical foundation study, not a Cocos Creator 4 replacement or a production-ready engine.

## What this slice provides

- **winit 0.30** — native window, event loop, physical keyboard events, focus and resize lifecycle.
- **gilrs 0.11** — optional gamepad input with hot-plug handling; keyboard input remains available when no controller is connected.
- **wgpu 30** — native GPU surface and a small 2D pipeline for colored rectangles, circles and bitmap text. The virtual world keeps a 4:3 aspect ratio; wider and taller windows are letterboxed instead of stretching game geometry.
- **Flecs** — runtime entities/components, structural updates and physics-to-transform synchronization.
- **Jolt Physics 5.6** through `oxijolt 1.5.0` — native rigid-body simulation with a planar XY adapter, box/sphere cross-section colliders, fixed-step collision substeps, contact events and linear-cast CCD.
- **miniaudio** through `maudio` — native playback device and a bounded lock-free PCM queue.
- **QuickJS-NG** through `rquickjs` — default embedded JavaScript backend and reference implementation.
- **Ogma** through the sibling `ogma` workspace — selectable experimental JavaScript/TypeScript backend; the current compatibility claim is limited to the pinned Brick Breaker workload and its tested subset.
- **TypeScript 5.9.3** — the source language for the complete Brick Breaker sample. Node.js is only used to typecheck, compile and test it.

## Runtime architecture

```text
winit window / keyboard / OS events
gilrs gamepad polling
                |
                v
         Rust Runtime loop
        fixed-step scheduling
                |
                v
       ScriptRuntime backend <-------- assets/game.js
       QuickJS-NG (default) / Ogma pilot
                |                       compiled from
          typed Host API                scripts/game.ts
                |
        queued runtime commands
          /       |        \
         v        v         v
     Flecs ECS  Jolt Physics  miniaudio
         |        |         ^
         |   collision      |
         |     events       |
         |        |         |
         +--------+-----> ScriptRuntime game rules
         |
         +---- render data ----> wgpu pipeline
```

The runtime owns the winit event loop and native resources. JavaScript never receives raw Rust pointers, Flecs handles, Jolt BodyIds, gilrs device handles or wgpu resources. Host bindings decode typed JavaScript values, while native ECS, physics and audio boundaries validate their inputs before applying them. Structural and physics commands are queued and applied outside the Jolt step.

Physics-to-ECS synchronization uses Jolt's bulk active-body pose readout plus one-shot deactivation events, rather than polling every body after every fixed step. Static and sleeping bodies remain cached; a body that falls asleep is read once to preserve its final transform. Changed transforms are coalesced by runtime entity ID before Flecs synchronization. The sparse/dense ECS path is selected from that unique changed-body count. The readout API contains full 3D position and rotation data, while this experiment intentionally projects it to XY: its current body factory, script API, transform cache and renderer are still 2D. PhysicsExecutionMode also allows selecting a synchronous Jolt step or a worker pool; the default remains single-threaded because the current measurements do not show a consistent worker-pool advantage.

### TypeScript game lifecycle

The loaded script exposes `globalThis.game` with three hooks:

- `initialize(engine)` — create the game world and initialize gameplay.
- `update(engine)` — consume input, time and collision events; issue entity/physics/audio commands.
- `shutdown(engine)` — release game-owned resources when the runtime exits.

The runtime loads `assets/game.js` **at application startup** by default. It does not use `include_str!` or compile the game into the Rust executable. After editing `scripts/game.ts`, run `npm run build`; the next launch uses the new script without recompiling Rust. This is startup-time loading, not hot reload. The Ogma backend can also parse the pinned `.ts` source directly for the pilot, but the native default continues to use the generated `.js` file for parity with QuickJS-NG.

### Host API

Both backends receive the same global `engine` host object and emit the same native `RuntimeCommand` contract. Select the backend with `CGE_SCRIPT_BACKEND=quickjs` (default) or `CGE_SCRIPT_BACKEND=ogma`. The selection is process-wide for the game runtime.

| API | Current contract |
|---|---|
| `engine.entities` | Create rectangle/circle/text entities; set visual position/text; read physics-synchronized X/Y; destroy an entity. |
| `engine.physics` | Create box/circle bodies; set velocity/position; destroy a body; query the current frame's collision entity pairs. Repeated count and entity lookups are non-consuming within the frame. |
| `engine.input` | Query held and just-pressed keyboard keys plus gamepad connection, left-stick X, D-pad and South-button state. |
| `engine.time` | Read the current frame delta in seconds. |
| `engine.audio` | Queue a synthesized tone by frequency, duration and volume. `playTone()` returns `true` only when the complete tone fits in the bounded sample queue. |

Entity creation and body creation are separate operations: create the visual ECS entity first, then attach a physics body using its runtime entity ID. Destroying an entity through the entity API also destroys its attached physics body. The API deliberately exposes capabilities rather than implementation objects.

## Build and run

Run all commands from `rust-brick-breaker/`.

### Prerequisites

#### Windows x64

- Windows 10/11 x64.
- Visual Studio 2022 Build Tools with the Desktop development with C++ workload and Windows SDK.
- LLVM/Clang (`libclang` is required by the Flecs Rust binding's bindgen build step), CMake and Git available on PATH.
- Rust stable toolchain 1.100.0 or newer, with the MSVC target. The selectable Ogma backend uses the sibling `ogma` workspace, which currently declares Rust 1.100 as its minimum.
- Node.js 22.x and npm.
- A working GPU driver with a D3D12 or Vulkan-capable adapter.

#### Linux x64

- Ubuntu 24.04 or a compatible distribution.
- C/C++ compiler, linker, CMake, Ninja, pkg-config, Git and libclang development files, including X11 XTest (`libxtst-dev`).
- Desktop development libraries for winit's X11/Wayland backends, udev for gilrs, EGL/OpenGL, DRM/GBM, ALSA, PulseAudio and PipeWire. The CI workflow installs the corresponding Ubuntu packages.
- Rust stable toolchain 1.100.0 or newer.
- Node.js 22.x and npm.
- A working Vulkan or OpenGL-capable GPU driver and a desktop session for interactive execution.

SDL3 is not used or built. `winit` uses the X11 and Wayland backends on Linux; `gilrs` enumerates supported gamepads and gracefully degrades when no device is available. `oxijolt` uses its default SHA-256-verified native prebuilt for x86_64 Windows MSVC and Linux GNU; the crate's CMake/C++ source build is the fallback for unsupported targets, incompatible toolchains or offline builds. `maudio` uses pregenerated bindings for Windows x64 and Linux x64, so it does not require a second bindgen version.

### Install, validate, build and launch

```bash
npm ci
npm run typecheck
npm run build
npm test

cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
cargo build --locked
cargo run --locked
```

The committed `assets/game.js` is generated from `scripts/game.ts` by the pinned TypeScript compiler using the ES2020 target. Re-run `npm run build` whenever the TypeScript source changes.

To load another compiled JavaScript game without rebuilding the Rust executable, pass its path as the first argument or set `CGE_GAME_SCRIPT`:

```powershell
# QuickJS-NG remains the default.
$env:CGE_GAME_SCRIPT = "assets/another-game.js"
cargo run --locked

# Select the Ogma pilot backend.
$env:CGE_SCRIPT_BACKEND = "ogma"
cargo run --locked --release -- assets/game.js

# Ogma can also compile and run the TypeScript source directly.
cargo run --locked --release -- scripts/game.ts
```

## Sample game: Brick Breaker

- A / D or Left / Right Arrow — move the paddle.
- Space or Gamepad South — launch the ball; restart after Victory or Game Over.
- Gamepad Left Stick X or D-pad Left/Right — move the paddle.
- Escape — exit.

The TypeScript sample creates 36 bricks, walls, a paddle, a ball and HUD labels. Jolt produces contact events; the JavaScript game interprets those events, removes brick entities, awards score, tracks lives and chooses victory/game-over state. The Rust runtime has no Brick Breaker-specific collision roles, score counter or state machine.

## Current limitations

This is intentionally a small engine foundation, not Cocos Creator 4 feature parity. The Ogma backend is an experimental, consumer-validated subset rather than a general JavaScript runtime; consult the Ogma compatibility profile for its exact supported syntax and fail-closed exclusions. QuickJS-NG remains the default/reference. The bitmap font currently covers uppercase ASCII letters and digits. The virtual world uses a fixed 4:3 aspect ratio with letterboxing, not a general camera system. QuickJS currently has no per-hook execution deadline or explicit heap quota; scripts run on the main thread, so only trusted game scripts should be loaded because a runaway callback can block the runtime. It currently has no sprite/texture or asset importer, camera system, animation/tween system, audio asset decoding, UI toolkit, scene serialization/loader, prefab workflow, scripting debugger, hot reload, editor, package manager, save system, generalized input-actions/rebinding UI, controller profiles, networking, mobile/WASM target or distribution packaging.

The renderer currently supports colored rectangles, circles and a small built-in bitmap font. Audio currently exposes synthesized tones rather than loading sound assets. The physics facade exposes Jolt box and sphere shapes through a planar XY adapter. Jolt itself is a 3D solver: dynamic and kinematic bodies use its XY-plane degrees-of-freedom mask (translation X/Y and rotation Z), gravity has no Z component, and boxes have finite depth. Circle colliders use spheres whose XY cross-section is circular. Density remains expressed in kg/m² and is converted to an explicit Jolt mass using planar area; a dynamic body with zero density gets a 1 kg compatibility fallback. Jolt linear-cast motion quality backs the bullet flag. The default Jolt collision layers map static bodies to NON_MOVING and dynamic/kinematic bodies to MOVING: static-static pairs are filtered out while moving bodies collide with both layers. These are explicit limits of the first vertical slice, not implied future capabilities.

## Pinned stack and upstream provenance

| Technology | Pinned version | Role | License / source |
|---|---:|---|---|
| Rust | 1.100.0 CI/MSRV | Runtime and native integration, including the Ogma embedding backend | Apache-2.0 OR MIT |
| winit | 0.30.13 | Window, event loop and keyboard input | Apache-2.0 OR MIT |
| gilrs | 0.11.2 | Gamepad enumeration and input events | Apache-2.0 OR MIT |
| wgpu | 30.0.1 | GPU surface and 2D render pipeline | MIT OR Apache-2.0 |
| flecs_ecs | 0.2.2 | ECS entities, components and systems | MIT |
| oxijolt | 1.5.0+jolt-5.6.0 | Safe Rust API over Jolt Physics | MIT OR Apache-2.0 |
| oxijolt-sys | 1.5.0+jolt-5.6.0 | Native C bindings/build integration for Jolt 5.6 | MIT OR Apache-2.0 |
| Jolt Physics | 5.6.0, `e77f175595e64cb44218cc9d9d56fc365ad0e36a` | Native rigid-body simulation | MIT |
| joltc | `886e088675bae3a086f8318c7803f8ee962c2f2c` | C wrapper used by oxijolt-sys | MIT |
| maudio | 0.1.15 | Safe Rust API and playback device over miniaudio | MIT |
| miniaudio | 0.11.23 | Native audio engine embedded by maudio-sys | Unlicense OR MIT No Attribution |
| rquickjs | 0.14.0 | Rust bindings to QuickJS-NG | MIT |
| QuickJS-NG | commit `0fdea21ff1090084e91dad812b343d92e79ba9d9` | Default/reference embedded ES2020 JavaScript runtime | MIT |
| Ogma crates | workspace `0.1.0` via `../../ogma` path dependencies | Experimental TypeScript/JavaScript compiler, OGMB runtime and embedding backend for the pinned OGM-100 pilot | MIT |
| TypeScript | 5.9.3 | Game source language | Apache-2.0 |

The experimental Ogma dependencies intentionally use the sibling checkout layout: `cge-experiments/rust-brick-breaker/` and `ogma/` must be children of the same parent directory. GitHub Actions recreates this layout by checking out the consumer at `cge-experiments/` and Ogma at `ogma/`. Merge the OGM-100 Ogma implementation into `ogma/dev` before relying on consumer CI; the consumer manifest uses the sibling workspace source, not a crates.io release.

Physics binding: `oxijolt 1.5.0+jolt-5.6.0` is the safe Rust API; `oxijolt-sys` supplies generated bindings and the native build. The native Jolt source is pinned to [JoltPhysics commit `e77f175595e64cb44218cc9d9d56fc365ad0e36a`](https://github.com/jrouwe/JoltPhysics/commit/e77f175595e64cb44218cc9d9d56fc365ad0e36a), release 5.6.0. The C wrapper is pinned to [joltc commit `886e088675bae3a086f8318c7803f8ee962c2f2c`](https://github.com/amerkoleci/joltc/commit/886e088675bae3a086f8318c7803f8ee962c2f2c). On x86_64 Windows MSVC and Linux GNU, the default `prebuilt` feature downloads the matching checksum-verified static archive; unsupported or incompatible environments fall back to a CMake 3.20+ C++ source build.

QuickJS binding: `rquickjs 0.14.0` / `rquickjs-sys 0.14.0` vendors QuickJS-NG as a git submodule. The gitlink in the `rquickjs v0.14.0` tag resolves to [quickjs-ng/quickjs](https://github.com/quickjs-ng/quickjs/commit/0fdea21ff1090084e91dad812b343d92e79ba9d9). There is no Node.js runtime child process.

## Third-party licenses

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for dependency notices and upstream license references. The dependency crates and vendored native sources retain their original license files; this experiment does not copy or relicense their code.

Primary sources:

- [winit 0.30.13](https://docs.rs/winit/0.30.13/winit/)
- [gilrs 0.11.2](https://docs.rs/gilrs/0.11.2/gilrs/)
- [wgpu 30.0.1](https://docs.rs/wgpu/30.0.1/wgpu/)
- [Flecs Rust binding](https://docs.rs/flecs_ecs/0.2.2/flecs_ecs/)
- [oxijolt 1.5.0](https://docs.rs/oxijolt/1.5.0/oxijolt/)
- [oxijolt-sys 1.5.0](https://docs.rs/oxijolt-sys/1.5.0/oxijolt-sys/)
- [Jolt Physics 5.6.0 source revision](https://github.com/jrouwe/JoltPhysics/commit/e77f175595e64cb44218cc9d9d56fc365ad0e36a)
- [joltc source revision](https://github.com/amerkoleci/joltc/commit/886e088675bae3a086f8318c7803f8ee962c2f2c)
- [maudio 0.1.15](https://docs.rs/maudio/0.1.15/maudio/)
- [miniaudio upstream](https://github.com/mackron/miniaudio)
- [rquickjs 0.14.0](https://docs.rs/rquickjs/0.14.0/rquickjs/)
- [QuickJS-NG pinned revision](https://github.com/quickjs-ng/quickjs/commit/0fdea21ff1090084e91dad812b343d92e79ba9d9)
- [TypeScript 5.9.3](https://www.npmjs.com/package/typescript/v/5.9.3)

## Verification

The focused GitHub Actions workflow runs TypeScript typecheck/build/tests, generated-JavaScript consistency, Rust formatting, Clippy, Rust tests and native target compilation on Windows x64 and Linux x64. Hosted CI proves the build/test contract but not interactive GPU presentation or audible output on physical devices.

A local Windows x64 release smoke run selected an NVIDIA GeForce RTX 3060 Laptop GPU, initialized the native scene and exited through the Escape handler. No frame capture was available, so visual correctness and live interaction still require manual inspection; Linux desktop presentation/audio require their own smoke run.

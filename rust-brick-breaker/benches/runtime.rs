use std::{
    collections::{HashMap, HashSet},
    hint::black_box,
    sync::Arc,
    time::Duration,
};

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use crossbeam_queue::ArrayQueue;
use native_brick_breaker::{
    ecs::EcsWorld,
    input::GamepadState,
    physics::{PhysicsExecutionMode, PhysicsMaterial, PhysicsWorld, RigidBodyKind},
    scripting::{OgmaScriptEngine, RuntimeCommand, ScriptEngine},
};
use ogma_compiler::compile_to_bytecode;
use ogma_frontend::{ParseRequestOptions, SourceFile, parse};
use ogma_runtime::{Heap, HeapConfig, Value};
use oxc_allocator::Allocator;

const FIXED_STEP: f32 = 1.0 / 60.0;
const BENCH_AUDIO_CAPACITY: usize = 4096;
const COLOR: [f32; 4] = [0.8, 0.7, 0.4, 1.0];

fn audio_queue() -> Arc<ArrayQueue<f32>> {
    Arc::new(ArrayQueue::new(BENCH_AUDIO_CAPACITY))
}

fn host_api_source(positions_count: u32) -> String {
    let ids = (1..=positions_count)
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let output_values = vec!["0"; positions_count as usize * 2].join(", ");
    format!(
        r#"
            globalThis.game = {{
                ids: [{ids}],
                positions: [{output_values}],
                initialize: function() {{}},
                update: function(engine) {{
                    engine.entities.readPositions(this.ids, this.positions);
                    let sum = 0;
                    for (let index = 0; index < this.positions.length; index += 1) {{
                        sum += this.positions[index];
                    }}
                    for (let index = 0; index < 8; index += 1) {{
                        if (engine.input.isDown("A")) sum += 1;
                    }}
                    this.sum = sum + engine.time.deltaSeconds();
                }},
                shutdown: function() {{}}
            }};
        "#
    )
}

fn host_transfer_source(positions_count: u32) -> String {
    let ids = (1..=positions_count)
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let output_values = vec!["0"; positions_count as usize * 2].join(", ");
    format!(
        r#"
            globalThis.game = {{
                ids: [{ids}],
                positions: [{output_values}],
                initialize: function() {{}},
                update: function(engine) {{
                    engine.entities.readPositions(this.ids, this.positions);
                }},
                shutdown: function() {{}}
            }};
        "#
    )
}
const ARRAY_BENCH_PASSES: u32 = 4;

fn managed_array_source(element_count: u32, write_elements: bool) -> String {
    let initial_values = (0..element_count)
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let operation = if write_elements {
        "this.values[index] = index + pass;"
    } else {
        "sum += this.values[index];"
    };

    format!(
        r#"
            globalThis.game = {{
                values: [{initial_values}],
                checksum: 0,
                initialize: function() {{}},
                update: function() {{
                    let sum = 0;
                    for (let pass = 0; pass < {ARRAY_BENCH_PASSES}; pass += 1) {{
                        for (let index = 0; index < this.values.length; index += 1) {{
                            {operation}
                        }}
                    }}
                    this.checksum = sum;
                }},
                shutdown: function() {{}}
            }};
        "#
    )
}

fn initial_positions(commands: &[RuntimeCommand]) -> HashMap<u32, [f32; 2]> {
    let mut positions = HashMap::new();
    for command in commands {
        match command {
            RuntimeCommand::CreateRectangle {
                entity_id, x, y, ..
            }
            | RuntimeCommand::CreateCircle {
                entity_id, x, y, ..
            }
            | RuntimeCommand::CreateText {
                entity_id, x, y, ..
            } => {
                positions.insert(*entity_id, [*x, *y]);
            }
            _ => {}
        }
    }
    positions
}

fn bench_script(c: &mut Criterion) {
    let source = r#"
        globalThis.game = {
            frames: 0,
            initialize: function() {},
            update: function() { this.frames += 1; },
            shutdown: function() {}
        };
    "#;

    let mut quickjs = c.benchmark_group("scripting_quickjs");
    quickjs.warm_up_time(Duration::from_secs(1));
    quickjs.measurement_time(Duration::from_secs(2));
    quickjs.sample_size(30);
    let quickjs_queue = audio_queue();
    quickjs.bench_function("context_create_and_evaluate", |b| {
        b.iter(|| {
            black_box(
                ScriptEngine::from_source(black_box(source), Arc::clone(&quickjs_queue)).unwrap(),
            )
        });
    });
    let quickjs_script = ScriptEngine::from_source(source, Arc::clone(&quickjs_queue)).unwrap();
    quickjs_script.initialize().unwrap();
    quickjs.bench_function("noop_hook_update", |b| {
        b.iter(|| quickjs_script.update().unwrap());
    });
    drop(quickjs);

    let mut ogma = c.benchmark_group("scripting_ogma");
    ogma.warm_up_time(Duration::from_secs(1));
    ogma.measurement_time(Duration::from_secs(2));
    ogma.sample_size(30);
    let ogma_queue = audio_queue();
    ogma.bench_function("context_create_compile_load_and_evaluate", |b| {
        b.iter(|| {
            black_box(
                OgmaScriptEngine::from_source(black_box(source), Arc::clone(&ogma_queue)).unwrap(),
            )
        });
    });
    let mut ogma_script = OgmaScriptEngine::from_source(source, Arc::clone(&ogma_queue)).unwrap();
    ogma_script.initialize().unwrap();
    ogma.bench_function("noop_hook_update", |b| {
        b.iter(|| ogma_script.update().unwrap());
    });
    drop(ogma);

    let game_source = include_str!("../assets/game.js");
    let mut compile = c.benchmark_group("ogma_compile");
    compile.warm_up_time(Duration::from_secs(1));
    compile.measurement_time(Duration::from_secs(2));
    compile.sample_size(30);
    compile.bench_function("brick_breaker_parse_compile_verify", |b| {
        b.iter(|| {
            let allocator = Allocator::default();
            let source_file = SourceFile::new(
                "brick-breaker-bench",
                "memory:///brick-breaker-bench.js",
                None,
                game_source,
            )
            .expect("benchmark source file");
            let parsed = parse(&allocator, &source_file, ParseRequestOptions::default())
                .expect("pinned Brick Breaker JavaScript parses");
            black_box(
                compile_to_bytecode(&parsed)
                    .expect("pinned Brick Breaker JavaScript compiles and verifies"),
            );
        });
    });
    drop(compile);

    for (backend, is_ogma) in [("quickjs", false), ("ogma", true)] {
        let mut group = c.benchmark_group(format!("host_api_{backend}"));
        group.warm_up_time(Duration::from_secs(1));
        group.measurement_time(Duration::from_secs(2));
        group.sample_size(30);

        for positions_count in [16_u32, 64, 256] {
            let source = host_api_source(positions_count);
            let mut positions = (1..=positions_count)
                .map(|id| (id, [id as f32 * 0.5, id as f32 * -0.25]))
                .collect::<HashMap<_, _>>();
            let mut keys_down = HashSet::from([String::from("A")]);
            let mut keys_pressed = HashSet::new();
            let mut collisions = Vec::new();

            if is_ogma {
                let mut script = OgmaScriptEngine::from_source(&source, audio_queue()).unwrap();
                script.initialize().unwrap();
                black_box(script.drain_commands());
                group.throughput(Throughput::Elements(u64::from(positions_count)));
                group.bench_with_input(
                    BenchmarkId::new("batch_read_positions", positions_count),
                    &positions_count,
                    |b, _| {
                        b.iter(|| {
                            script
                                .update_frame(
                                    FIXED_STEP,
                                    &mut keys_down,
                                    &mut keys_pressed,
                                    GamepadState::default(),
                                    &mut positions,
                                    &mut collisions,
                                )
                                .unwrap();
                            black_box(script.drain_commands());
                        });
                    },
                );
            } else {
                let script = ScriptEngine::from_source(&source, audio_queue()).unwrap();
                script.initialize().unwrap();
                black_box(script.drain_commands());
                group.throughput(Throughput::Elements(u64::from(positions_count)));
                group.bench_with_input(
                    BenchmarkId::new("batch_read_positions", positions_count),
                    &positions_count,
                    |b, _| {
                        b.iter(|| {
                            script
                                .update_frame(
                                    FIXED_STEP,
                                    &mut keys_down,
                                    &mut keys_pressed,
                                    GamepadState::default(),
                                    &mut positions,
                                    &mut collisions,
                                )
                                .unwrap();
                            black_box(script.drain_commands());
                        });
                    },
                );
            }
        }
        drop(group);
    }

    // Isolate the readPositions host callback and its managed Array transfers.
    // The JS workload intentionally does not scan the output or call unrelated
    // input/time APIs, so the measured cost remains at the host/Array boundary.
    for (backend, is_ogma) in [("quickjs", false), ("ogma", true)] {
        let mut group = c.benchmark_group(format!("host_transfer_{backend}"));
        group.warm_up_time(Duration::from_secs(1));
        group.measurement_time(Duration::from_secs(2));
        group.sample_size(30);

        for positions_count in [16_u32, 64, 256, 1024] {
            let source = host_transfer_source(positions_count);
            let mut positions = (1..=positions_count)
                .map(|id| (id, [id as f32 * 0.5, id as f32 * -0.25]))
                .collect::<HashMap<_, _>>();
            let mut keys_down = HashSet::new();
            let mut keys_pressed = HashSet::new();
            let mut collisions = Vec::new();

            if is_ogma {
                let mut script = OgmaScriptEngine::from_source(&source, audio_queue()).unwrap();
                script.initialize().unwrap();
                black_box(script.drain_commands());
                group.throughput(Throughput::Elements(u64::from(positions_count)));
                group.bench_function(BenchmarkId::new("read_positions", positions_count), |b| {
                    b.iter(|| {
                        script
                            .update_frame(
                                FIXED_STEP,
                                &mut keys_down,
                                &mut keys_pressed,
                                GamepadState::default(),
                                &mut positions,
                                &mut collisions,
                            )
                            .unwrap();
                        black_box(script.drain_commands());
                    });
                });
            } else {
                let script = ScriptEngine::from_source(&source, audio_queue()).unwrap();
                script.initialize().unwrap();
                black_box(script.drain_commands());
                group.throughput(Throughput::Elements(u64::from(positions_count)));
                group.bench_function(BenchmarkId::new("read_positions", positions_count), |b| {
                    b.iter(|| {
                        script
                            .update_frame(
                                FIXED_STEP,
                                &mut keys_down,
                                &mut keys_pressed,
                                GamepadState::default(),
                                &mut positions,
                                &mut collisions,
                            )
                            .unwrap();
                        black_box(script.drain_commands());
                    });
                });
            }
        }
        drop(group);
    }
    // Isolate ordinary managed Array indexed access from the host callback and
    // frame handoff. The same JavaScript source and operation count are used
    // for both engines; compilation/initialization stays outside the timed loop.
    for (backend, is_ogma) in [("quickjs", false), ("ogma", true)] {
        let mut group = c.benchmark_group(format!("managed_array_{backend}"));
        group.warm_up_time(Duration::from_secs(1));
        group.measurement_time(Duration::from_secs(2));
        group.sample_size(30);

        for element_count in [16_u32, 64, 256, 1024] {
            for (operation, write_elements) in [("indexed_read", false), ("indexed_write", true)] {
                let source = managed_array_source(element_count, write_elements);
                group.throughput(Throughput::Elements(
                    u64::from(element_count) * u64::from(ARRAY_BENCH_PASSES),
                ));

                if is_ogma {
                    let mut script = OgmaScriptEngine::from_source(&source, audio_queue()).unwrap();
                    script.initialize().unwrap();
                    group.bench_function(BenchmarkId::new(operation, element_count), |b| {
                        b.iter(|| script.update().unwrap());
                    });
                } else {
                    let script = ScriptEngine::from_source(&source, audio_queue()).unwrap();
                    script.initialize().unwrap();
                    group.bench_function(BenchmarkId::new(operation, element_count), |b| {
                        b.iter(|| script.update().unwrap());
                    });
                }
            }
        }
        drop(group);
    }

    // Measure the public Runtime Heap API without VM dispatch, bytecode
    // execution, host callback or game-state lookup. Dense and sparse paths
    // are separate because they use distinct managed representations.
    for (storage, first_index) in [("dense", 0_u32), ("sparse", 1024_u32)] {
        let mut group = c.benchmark_group(format!("managed_array_heap_{storage}"));
        group.warm_up_time(Duration::from_secs(1));
        group.measurement_time(Duration::from_secs(2));
        group.sample_size(30);

        for element_count in [16_u32, 64, 256, 1024] {
            let mut heap = Heap::new(HeapConfig::default()).unwrap();
            let scope = heap.open_scope().unwrap();
            let array = heap.allocate_array().unwrap();
            heap.scope_root(scope, array).unwrap();
            for offset in 0..element_count {
                heap.write_array_element(
                    array,
                    first_index + offset,
                    Value::number(f64::from(offset)),
                )
                .unwrap();
            }

            group.throughput(Throughput::Elements(
                u64::from(element_count) * u64::from(ARRAY_BENCH_PASSES),
            ));
            group.bench_function(BenchmarkId::new("indexed_read", element_count), |b| {
                b.iter(|| {
                    let mut checksum = 0.0;
                    for _ in 0..ARRAY_BENCH_PASSES {
                        for offset in 0..element_count {
                            checksum += heap
                                .read_array_element(array, first_index + offset)
                                .unwrap()
                                .as_number()
                                .unwrap();
                        }
                    }
                    black_box(checksum);
                });
            });
            group.bench_function(BenchmarkId::new("indexed_write", element_count), |b| {
                b.iter(|| {
                    for pass in 0..ARRAY_BENCH_PASSES {
                        for offset in 0..element_count {
                            heap.write_array_element(
                                array,
                                first_index + offset,
                                Value::number(f64::from(offset + pass)),
                            )
                            .unwrap();
                        }
                    }
                });
            });
            heap.close_scope(scope).unwrap();
        }
        drop(group);
    }

    // Compare the guarded dynamic element APIs against the previous generic
    // ToPropertyKey + property get/set sequence at the Heap boundary. This
    // isolates the key-formatting/interning and generic lookup cost from VM
    // dispatch, script loops and host callbacks. Dense and sparse Arrays stay
    // separate so dictionary lookup costs remain visible.
    for (storage, first_index) in [("dense", 0_u32), ("sparse", 1024_u32)] {
        let mut group = c.benchmark_group(format!("managed_array_element_api_{storage}"));
        group.warm_up_time(Duration::from_secs(1));
        group.measurement_time(Duration::from_secs(2));
        group.sample_size(30);

        for element_count in [16_u32, 64, 256, 1024] {
            let mut heap = Heap::new(HeapConfig::default()).unwrap();
            let scope = heap.open_scope().unwrap();
            let array = heap.allocate_array().unwrap();
            heap.scope_root(scope, array).unwrap();
            for offset in 0..element_count {
                heap.write_array_element(
                    array,
                    first_index + offset,
                    Value::number(f64::from(offset)),
                )
                .unwrap();
            }
            group.throughput(Throughput::Elements(
                u64::from(element_count) * u64::from(ARRAY_BENCH_PASSES),
            ));

            group.bench_function(BenchmarkId::new("fast_get", element_count), |b| {
                b.iter(|| {
                    let mut checksum = 0.0;
                    for _ in 0..ARRAY_BENCH_PASSES {
                        for offset in 0..element_count {
                            checksum += heap
                                .get_element(array, Value::number(f64::from(first_index + offset)))
                                .unwrap()
                                .as_number()
                                .unwrap();
                        }
                    }
                    black_box(checksum);
                });
            });
            group.bench_function(BenchmarkId::new("generic_get", element_count), |b| {
                b.iter(|| {
                    let mut checksum = 0.0;
                    for _ in 0..ARRAY_BENCH_PASSES {
                        for offset in 0..element_count {
                            let key = heap
                                .to_property_key(Value::number(f64::from(first_index + offset)))
                                .unwrap();
                            checksum += heap.get_property(array, key).unwrap().as_number().unwrap();
                        }
                    }
                    black_box(checksum);
                });
            });
            group.bench_function(BenchmarkId::new("fast_set", element_count), |b| {
                b.iter(|| {
                    for pass in 0..ARRAY_BENCH_PASSES {
                        for offset in 0..element_count {
                            heap.set_element(
                                array,
                                Value::number(f64::from(first_index + offset)),
                                Value::number(f64::from(offset + pass)),
                            )
                            .unwrap();
                        }
                    }
                });
            });
            group.bench_function(BenchmarkId::new("generic_set", element_count), |b| {
                b.iter(|| {
                    for pass in 0..ARRAY_BENCH_PASSES {
                        for offset in 0..element_count {
                            let key = heap
                                .to_property_key(Value::number(f64::from(first_index + offset)))
                                .unwrap();
                            heap.set_property_or_throw(
                                array,
                                key,
                                Value::number(f64::from(offset + pass)),
                            )
                            .unwrap();
                        }
                    }
                });
            });
            heap.close_scope(scope).unwrap();
        }
        drop(group);
    }
    let mut quickjs_game_group = c.benchmark_group("gameplay_quickjs");
    quickjs_game_group.warm_up_time(Duration::from_secs(1));
    quickjs_game_group.measurement_time(Duration::from_secs(2));
    quickjs_game_group.sample_size(30);
    let quickjs_game = ScriptEngine::from_source(game_source, audio_queue()).unwrap();
    quickjs_game.initialize().unwrap();
    let quickjs_commands = quickjs_game.drain_commands();
    let mut quickjs_positions = initial_positions(&quickjs_commands);
    let mut quickjs_keys_down = HashSet::new();
    let mut quickjs_keys_pressed = HashSet::new();
    let mut quickjs_collisions = Vec::new();
    quickjs_game
        .update_frame(
            FIXED_STEP,
            &mut quickjs_keys_down,
            &mut quickjs_keys_pressed,
            GamepadState::default(),
            &mut quickjs_positions,
            &mut quickjs_collisions,
        )
        .unwrap();
    black_box(quickjs_game.drain_commands());
    quickjs_game_group.bench_function("brick_breaker_steady_update", |b| {
        b.iter(|| {
            quickjs_game
                .update_frame(
                    FIXED_STEP,
                    &mut quickjs_keys_down,
                    &mut quickjs_keys_pressed,
                    GamepadState::default(),
                    &mut quickjs_positions,
                    &mut quickjs_collisions,
                )
                .unwrap();
            black_box(quickjs_game.drain_commands());
        });
    });
    drop(quickjs_game_group);

    let mut ogma_game_group = c.benchmark_group("gameplay_ogma");
    ogma_game_group.warm_up_time(Duration::from_secs(1));
    ogma_game_group.measurement_time(Duration::from_secs(2));
    ogma_game_group.sample_size(30);
    let mut ogma_game = OgmaScriptEngine::from_source(game_source, audio_queue()).unwrap();
    ogma_game.initialize().unwrap();
    let ogma_commands = ogma_game.drain_commands();
    let mut ogma_positions = initial_positions(&ogma_commands);
    let mut ogma_keys_down = HashSet::new();
    let mut ogma_keys_pressed = HashSet::new();
    let mut ogma_collisions = Vec::new();
    ogma_game
        .update_frame(
            FIXED_STEP,
            &mut ogma_keys_down,
            &mut ogma_keys_pressed,
            GamepadState::default(),
            &mut ogma_positions,
            &mut ogma_collisions,
        )
        .unwrap();
    black_box(ogma_game.drain_commands());
    ogma_game_group.bench_function("brick_breaker_steady_update", |b| {
        b.iter(|| {
            ogma_game
                .update_frame(
                    FIXED_STEP,
                    &mut ogma_keys_down,
                    &mut ogma_keys_pressed,
                    GamepadState::default(),
                    &mut ogma_positions,
                    &mut ogma_collisions,
                )
                .unwrap();
            black_box(ogma_game.drain_commands());
        });
    });
}

fn make_physics_world(body_count: u32) -> PhysicsWorld {
    let mut world = PhysicsWorld::new([0.0, 0.0]).unwrap();
    let material = PhysicsMaterial {
        density: 1.0,
        friction: 0.0,
        restitution: 0.0,
        gravity_scale: 0.0,
        bullet: false,
    };
    for entity_id in 1..=body_count {
        world
            .create_circle(
                entity_id,
                [entity_id as f32 * 0.5, 0.0],
                0.1,
                RigidBodyKind::Dynamic,
                material,
            )
            .unwrap();
        world
            .set_linear_velocity(entity_id, [0.1, (entity_id % 5) as f32 * 0.02 - 0.04])
            .unwrap();
    }
    world
}

fn bench_physics(c: &mut Criterion) {
    let mut group = c.benchmark_group("jolt");
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(30);

    for body_count in [40_u32, 256, 1024] {
        let mut world = make_physics_world(body_count);
        let mut collisions = Vec::new();
        let mut position_changes = Vec::new();
        group.throughput(Throughput::Elements(u64::from(body_count)));
        group.bench_with_input(
            BenchmarkId::new("fixed_step", body_count),
            &body_count,
            |b, _| {
                b.iter(|| {
                    collisions.clear();
                    world.step_into(FIXED_STEP, &mut collisions).unwrap();
                    world.drain_position_changes_into(&mut position_changes);
                    black_box(&collisions);
                    black_box(&position_changes);
                })
            },
        );
        let mut positions = HashMap::with_capacity(body_count as usize);
        group.bench_with_input(
            BenchmarkId::new("positions_snapshot", body_count),
            &body_count,
            |b, _| {
                b.iter(|| {
                    world.positions_into(&mut positions).unwrap();
                    black_box(&positions);
                })
            },
        );
        group.bench_with_input(
            BenchmarkId::new("positions_cache_borrow", body_count),
            &body_count,
            |b, _| b.iter(|| black_box(world.positions_ref())),
        );
    }
}

fn make_ecs_world(entity_count: u32) -> EcsWorld {
    let mut world = EcsWorld::new();
    for entity_id in 1..=entity_count {
        let x = (entity_id % 32) as f32 * 0.25;
        let y = (entity_id / 32) as f32 * 0.25;
        world
            .create_rectangle(entity_id, x, y, 0.2, 0.2, COLOR)
            .unwrap();
    }
    world
}

fn bench_ecs(c: &mut Criterion) {
    let mut group = c.benchmark_group("flecs_render_data");
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(30);

    for entity_count in [40_u32, 256, 1024] {
        let world = make_ecs_world(entity_count);
        let mut rectangles = Vec::with_capacity(entity_count as usize);
        group.throughput(Throughput::Elements(u64::from(entity_count)));
        group.bench_with_input(
            BenchmarkId::new("draw_rectangles_snapshot", entity_count),
            &entity_count,
            |b, _| {
                b.iter(|| {
                    world.draw_rectangles_into(&mut rectangles);
                    black_box(&rectangles);
                })
            },
        );
    }
}

fn make_physics_scene(body_count: u32, moving_body_count: u32) -> (PhysicsWorld, EcsWorld) {
    make_physics_scene_with_execution_mode(
        body_count,
        moving_body_count,
        PhysicsExecutionMode::SingleThreaded,
    )
}

fn make_physics_scene_with_execution_mode(
    body_count: u32,
    moving_body_count: u32,
    execution_mode: PhysicsExecutionMode,
) -> (PhysicsWorld, EcsWorld) {
    let mut physics = PhysicsWorld::new_with_execution_mode([0.0, 0.0], execution_mode).unwrap();
    let mut scene = EcsWorld::new();
    let material = PhysicsMaterial {
        density: 1.0,
        friction: 0.0,
        restitution: 0.0,
        gravity_scale: 0.0,
        bullet: false,
    };

    for entity_id in 1..=body_count {
        let grid_index = entity_id - 1;
        let position = [
            (grid_index % 32) as f32 * 1.5,
            (grid_index / 32) as f32 * 1.5,
        ];
        scene
            .create_rectangle(entity_id, position[0], position[1], 0.2, 0.2, COLOR)
            .unwrap();
        scene.attach_physics(entity_id).unwrap();

        physics
            .create_circle(entity_id, position, 0.1, RigidBodyKind::Dynamic, material)
            .unwrap();
        if entity_id <= moving_body_count {
            physics.set_linear_velocity(entity_id, [0.4, 0.2]).unwrap();
        }
    }

    (physics, scene)
}

fn bench_physics_frame_sync(c: &mut Criterion) {
    let mut group = c.benchmark_group("jolt_frame_sync");
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(30);

    for (body_count, moving_body_count) in [
        (40_u32, 2_u32),
        (256, 2),
        (1024, 2),
        (256, 256),
        (1024, 1024),
    ] {
        let (mut physics, mut scene) = make_physics_scene(body_count, moving_body_count);
        let mut collisions = Vec::new();
        let mut position_changes = Vec::new();
        let id = format!("{body_count}_bodies_{moving_body_count}_moving");

        group.throughput(Throughput::Elements(u64::from(body_count)));
        group.bench_function(BenchmarkId::new("step_and_sync", id), |b| {
            b.iter(|| {
                collisions.clear();
                physics.step_into(FIXED_STEP, &mut collisions).unwrap();
                physics.drain_position_changes_into(&mut position_changes);
                scene
                    .synchronize_physics_adaptive(&position_changes, physics.positions_ref())
                    .unwrap();
                black_box(scene.entity_count());
                black_box(&position_changes);
            });
        });
    }
}
fn bench_physics_execution_modes(c: &mut Criterion) {
    let mut group = c.benchmark_group("jolt_execution_mode");
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(30);

    let modes = [
        ("single", PhysicsExecutionMode::SingleThreaded),
        ("workers_1", PhysicsExecutionMode::WorkerThreads(1)),
        ("workers_2", PhysicsExecutionMode::WorkerThreads(2)),
        ("workers_4", PhysicsExecutionMode::WorkerThreads(4)),
    ];

    for (body_count, moving_body_count) in [(1024_u32, 2_u32), (1024, 1024)] {
        for (mode_name, mode) in modes {
            let (mut physics, mut scene) =
                make_physics_scene_with_execution_mode(body_count, moving_body_count, mode);
            let mut collisions = Vec::new();
            let mut position_changes = Vec::new();
            let id = format!("{body_count}_{moving_body_count}_{mode_name}");

            group.bench_function(BenchmarkId::new("step_and_sync", id), |b| {
                b.iter(|| {
                    collisions.clear();
                    physics.step_into(FIXED_STEP, &mut collisions).unwrap();
                    physics.drain_position_changes_into(&mut position_changes);
                    scene
                        .synchronize_physics_adaptive(&position_changes, physics.positions_ref())
                        .unwrap();
                    black_box(scene.entity_count());
                    black_box(&position_changes);
                });
            });
        }
    }
}

criterion_group!(
    runtime_benches,
    bench_script,
    bench_physics,
    bench_ecs,
    bench_physics_frame_sync,
    bench_physics_execution_modes
);
criterion_main!(runtime_benches);

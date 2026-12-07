use std::{
    hint::black_box,
    time::{Duration, Instant},
};

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use ogma_compiler::compile_to_bytecode;
use ogma_frontend::{ParseRequestOptions, SourceFile, parse};
use ogma_interpreter::{
    ExecutableModule, ExecutionCompletion, ExecutionOptions, Host, HostCallCompletion,
    HostCallContext, HostError,
};
use ogma_runtime::{
    Heap, HeapConfig, HostFunctionToken, HostHandle, PropertyDescriptor, PropertyKey, Value,
};
use oxc_allocator::Allocator;

const SOURCE: &str = r#"
function noop() {}
function leaf(value) { return value + 1; }
function nested(value) { return leaf(value); }
function wideFrame(value) {
    let r0 = value + 1;
    let r1 = r0 + 1;
    let r2 = r1 + 1;
    let r3 = r2 + 1;
    let r4 = r3 + 1;
    let r5 = r4 + 1;
    let r6 = r5 + 1;
    let r7 = r6 + 1;
    let r8 = r7 + 1;
    let r9 = r8 + 1;
    let r10 = r9 + 1;
    let r11 = r10 + 1;
    let r12 = r11 + 1;
    let r13 = r12 + 1;
    let r14 = r13 + 1;
    let r15 = r14 + 1;
    let r16 = r15 + 1;
    let r17 = r16 + 1;
    let r18 = r17 + 1;
    let r19 = r18 + 1;
    let r20 = r19 + 1;
    let r21 = r20 + 1;
    let r22 = r21 + 1;
    let r23 = r22 + 1;
    let r24 = r23 + 1;
    let r25 = r24 + 1;
    let r26 = r25 + 1;
    let r27 = r26 + 1;
    let r28 = r27 + 1;
    let r29 = r28 + 1;
    let r30 = r29 + 1;
    let r31 = r30 + 1;
    return r31;
}
function nestedWide(value) { return wideFrame(value); }
function arithmetic(iterations) {
    let total = 0;
    let index = 0;
    while (index < iterations) {
        total = total + index;
        index = index + 1;
    }
    return total;
}
function branch(iterations) {
    let total = 0;
    let index = 0;
    while (index < iterations) {
        if (index < 50) {
            total = total + 1;
        } else {
            total = total + 2;
        }
        index = index + 1;
    }
    return total;
}
function readObject(value) { return value.x; }
function readArray(value) { return value[0]; }
function hostCall() { return globalThis.hostFn(41); }
globalThis.game = { update: noop };
globalThis.__ogma_update = noop;
globalThis.noop = noop;
globalThis.leaf = leaf;
globalThis.nested = nested;
globalThis.nestedWide = nestedWide;
globalThis.arithmetic = arithmetic;
globalThis.branch = branch;
globalThis.readObject = readObject;
globalThis.readArray = readArray;
globalThis.hostCall = hostCall;
"#;

struct BenchHost {
    token: HostFunctionToken,
}

impl Host for BenchHost {
    fn call(
        &mut self,
        _heap: &mut Heap,
        _capability: &str,
        _arguments: &[Value],
    ) -> Result<Value, HostError> {
        Err(HostError::Denied)
    }

    fn call_registered_with_context(
        &mut self,
        _context: &mut HostCallContext<'_>,
        function: HostFunctionToken,
        arguments: &[Value],
    ) -> Result<HostCallCompletion, HostError> {
        if function != self.token || arguments.len() != 1 {
            return Err(HostError::Denied);
        }
        let value = arguments[0].as_number().ok_or(HostError::Denied)?;
        Ok(HostCallCompletion::Normal(Value::number(value)))
    }
}

struct Fixture {
    module: ExecutableModule,
    heap: Heap,
    host: BenchHost,
    options: ExecutionOptions,
    global_this: Value,
    lifecycle_key: PropertyKey,
    noop: Value,
    lifecycle: Value,
    nested: Value,
    nested_wide: Value,
    arithmetic: Value,
    branch: Value,
    read_object: Value,
    read_array: Value,
    host_call: Value,
    object: Value,
    array: Value,
    _roots: Vec<HostHandle>,
}

impl Fixture {
    fn new() -> Self {
        let allocator = Allocator::default();
        let source = SourceFile::new(
            "ogm109-interpreter-benchmark",
            "memory:///ogm109-interpreter-benchmark.js",
            None,
            SOURCE,
        )
        .expect("valid benchmark source");
        let parsed = parse(&allocator, &source, ParseRequestOptions::default())
            .expect("benchmark source parses");
        let compiled = compile_to_bytecode(&parsed).expect("benchmark source compiles to OGMB");
        let artifacts: Vec<Vec<u8>> = compiled
            .functions
            .iter()
            .map(|function| function.artifact.bytes.clone())
            .collect();
        let module = ExecutableModule::load(artifacts).expect("verified module loads");
        let program = module
            .functions()
            .into_iter()
            .find(|function| function.name == "<program>")
            .expect("program function is present");

        let mut heap =
            Heap::new(HeapConfig::new(64 * 1024 * 1024, 16 * 1024 * 1024)).expect("benchmark heap");
        let global_this = heap.allocate_object().expect("global object");
        let global_root = heap
            .retain_host_value(global_this)
            .expect("root global object");

        let token = HostFunctionToken::new(0x109, 0, 1, 1, 0);
        let host_function_root = heap.create_host_function(token).expect("host function");
        let host_function = heap
            .resolve_host_handle(host_function_root)
            .expect("resolve host function");
        let host_key = heap.intern_property_key("hostFn").expect("host key");
        assert!(
            heap.define_own_property(
                global_this,
                host_key,
                PropertyDescriptor::data(host_function, true, true, true),
            )
            .expect("define host function"),
            "global host function property is writable"
        );

        let mut host = BenchHost { token };
        let options = ExecutionOptions {
            global_this,
            ..ExecutionOptions::default()
        };
        let report = module
            .execute(&mut heap, &program.id, &[], &mut host, options.clone())
            .expect("evaluate benchmark fixture");
        assert!(matches!(report.completion, ExecutionCompletion::Return(_)));

        let property = |heap: &mut Heap, name: &str| {
            let key = heap.intern_property_key(name).expect("intern property key");
            heap.get_property(global_this, key)
                .expect("read global property")
        };
        let noop = property(&mut heap, "noop");
        let lifecycle = property(&mut heap, "__ogma_update");
        let nested = property(&mut heap, "nested");
        let nested_wide = property(&mut heap, "nestedWide");
        let arithmetic = property(&mut heap, "arithmetic");
        let branch = property(&mut heap, "branch");
        let read_object = property(&mut heap, "readObject");
        let read_array = property(&mut heap, "readArray");
        let host_call = property(&mut heap, "hostCall");
        let lifecycle_key = heap
            .intern_property_key("__ogma_update")
            .expect("lifecycle property key");

        let object = heap.allocate_object().expect("benchmark object");
        let object_key = heap.intern_property_key("x").expect("object key");
        assert!(
            heap.define_own_property(
                object,
                object_key,
                PropertyDescriptor::data(Value::number(7.0), true, true, true),
            )
            .expect("define object field")
        );
        let object_root = heap.retain_host_value(object).expect("root object");

        let array = heap.allocate_array().expect("benchmark array");
        let index_key = heap.intern_property_key("0").expect("array index");
        assert!(
            heap.define_own_property(
                array,
                index_key,
                PropertyDescriptor::data(Value::number(7.0), true, true, true),
            )
            .expect("define array element")
        );
        let array_root = heap.retain_host_value(array).expect("root array");

        Self {
            module,
            heap,
            host,
            options,
            global_this,
            lifecycle_key,
            noop,
            lifecycle,
            nested,
            nested_wide,
            arithmetic,
            branch,
            read_object,
            read_array,
            host_call,
            object,
            array,
            _roots: vec![global_root, host_function_root, object_root, array_root],
        }
    }

    fn invoke(&mut self, callable: Value, arguments: &[Value]) {
        let report = self
            .module
            .execute_callable(
                &mut self.heap,
                callable,
                arguments,
                &mut self.host,
                self.options.clone(),
            )
            .expect("benchmark invocation");
        assert!(matches!(report.completion, ExecutionCompletion::Return(_)));
        black_box(report.instructions_executed);
    }

    fn invoke_entry(&mut self, function_id: &str) {
        let report = self
            .module
            .execute(
                &mut self.heap,
                function_id,
                &[],
                &mut self.host,
                self.options.clone(),
            )
            .expect("entry invocation");
        assert!(matches!(report.completion, ExecutionCompletion::Return(_)));
        black_box(report.instructions_executed);
    }
}

fn group<'a>(
    criterion: &'a mut Criterion,
    name: &str,
) -> criterion::BenchmarkGroup<'a, criterion::measurement::WallTime> {
    let mut group = criterion.benchmark_group(name);
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(30);
    group
}

// GC is deliberately excluded from the per-invocation latency. Collecting
// between short batches keeps the same long-lived Runtime usable across
// Criterion samples without allowing old implementations to exhaust the
// fixture heap before the benchmark finishes.
fn measure_repeated<F>(fixture: &mut Fixture, iterations: u64, mut invoke: F) -> Duration
where
    F: FnMut(&mut Fixture),
{
    const GC_INTERVAL: u64 = 64;
    const TIMER_BATCH: u64 = 8;

    let mut elapsed = Duration::ZERO;
    let mut completed = 0_u64;
    while completed < iterations {
        if completed.is_multiple_of(GC_INTERVAL) {
            fixture
                .heap
                .collect()
                .expect("collect between benchmark batches");
        }
        let batch = (iterations - completed).min(TIMER_BATCH);
        let start = Instant::now();
        for _ in 0..batch {
            invoke(fixture);
        }
        elapsed += start.elapsed();
        completed += batch;
    }
    elapsed
}

fn bench_invocation_stages(c: &mut Criterion) {
    let mut fixture = Fixture::new();
    let noop = fixture.noop;
    let lifecycle = fixture.lifecycle;
    let nested = fixture.nested;
    let nested_wide = fixture.nested_wide;
    let noop_id = fixture
        .module
        .functions()
        .into_iter()
        .find(|function| function.name == "noop")
        .expect("noop function")
        .id;
    let mut benchmarks = group(c, "portable_interpreter_invocation");

    benchmarks.bench_function("cached_callable_noop", |b| {
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(noop), &[]);
            })
        });
    });
    benchmarks.bench_function("cached_callable_noop_without_last_location", |b| {
        fixture.options.capture_last_location = false;
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(noop), &[]);
            })
        });
        fixture.options.capture_last_location = true;
    });
    benchmarks.bench_function("entry_function_noop", |b| {
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke_entry(black_box(&noop_id));
            })
        });
    });
    benchmarks.bench_function("cached_lifecycle_callable", |b| {
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(lifecycle), &[]);
            })
        });
    });
    benchmarks.bench_function("lifecycle_property_lookup_and_call", |b| {
        let key = fixture.lifecycle_key;
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                let callable = fixture
                    .heap
                    .get_property(fixture.global_this, key)
                    .expect("lookup lifecycle callable");
                fixture.invoke(black_box(callable), &[]);
            })
        });
    });
    benchmarks.bench_function("nested_javascript_call", |b| {
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(nested), &[Value::number(41.0)]);
            })
        });
    });
    benchmarks.bench_function("nested_javascript_call_without_last_location", |b| {
        fixture.options.capture_last_location = false;
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(nested), &[Value::number(41.0)]);
            })
        });
        fixture.options.capture_last_location = true;
    });
    benchmarks.bench_function("nested_wide_frame_call", |b| {
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(nested_wide), &[Value::number(41.0)]);
            })
        });
    });
    benchmarks.bench_function("nested_wide_frame_call_without_last_location", |b| {
        fixture.options.capture_last_location = false;
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(nested_wide), &[Value::number(41.0)]);
            })
        });
        fixture.options.capture_last_location = true;
    });
    benchmarks.finish();
}

fn bench_dispatch_operations(c: &mut Criterion) {
    let mut fixture = Fixture::new();
    let arithmetic = fixture.arithmetic;
    let branch = fixture.branch;
    let read_object = fixture.read_object;
    let read_array = fixture.read_array;
    let host_call = fixture.host_call;
    let object = fixture.object;
    let array = fixture.array;
    let mut benchmarks = group(c, "portable_interpreter_operations");

    for iterations in [1_usize, 10, 100, 1_000] {
        benchmarks.throughput(Throughput::Elements(iterations as u64));
        benchmarks.bench_with_input(
            BenchmarkId::new("arithmetic_loop", iterations),
            &iterations,
            |b, count| {
                b.iter_custom(|iters| {
                    measure_repeated(&mut fixture, iters, |fixture| {
                        fixture.invoke(black_box(arithmetic), &[Value::number(*count as f64)]);
                    })
                });
            },
        );
    }
    for iterations in [10_usize, 100, 1_000] {
        benchmarks.throughput(Throughput::Elements(iterations as u64));
        benchmarks.bench_with_input(
            BenchmarkId::new("branch_loop", iterations),
            &iterations,
            |b, count| {
                b.iter_custom(|iters| {
                    measure_repeated(&mut fixture, iters, |fixture| {
                        fixture.invoke(black_box(branch), &[Value::number(*count as f64)]);
                    })
                });
            },
        );
    }
    benchmarks.bench_function("ordinary_object_field_read", |b| {
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(read_object), &[black_box(object)]);
            })
        });
    });
    benchmarks.bench_function("array_index_read", |b| {
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(read_array), &[black_box(array)]);
            })
        });
    });
    benchmarks.bench_function("registered_host_callback", |b| {
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(host_call), &[]);
            })
        });
    });
    benchmarks.bench_function("registered_host_callback_without_last_location", |b| {
        fixture.options.capture_last_location = false;
        b.iter_custom(|iters| {
            measure_repeated(&mut fixture, iters, |fixture| {
                fixture.invoke(black_box(host_call), &[]);
            })
        });
        fixture.options.capture_last_location = true;
    });
    benchmarks.finish();
}

criterion_group!(
    portable_interpreter_benches,
    bench_invocation_stages,
    bench_dispatch_operations
);
criterion_main!(portable_interpreter_benches);

use std::{
    collections::{HashMap, HashSet},
    io::{self, Write},
    path::PathBuf,
    sync::Arc,
    thread,
    time::Duration,
};

use anyhow::{Context, Result, bail};
use crossbeam_queue::ArrayQueue;
use native_brick_breaker::{
    input::GamepadState,
    physics::CollisionEvent,
    scripting::{RuntimeCommand, ScriptBackend, ScriptRuntime},
};

const FIXED_STEP_SECONDS: f32 = 1.0 / 60.0;
const WARMUP_AND_MEASURED_FRAMES: usize = 10_000;

fn main() -> Result<()> {
    let backend = match std::env::args().nth(1).as_deref() {
        Some("quickjs") => ScriptBackend::QuickJs,
        Some("ogma") => ScriptBackend::Ogma,
        Some(value) => bail!("unknown backend {value:?}; expected quickjs or ogma"),
        None => bail!("usage: memory_footprint_probe <quickjs|ogma>"),
    };

    let script_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/game.js");

    // The parent process samples this process before any game/runtime allocations.
    println!("BASELINE backend={backend:?}");
    io::stdout().flush().context("flush baseline marker")?;
    thread::sleep(Duration::from_secs(2));

    let audio = Arc::new(ArrayQueue::new(32_768));
    let mut runtime = ScriptRuntime::new(&script_path, audio, backend)
        .with_context(|| format!("create {backend:?} runtime from {}", script_path.display()))?;
    runtime.initialize().context("initialize Brick Breaker")?;

    let initial_commands = runtime.drain_commands();
    let entity_count = initial_commands
        .iter()
        .filter(|command| {
            matches!(
                command,
                RuntimeCommand::CreateRectangle { .. }
                    | RuntimeCommand::CreateCircle { .. }
                    | RuntimeCommand::CreateText { .. }
            )
        })
        .count();
    let mut positions = initial_positions(&initial_commands);
    drop(initial_commands);

    let mut keys_down = HashSet::new();
    let mut keys_pressed = HashSet::new();
    let mut collisions = Vec::<CollisionEvent>::new();

    for frame in 0..WARMUP_AND_MEASURED_FRAMES {
        if frame == 0 {
            keys_pressed.insert("Space".to_owned());
        } else {
            keys_pressed.clear();
        }

        runtime
            .update_frame(
                FIXED_STEP_SECONDS,
                &mut keys_down,
                &mut keys_pressed,
                GamepadState::default(),
                &mut positions,
                &mut collisions,
            )
            .with_context(|| format!("run {backend:?} frame {frame}"))?;

        for command in runtime.drain_commands() {
            match command {
                RuntimeCommand::SetPosition { entity_id, x, y } => {
                    positions.insert(entity_id, [x, y]);
                }
                RuntimeCommand::DestroyEntity { entity_id } => {
                    positions.remove(&entity_id);
                }
                _ => {}
            }
        }
    }

    println!(
        "READY backend={backend:?} frames={WARMUP_AND_MEASURED_FRAMES} entities={entity_count}"
    );
    io::stdout().flush().context("flush ready marker")?;

    // Keep the selected runtime and host state alive while the parent records peak
    // working-set and private-commit counters from the Windows process handle.
    thread::sleep(Duration::from_secs(5));
    runtime.shutdown().context("shutdown Brick Breaker")?;
    println!("DONE backend={backend:?}");
    io::stdout().flush().context("flush completion marker")?;
    Ok(())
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

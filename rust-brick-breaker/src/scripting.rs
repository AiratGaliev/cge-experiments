use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

use anyhow::{Context as _, Result};
use crossbeam_queue::ArrayQueue;
use rquickjs::prelude::This;
use rquickjs::{Array, Context, Function, Object, Persistent, Runtime};

use crate::{
    audio::enqueue_tone,
    input::GamepadState,
    physics::{CollisionEvent, PhysicsMaterial, RigidBodyKind},
};

use ogma_compiler::compile_to_bytecode;
use ogma_embedding::{
    Engine as OgmaEngine, EngineConfig as OgmaEngineConfig, ExecutionRequest, HostCallCompletion,
    HostCallContext, HostError, HostFunctionDescriptor, OwnedContext, PersistentCompletion,
};
use ogma_frontend::{ParseRequestOptions, SourceFile as OgmaSourceFile, parse, parse_typescript};
use ogma_runtime::Value as OgmaValue;
use oxc_allocator::Allocator;

#[derive(Debug, PartialEq)]
pub enum RuntimeCommand {
    CreateRectangle {
        entity_id: u32,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: [f32; 4],
    },
    CreateCircle {
        entity_id: u32,
        x: f32,
        y: f32,
        radius: f32,
        color: [f32; 4],
    },
    CreateText {
        entity_id: u32,
        value: String,
        x: f32,
        y: f32,
        scale: f32,
        color: [f32; 4],
    },
    SetPosition {
        entity_id: u32,
        x: f32,
        y: f32,
    },
    SetText {
        entity_id: u32,
        value: String,
    },
    DestroyEntity {
        entity_id: u32,
    },
    CreateBoxBody {
        entity_id: u32,
        position: [f32; 2],
        size: [f32; 2],
        body_type: RigidBodyKind,
        material: PhysicsMaterial,
    },
    CreateCircleBody {
        entity_id: u32,
        position: [f32; 2],
        radius: f32,
        body_type: RigidBodyKind,
        material: PhysicsMaterial,
    },
    SetLinearVelocity {
        entity_id: u32,
        velocity: [f32; 2],
    },
    SetBodyPosition {
        entity_id: u32,
        position: [f32; 2],
    },
    DestroyBody {
        entity_id: u32,
    },
}

#[derive(Default)]
struct HostFrame {
    delta_seconds: f32,
    keys_down: HashSet<String>,
    keys_pressed: HashSet<String>,
    gamepad: GamepadState,
    positions: HashMap<u32, [f32; 2]>,
    collisions: Vec<CollisionEvent>,
}

#[derive(Default)]
struct HostState {
    next_entity_id: u32,
    commands: Vec<RuntimeCommand>,
    frame: HostFrame,
}

#[derive(Clone, Copy)]
enum GameHook {
    Initialize,
    Update,
    Shutdown,
}

impl GameHook {
    fn name(self) -> &'static str {
        match self {
            Self::Initialize => "initialize",
            Self::Update => "update",
            Self::Shutdown => "shutdown",
        }
    }
}

#[derive(Default)]
struct GameHooks {
    game: Option<Persistent<Object<'static>>>,
    engine: Option<Persistent<Object<'static>>>,
    initialize: Option<Persistent<Function<'static>>>,
    update: Option<Persistent<Function<'static>>>,
    shutdown: Option<Persistent<Function<'static>>>,
}

impl GameHooks {
    fn function(&self, hook: GameHook) -> Option<&Persistent<Function<'static>>> {
        match hook {
            GameHook::Initialize => self.initialize.as_ref(),
            GameHook::Update => self.update.as_ref(),
            GameHook::Shutdown => self.shutdown.as_ref(),
        }
    }
}

pub struct ScriptEngine {
    // Persistent JS values must be dropped before Context and Runtime.
    hooks: GameHooks,
    context: Context,
    _runtime: Runtime,
    host: Arc<Mutex<HostState>>,
}

impl ScriptEngine {
    pub fn new(script_path: &Path, audio_queue: Arc<ArrayQueue<f32>>) -> Result<Self> {
        let source = fs::read_to_string(script_path)
            .with_context(|| format!("read game script {}", script_path.display()))?;
        Self::from_source(&source, audio_queue)
    }

    pub fn from_source(source: &str, audio_queue: Arc<ArrayQueue<f32>>) -> Result<Self> {
        let runtime = Runtime::new().context("create QuickJS-NG runtime")?;
        let context = Context::full(&runtime).context("create QuickJS-NG context")?;
        let host = Arc::new(Mutex::new(HostState {
            next_entity_id: 1,
            ..HostState::default()
        }));

        let hooks = context
            .with(|ctx| -> rquickjs::Result<GameHooks> {
                let engine = Object::new(ctx.clone())?;

                let entities = Object::new(ctx.clone())?;
                {
                    let state = Arc::clone(&host);
                    entities.set(
                        "createRectangle",
                        Function::new(
                            ctx.clone(),
                            move |config: Object<'_>| -> rquickjs::Result<u32> {
                                let x = config.get::<_, f32>("x")?;
                                let y = config.get::<_, f32>("y")?;
                                let width = config.get::<_, f32>("width")?;
                                let height = config.get::<_, f32>("height")?;
                                let color = [
                                    config.get::<_, f32>("r")?,
                                    config.get::<_, f32>("g")?,
                                    config.get::<_, f32>("b")?,
                                    config.get::<_, f32>("a")?,
                                ];
                                let mut state = lock(&state);
                                let entity_id = allocate_entity_id(&mut state)?;
                                state.commands.push(RuntimeCommand::CreateRectangle {
                                    entity_id,
                                    x,
                                    y,
                                    width,
                                    height,
                                    color,
                                });
                                Ok(entity_id)
                            },
                        )?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    entities.set(
                        "createCircle",
                        Function::new(
                            ctx.clone(),
                            move |config: Object<'_>| -> rquickjs::Result<u32> {
                                let x = config.get::<_, f32>("x")?;
                                let y = config.get::<_, f32>("y")?;
                                let radius = config.get::<_, f32>("radius")?;
                                let color = [
                                    config.get::<_, f32>("r")?,
                                    config.get::<_, f32>("g")?,
                                    config.get::<_, f32>("b")?,
                                    config.get::<_, f32>("a")?,
                                ];
                                let mut state = lock(&state);
                                let entity_id = allocate_entity_id(&mut state)?;
                                state.commands.push(RuntimeCommand::CreateCircle {
                                    entity_id,
                                    x,
                                    y,
                                    radius,
                                    color,
                                });
                                Ok(entity_id)
                            },
                        )?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    entities.set(
                        "createText",
                        Function::new(
                            ctx.clone(),
                            move |config: Object<'_>| -> rquickjs::Result<u32> {
                                let value = config.get::<_, String>("value")?;
                                let x = config.get::<_, f32>("x")?;
                                let y = config.get::<_, f32>("y")?;
                                let scale = config.get::<_, f32>("scale")?;
                                let color = [
                                    config.get::<_, f32>("r")?,
                                    config.get::<_, f32>("g")?,
                                    config.get::<_, f32>("b")?,
                                    config.get::<_, f32>("a")?,
                                ];
                                let mut state = lock(&state);
                                let entity_id = allocate_entity_id(&mut state)?;
                                state.commands.push(RuntimeCommand::CreateText {
                                    entity_id,
                                    value,
                                    x,
                                    y,
                                    scale,
                                    color,
                                });
                                Ok(entity_id)
                            },
                        )?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    entities.set(
                        "setPosition",
                        Function::new(ctx.clone(), move |entity_id: u32, x: f32, y: f32| {
                            lock(&state).commands.push(RuntimeCommand::SetPosition {
                                entity_id,
                                x,
                                y,
                            });
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    entities.set(
                        "setText",
                        Function::new(ctx.clone(), move |entity_id: u32, value: String| {
                            lock(&state)
                                .commands
                                .push(RuntimeCommand::SetText { entity_id, value });
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    entities.set(
                        "destroy",
                        Function::new(ctx.clone(), move |entity_id: u32| {
                            lock(&state)
                                .commands
                                .push(RuntimeCommand::DestroyEntity { entity_id });
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    entities.set(
                        "getPositionX",
                        Function::new(ctx.clone(), move |entity_id: u32| {
                            lock(&state)
                                .frame
                                .positions
                                .get(&entity_id)
                                .map(|position| position[0])
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    entities.set(
                        "getPositionY",
                        Function::new(ctx.clone(), move |entity_id: u32| {
                            lock(&state)
                                .frame
                                .positions
                                .get(&entity_id)
                                .map(|position| position[1])
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    entities.set(
                        "readPositions",
                        Function::new(
                            ctx.clone(),
                            move |entity_ids: Array<'_>, output: Object<'_>| -> rquickjs::Result<()> {
                                let required_len = entity_ids.len() * 2;
                                let output_len = output.get::<_, usize>("length")?;
                                if !(output.is_typed_array::<f32>() || output.is_array())
                                    || output_len != required_len
                                {
                                    return Err(rquickjs::Error::new_from_js(
                                        "Array | Float32Array",
                                        "output must be an Array or Float32Array with entityIds.length * 2 elements",
                                    ));
                                }
                                let state = lock(&state);
                                for (index, entity_id) in entity_ids.iter::<u32>().enumerate() {
                                    let position = state
                                        .frame
                                        .positions
                                        .get(&entity_id?)
                                        .copied()
                                        .unwrap_or([0.0, 0.0]);
                                    output.set((index * 2) as u32, position[0])?;
                                    output.set((index * 2 + 1) as u32, position[1])?;
                                }
                                Ok(())
                            },
                        )?,
                    )?;
                }
                engine.set("entities", entities)?;

                let physics = Object::new(ctx.clone())?;
                {
                    let state = Arc::clone(&host);
                    physics.set(
                        "createBox",
                        Function::new(
                            ctx.clone(),
                            move |config: Object<'_>| -> rquickjs::Result<()> {
                                let entity_id = config.get::<_, u32>("entityId")?;
                                let x = config.get::<_, f32>("x")?;
                                let y = config.get::<_, f32>("y")?;
                                let width = config.get::<_, f32>("width")?;
                                let height = config.get::<_, f32>("height")?;
                                let body_type =
                                    parse_body_type(&config.get::<_, String>("bodyType")?)?;
                                let material = PhysicsMaterial {
                                    density: config.get::<_, f32>("density")?,
                                    friction: config.get::<_, f32>("friction")?,
                                    restitution: config.get::<_, f32>("restitution")?,
                                    gravity_scale: config.get::<_, f32>("gravityScale")?,
                                    bullet: config.get::<_, bool>("bullet")?,
                                };
                                lock(&state).commands.push(RuntimeCommand::CreateBoxBody {
                                    entity_id,
                                    position: [x, y],
                                    size: [width, height],
                                    body_type,
                                    material,
                                });
                                Ok(())
                            },
                        )?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    physics.set(
                        "createCircle",
                        Function::new(
                            ctx.clone(),
                            move |config: Object<'_>| -> rquickjs::Result<()> {
                                let entity_id = config.get::<_, u32>("entityId")?;
                                let x = config.get::<_, f32>("x")?;
                                let y = config.get::<_, f32>("y")?;
                                let radius = config.get::<_, f32>("radius")?;
                                let body_type =
                                    parse_body_type(&config.get::<_, String>("bodyType")?)?;
                                let material = PhysicsMaterial {
                                    density: config.get::<_, f32>("density")?,
                                    friction: config.get::<_, f32>("friction")?,
                                    restitution: config.get::<_, f32>("restitution")?,
                                    gravity_scale: config.get::<_, f32>("gravityScale")?,
                                    bullet: config.get::<_, bool>("bullet")?,
                                };
                                lock(&state)
                                    .commands
                                    .push(RuntimeCommand::CreateCircleBody {
                                        entity_id,
                                        position: [x, y],
                                        radius,
                                        body_type,
                                        material,
                                    });
                                Ok(())
                            },
                        )?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    physics.set(
                        "setLinearVelocity",
                        Function::new(ctx.clone(), move |entity_id: u32, x: f32, y: f32| {
                            lock(&state)
                                .commands
                                .push(RuntimeCommand::SetLinearVelocity {
                                    entity_id,
                                    velocity: [x, y],
                                });
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    physics.set(
                        "setPosition",
                        Function::new(ctx.clone(), move |entity_id: u32, x: f32, y: f32| {
                            lock(&state).commands.push(RuntimeCommand::SetBodyPosition {
                                entity_id,
                                position: [x, y],
                            });
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    physics.set(
                        "destroyBody",
                        Function::new(ctx.clone(), move |entity_id: u32| {
                            lock(&state)
                                .commands
                                .push(RuntimeCommand::DestroyBody { entity_id });
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    physics.set(
                        "collisionCount",
                        Function::new(ctx.clone(), move || {
                            lock(&state).frame.collisions.len() as u32
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    physics.set(
                        "collisionEntityA",
                        Function::new(ctx.clone(), move |index: u32| {
                            lock(&state)
                                .frame
                                .collisions
                                .get(index as usize)
                                .map(|event| event.entity_a)
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    physics.set(
                        "collisionEntityB",
                        Function::new(ctx.clone(), move |index: u32| {
                            lock(&state)
                                .frame
                                .collisions
                                .get(index as usize)
                                .map(|event| event.entity_b)
                        })?,
                    )?;
                }
                engine.set("physics", physics)?;

                let input = Object::new(ctx.clone())?;
                {
                    let state = Arc::clone(&host);
                    input.set(
                        "isDown",
                        Function::new(ctx.clone(), move |key: String| {
                            lock(&state).frame.keys_down.contains(&key)
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    input.set(
                        "wasPressed",
                        Function::new(ctx.clone(), move |key: String| {
                            lock(&state).frame.keys_pressed.contains(&key)
                        })?,
                    )?;
                }
                let gamepad = Object::new(ctx.clone())?;
                {
                    let state = Arc::clone(&host);
                    gamepad.set(
                        "connected",
                        Function::new(ctx.clone(), move || lock(&state).frame.gamepad.connected)?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    gamepad.set(
                        "leftStickX",
                        Function::new(ctx.clone(), move || lock(&state).frame.gamepad.left_stick_x)?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    gamepad.set(
                        "isDown",
                        Function::new(ctx.clone(), move |button: String| {
                            lock(&state).frame.gamepad.is_down_named(&button)
                        })?,
                    )?;
                }
                {
                    let state = Arc::clone(&host);
                    gamepad.set(
                        "wasPressed",
                        Function::new(ctx.clone(), move |button: String| {
                            lock(&state).frame.gamepad.was_pressed_named(&button)
                        })?,
                    )?;
                }
                input.set("gamepad", gamepad)?;
                engine.set("input", input)?;

                let time = Object::new(ctx.clone())?;
                {
                    let state = Arc::clone(&host);
                    time.set(
                        "deltaSeconds",
                        Function::new(ctx.clone(), move || lock(&state).frame.delta_seconds)?,
                    )?;
                }
                engine.set("time", time)?;

                let audio = Object::new(ctx.clone())?;
                {
                    let queue = Arc::clone(&audio_queue);
                    audio.set(
                        "playTone",
                        Function::new(
                            ctx.clone(),
                            move |frequency: f32, duration_seconds: f32, volume: f32| {
                                enqueue_tone(&queue, frequency, duration_seconds, volume)
                            },
                        )?,
                    )?;
                }
                engine.set("audio", audio)?;

                ctx.globals().set("engine", engine.clone())?;
                ctx.eval::<(), _>(source)?;

                let Some(game) = ctx.globals().get::<_, Option<Object>>("game")? else {
                    return Ok(GameHooks::default());
                };
                let initialize = game.get::<_, Option<Function>>("initialize")?;
                let update = game.get::<_, Option<Function>>("update")?;
                let shutdown = game.get::<_, Option<Function>>("shutdown")?;

                Ok(GameHooks {
                    game: Some(Persistent::save(&ctx, game)),
                    engine: Some(Persistent::save(&ctx, engine)),
                    initialize: initialize.map(|function| Persistent::save(&ctx, function)),
                    update: update.map(|function| Persistent::save(&ctx, function)),
                    shutdown: shutdown.map(|function| Persistent::save(&ctx, function)),
                })
            })
            .context("install native engine API, evaluate script and cache lifecycle hooks")?;

        Ok(Self {
            hooks,
            context,
            _runtime: runtime,
            host,
        })
    }

    pub fn initialize(&self) -> Result<()> {
        self.call_hook(GameHook::Initialize)
    }

    pub fn update(&self) -> Result<()> {
        self.call_hook(GameHook::Update)
    }

    pub fn shutdown(&self) -> Result<()> {
        self.call_hook(GameHook::Shutdown)
    }

    fn call_hook(&self, hook: GameHook) -> Result<()> {
        let (Some(game), Some(engine), Some(function)) = (
            self.hooks.game.as_ref(),
            self.hooks.engine.as_ref(),
            self.hooks.function(hook),
        ) else {
            return Ok(());
        };

        self.context.with(|ctx| -> anyhow::Result<()> {
            let game = game.clone().restore(&ctx)?;
            let engine = engine.clone().restore(&ctx)?;
            let function = function.clone().restore(&ctx)?;
            function
                .call::<_, ()>((This(game), engine))
                .with_context(|| format!("execute game.{}() in QuickJS-NG", hook.name()))?;
            Ok(())
        })
    }

    pub fn set_frame(
        &self,
        delta_seconds: f32,
        keys_down: HashSet<String>,
        keys_pressed: HashSet<String>,
        positions: HashMap<u32, [f32; 2]>,
        collisions: Vec<CollisionEvent>,
    ) {
        let mut state = lock(&self.host);
        state.frame.delta_seconds = delta_seconds;
        state.frame.keys_down = keys_down;
        state.frame.keys_pressed = keys_pressed;
        state.frame.gamepad = GamepadState::default();
        state.frame.positions = positions;
        state.frame.collisions = collisions;
    }

    pub fn set_gamepad_state(&self, gamepad: GamepadState) {
        lock(&self.host).frame.gamepad = gamepad;
    }

    /// Temporarily hands frame buffers to the host state without cloning their contents.
    /// All buffers are returned to the caller after the synchronous QuickJS update,
    /// including when the script returns an exception.
    pub fn update_frame(
        &self,
        delta_seconds: f32,
        keys_down: &mut HashSet<String>,
        keys_pressed: &mut HashSet<String>,
        gamepad: GamepadState,
        positions: &mut HashMap<u32, [f32; 2]>,
        collisions: &mut Vec<CollisionEvent>,
    ) -> Result<()> {
        {
            let mut state = lock(&self.host);
            state.frame.delta_seconds = delta_seconds;
            std::mem::swap(&mut state.frame.keys_down, keys_down);
            std::mem::swap(&mut state.frame.keys_pressed, keys_pressed);
            state.frame.gamepad = gamepad;
            std::mem::swap(&mut state.frame.positions, positions);
            std::mem::swap(&mut state.frame.collisions, collisions);
        }

        let update_result = self.update();

        {
            let mut state = lock(&self.host);
            std::mem::swap(&mut state.frame.keys_down, keys_down);
            std::mem::swap(&mut state.frame.keys_pressed, keys_pressed);
            std::mem::swap(&mut state.frame.positions, positions);
            std::mem::swap(&mut state.frame.collisions, collisions);
        }

        update_result
    }
    pub fn drain_commands(&self) -> Vec<RuntimeCommand> {
        std::mem::take(&mut lock(&self.host).commands)
    }

    pub fn drain_commands_into(&self, commands: &mut Vec<RuntimeCommand>) {
        commands.clear();
        let mut state = lock(&self.host);
        std::mem::swap(commands, &mut state.commands);
    }
}

fn ogma_number(
    context: &mut HostCallContext<'_>,
    value: OgmaValue,
) -> std::result::Result<f32, HostError> {
    context
        .to_number(value)
        .map(|number| number as f32)
        .map_err(HostError::Runtime)
}

fn ogma_property_number(
    context: &mut HostCallContext<'_>,
    object: OgmaValue,
    name: &str,
) -> std::result::Result<f32, HostError> {
    let value = context
        .read_property(object, name)
        .map_err(HostError::Runtime)?;
    ogma_number(context, value)
}

fn ogma_argument_number(
    context: &mut HostCallContext<'_>,
    arguments: &[OgmaValue],
    index: usize,
) -> std::result::Result<f32, HostError> {
    let value = arguments
        .get(index)
        .copied()
        .unwrap_or_else(OgmaValue::undefined);
    ogma_number(context, value)
}

fn ogma_string(
    context: &mut HostCallContext<'_>,
    value: OgmaValue,
) -> std::result::Result<String, HostError> {
    let units = context.string_utf16(value).map_err(HostError::Runtime)?;
    String::from_utf16(units).map_err(|_| context.type_error("expected a valid UTF-16 String"))
}

fn ogma_property_string(
    context: &mut HostCallContext<'_>,
    object: OgmaValue,
    name: &str,
) -> std::result::Result<String, HostError> {
    let value = context
        .read_property(object, name)
        .map_err(HostError::Runtime)?;
    ogma_string(context, value)
}

fn ogma_argument_string(
    context: &mut HostCallContext<'_>,
    arguments: &[OgmaValue],
    index: usize,
) -> std::result::Result<String, HostError> {
    let value = arguments
        .get(index)
        .copied()
        .unwrap_or_else(OgmaValue::undefined);
    ogma_string(context, value)
}

fn ogma_property_bool(
    context: &mut HostCallContext<'_>,
    object: OgmaValue,
    name: &str,
) -> std::result::Result<bool, HostError> {
    let value = context
        .read_property(object, name)
        .map_err(HostError::Runtime)?;
    Ok(value.as_boolean().unwrap_or(false))
}

fn ogma_allocate_entity_id(
    context: &mut HostCallContext<'_>,
    state: &mut HostState,
) -> std::result::Result<u32, HostError> {
    let entity_id = state.next_entity_id;
    state.next_entity_id = state
        .next_entity_id
        .checked_add(1)
        .ok_or_else(|| context.range_error("entity ID space exhausted"))?;
    Ok(entity_id)
}

fn ogma_color(
    context: &mut HostCallContext<'_>,
    config: OgmaValue,
) -> std::result::Result<[f32; 4], HostError> {
    Ok([
        ogma_property_number(context, config, "r")?,
        ogma_property_number(context, config, "g")?,
        ogma_property_number(context, config, "b")?,
        ogma_property_number(context, config, "a")?,
    ])
}

fn ogma_body_type(
    context: &mut HostCallContext<'_>,
    config: OgmaValue,
) -> std::result::Result<RigidBodyKind, HostError> {
    let name = ogma_property_string(context, config, "bodyType")?;
    RigidBodyKind::parse(&name)
        .map_err(|_| context.type_error("bodyType must be static, kinematic or dynamic"))
}

fn ogma_material(
    context: &mut HostCallContext<'_>,
    config: OgmaValue,
) -> std::result::Result<PhysicsMaterial, HostError> {
    Ok(PhysicsMaterial {
        density: ogma_property_number(context, config, "density")?,
        friction: ogma_property_number(context, config, "friction")?,
        restitution: ogma_property_number(context, config, "restitution")?,
        gravity_scale: ogma_property_number(context, config, "gravityScale")?,
        bullet: ogma_property_bool(context, config, "bullet")?,
    })
}

fn register_ogma_host_function<F>(
    context: &mut OwnedContext,
    target: OgmaValue,
    property: &'static str,
    function_id: u64,
    callback_name: &'static str,
    callback: F,
) -> Result<()>
where
    F: for<'a> Fn(
            &mut HostCallContext<'a>,
            &[OgmaValue],
        ) -> std::result::Result<HostCallCompletion, HostError>
        + 'static,
{
    let slot = context
        .register_host_function(
            HostFunctionDescriptor::new(function_id, callback_name),
            callback,
        )
        .map_err(|error| {
            anyhow::anyhow!("register Ogma host function {callback_name}: {error:?}")
        })?;
    let handle = context
        .create_host_function(slot)
        .map_err(|error| anyhow::anyhow!("create Ogma host function {callback_name}: {error:?}"))?;
    let value = context.resolve(handle)?;
    let define = context.define_own_data_property(target, property, value);
    let release = context.release(handle);
    define?;
    release?;
    Ok(())
}

fn create_ogma_object(
    context: &mut OwnedContext,
) -> Result<(OgmaValue, ogma_embedding::PersistentHandle)> {
    let object = context.create_object()?;
    let root = context.persist(object)?;
    Ok((object, root))
}

fn install_ogma_engine_api(
    context: &mut OwnedContext,
    host: &Arc<Mutex<HostState>>,
    audio_queue: &Arc<ArrayQueue<f32>>,
) -> Result<()> {
    let (engine, engine_root) = create_ogma_object(context)?;
    let (entities, entities_root) = create_ogma_object(context)?;
    let (physics, physics_root) = create_ogma_object(context)?;
    let (input, input_root) = create_ogma_object(context)?;
    let (gamepad, gamepad_root) = create_ogma_object(context)?;
    let (time, time_root) = create_ogma_object(context)?;
    let (audio, audio_root) = create_ogma_object(context)?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        entities,
        "createRectangle",
        0xC001,
        "engine.entities.createRectangle",
        move |context, args| {
            let config = args.first().copied().unwrap_or_else(OgmaValue::undefined);
            let x = ogma_property_number(context, config, "x")?;
            let y = ogma_property_number(context, config, "y")?;
            let width = ogma_property_number(context, config, "width")?;
            let height = ogma_property_number(context, config, "height")?;
            let color = ogma_color(context, config)?;
            let mut host = lock(&state);
            let entity_id = ogma_allocate_entity_id(context, &mut host)?;
            host.commands.push(RuntimeCommand::CreateRectangle {
                entity_id,
                x,
                y,
                width,
                height,
                color,
            });
            Ok(HostCallCompletion::Normal(OgmaValue::number(f64::from(
                entity_id,
            ))))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        entities,
        "createCircle",
        0xC002,
        "engine.entities.createCircle",
        move |context, args| {
            let config = args.first().copied().unwrap_or_else(OgmaValue::undefined);
            let x = ogma_property_number(context, config, "x")?;
            let y = ogma_property_number(context, config, "y")?;
            let radius = ogma_property_number(context, config, "radius")?;
            let color = ogma_color(context, config)?;
            let mut host = lock(&state);
            let entity_id = ogma_allocate_entity_id(context, &mut host)?;
            host.commands.push(RuntimeCommand::CreateCircle {
                entity_id,
                x,
                y,
                radius,
                color,
            });
            Ok(HostCallCompletion::Normal(OgmaValue::number(f64::from(
                entity_id,
            ))))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        entities,
        "createText",
        0xC003,
        "engine.entities.createText",
        move |context, args| {
            let config = args.first().copied().unwrap_or_else(OgmaValue::undefined);
            let value = ogma_property_string(context, config, "value")?;
            let x = ogma_property_number(context, config, "x")?;
            let y = ogma_property_number(context, config, "y")?;
            let scale = ogma_property_number(context, config, "scale")?;
            let color = ogma_color(context, config)?;
            let mut host = lock(&state);
            let entity_id = ogma_allocate_entity_id(context, &mut host)?;
            host.commands.push(RuntimeCommand::CreateText {
                entity_id,
                value,
                x,
                y,
                scale,
                color,
            });
            Ok(HostCallCompletion::Normal(OgmaValue::number(f64::from(
                entity_id,
            ))))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        entities,
        "setPosition",
        0xC004,
        "engine.entities.setPosition",
        move |context, args| {
            let entity_id = ogma_argument_number(context, args, 0)? as u32;
            let x = ogma_argument_number(context, args, 1)?;
            let y = ogma_argument_number(context, args, 2)?;
            lock(&state)
                .commands
                .push(RuntimeCommand::SetPosition { entity_id, x, y });
            Ok(HostCallCompletion::Normal(OgmaValue::undefined()))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        entities,
        "setText",
        0xC005,
        "engine.entities.setText",
        move |context, args| {
            let entity_id = ogma_argument_number(context, args, 0)? as u32;
            let value = ogma_argument_string(context, args, 1)?;
            lock(&state)
                .commands
                .push(RuntimeCommand::SetText { entity_id, value });
            Ok(HostCallCompletion::Normal(OgmaValue::undefined()))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        entities,
        "destroy",
        0xC006,
        "engine.entities.destroy",
        move |context, args| {
            let entity_id = ogma_argument_number(context, args, 0)? as u32;
            lock(&state)
                .commands
                .push(RuntimeCommand::DestroyEntity { entity_id });
            Ok(HostCallCompletion::Normal(OgmaValue::undefined()))
        },
    )?;

    for (property, function_id, callback_name, axis) in [
        (
            "getPositionX",
            0xC007,
            "engine.entities.getPositionX",
            0usize,
        ),
        (
            "getPositionY",
            0xC008,
            "engine.entities.getPositionY",
            1usize,
        ),
    ] {
        let state = Arc::clone(host);
        register_ogma_host_function(
            context,
            entities,
            property,
            function_id,
            callback_name,
            move |context, args| {
                let entity_id = ogma_argument_number(context, args, 0)? as u32;
                let position = lock(&state).frame.positions.get(&entity_id).copied();
                let value = position.map_or_else(OgmaValue::undefined, |p| {
                    OgmaValue::number(f64::from(p[axis]))
                });
                let _ = context;
                Ok(HostCallCompletion::Normal(value))
            },
        )?;
    }

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        entities,
        "readPositions",
        0xC009,
        "engine.entities.readPositions",
        move |context, args| {
            let ids = args.first().copied().unwrap_or_else(OgmaValue::undefined);
            let output = args.get(1).copied().unwrap_or_else(OgmaValue::undefined);
            let id_count = context.array_length(ids).map_err(HostError::Runtime)?;
            let state = lock(&state);
            let required = id_count.saturating_mul(2);
            if context.array_length(output).map_err(HostError::Runtime)? != required {
                return Err(context
                    .type_error("output must be an Array with entityIds.length * 2 elements"));
            }
            for index in 0..id_count {
                let raw_id = context
                    .read_array_element(ids, index)
                    .map_err(HostError::Runtime)?;
                let entity_id = context.to_number(raw_id).map_err(HostError::Runtime)? as u32;
                let position = state
                    .frame
                    .positions
                    .get(&entity_id)
                    .copied()
                    .unwrap_or([0.0, 0.0]);
                context
                    .write_array_element(
                        output,
                        index * 2,
                        OgmaValue::number(f64::from(position[0])),
                    )
                    .map_err(HostError::Runtime)?;
                context
                    .write_array_element(
                        output,
                        index * 2 + 1,
                        OgmaValue::number(f64::from(position[1])),
                    )
                    .map_err(HostError::Runtime)?;
            }
            Ok(HostCallCompletion::Normal(OgmaValue::undefined()))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        physics,
        "createBox",
        0xC010,
        "engine.physics.createBox",
        move |context, args| {
            let config = args.first().copied().unwrap_or_else(OgmaValue::undefined);
            let entity_id = ogma_property_number(context, config, "entityId")? as u32;
            let x = ogma_property_number(context, config, "x")?;
            let y = ogma_property_number(context, config, "y")?;
            let width = ogma_property_number(context, config, "width")?;
            let height = ogma_property_number(context, config, "height")?;
            let body_type = ogma_body_type(context, config)?;
            let material = ogma_material(context, config)?;
            lock(&state).commands.push(RuntimeCommand::CreateBoxBody {
                entity_id,
                position: [x, y],
                size: [width, height],
                body_type,
                material,
            });
            Ok(HostCallCompletion::Normal(OgmaValue::undefined()))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        physics,
        "createCircle",
        0xC011,
        "engine.physics.createCircle",
        move |context, args| {
            let config = args.first().copied().unwrap_or_else(OgmaValue::undefined);
            let entity_id = ogma_property_number(context, config, "entityId")? as u32;
            let x = ogma_property_number(context, config, "x")?;
            let y = ogma_property_number(context, config, "y")?;
            let radius = ogma_property_number(context, config, "radius")?;
            let body_type = ogma_body_type(context, config)?;
            let material = ogma_material(context, config)?;
            lock(&state)
                .commands
                .push(RuntimeCommand::CreateCircleBody {
                    entity_id,
                    position: [x, y],
                    radius,
                    body_type,
                    material,
                });
            Ok(HostCallCompletion::Normal(OgmaValue::undefined()))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        physics,
        "setLinearVelocity",
        0xC012,
        "engine.physics.setLinearVelocity",
        move |context, args| {
            let entity_id = ogma_argument_number(context, args, 0)? as u32;
            let x = ogma_argument_number(context, args, 1)?;
            let y = ogma_argument_number(context, args, 2)?;
            lock(&state)
                .commands
                .push(RuntimeCommand::SetLinearVelocity {
                    entity_id,
                    velocity: [x, y],
                });
            Ok(HostCallCompletion::Normal(OgmaValue::undefined()))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        physics,
        "setPosition",
        0xC013,
        "engine.physics.setPosition",
        move |context, args| {
            let entity_id = ogma_argument_number(context, args, 0)? as u32;
            let x = ogma_argument_number(context, args, 1)?;
            let y = ogma_argument_number(context, args, 2)?;
            lock(&state).commands.push(RuntimeCommand::SetBodyPosition {
                entity_id,
                position: [x, y],
            });
            Ok(HostCallCompletion::Normal(OgmaValue::undefined()))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        physics,
        "destroyBody",
        0xC014,
        "engine.physics.destroyBody",
        move |context, args| {
            let entity_id = ogma_argument_number(context, args, 0)? as u32;
            lock(&state)
                .commands
                .push(RuntimeCommand::DestroyBody { entity_id });
            Ok(HostCallCompletion::Normal(OgmaValue::undefined()))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        physics,
        "collisionCount",
        0xC015,
        "engine.physics.collisionCount",
        move |_context, _args| {
            let count = lock(&state).frame.collisions.len() as u32;
            Ok(HostCallCompletion::Normal(OgmaValue::number(f64::from(
                count,
            ))))
        },
    )?;

    for (property, function_id, callback_name, entity_index) in [
        (
            "collisionEntityA",
            0xC016,
            "engine.physics.collisionEntityA",
            true,
        ),
        (
            "collisionEntityB",
            0xC017,
            "engine.physics.collisionEntityB",
            false,
        ),
    ] {
        let state = Arc::clone(host);
        register_ogma_host_function(
            context,
            physics,
            property,
            function_id,
            callback_name,
            move |context, args| {
                let index = ogma_argument_number(context, args, 0)? as usize;
                let value = lock(&state).frame.collisions.get(index).map(|event| {
                    if entity_index {
                        event.entity_a
                    } else {
                        event.entity_b
                    }
                });
                Ok(HostCallCompletion::Normal(
                    value.map_or_else(OgmaValue::undefined, |id| OgmaValue::number(f64::from(id))),
                ))
            },
        )?;
    }

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        input,
        "isDown",
        0xC020,
        "engine.input.isDown",
        move |context, args| {
            let key = ogma_argument_string(context, args, 0)?;
            Ok(HostCallCompletion::Normal(OgmaValue::boolean(
                lock(&state).frame.keys_down.contains(&key),
            )))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        input,
        "wasPressed",
        0xC021,
        "engine.input.wasPressed",
        move |context, args| {
            let key = ogma_argument_string(context, args, 0)?;
            Ok(HostCallCompletion::Normal(OgmaValue::boolean(
                lock(&state).frame.keys_pressed.contains(&key),
            )))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        gamepad,
        "connected",
        0xC022,
        "engine.input.gamepad.connected",
        move |_context, _args| {
            Ok(HostCallCompletion::Normal(OgmaValue::boolean(
                lock(&state).frame.gamepad.connected,
            )))
        },
    )?;
    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        gamepad,
        "leftStickX",
        0xC023,
        "engine.input.gamepad.leftStickX",
        move |_context, _args| {
            Ok(HostCallCompletion::Normal(OgmaValue::number(f64::from(
                lock(&state).frame.gamepad.left_stick_x,
            ))))
        },
    )?;
    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        gamepad,
        "isDown",
        0xC024,
        "engine.input.gamepad.isDown",
        move |context, args| {
            let button = ogma_argument_string(context, args, 0)?;
            Ok(HostCallCompletion::Normal(OgmaValue::boolean(
                lock(&state).frame.gamepad.is_down_named(&button),
            )))
        },
    )?;
    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        gamepad,
        "wasPressed",
        0xC025,
        "engine.input.gamepad.wasPressed",
        move |context, args| {
            let button = ogma_argument_string(context, args, 0)?;
            Ok(HostCallCompletion::Normal(OgmaValue::boolean(
                lock(&state).frame.gamepad.was_pressed_named(&button),
            )))
        },
    )?;

    let state = Arc::clone(host);
    register_ogma_host_function(
        context,
        time,
        "deltaSeconds",
        0xC030,
        "engine.time.deltaSeconds",
        move |_context, _args| {
            Ok(HostCallCompletion::Normal(OgmaValue::number(f64::from(
                lock(&state).frame.delta_seconds,
            ))))
        },
    )?;

    let queue = Arc::clone(audio_queue);
    register_ogma_host_function(
        context,
        audio,
        "playTone",
        0xC040,
        "engine.audio.playTone",
        move |context, args| {
            let frequency = ogma_argument_number(context, args, 0)?;
            let duration = ogma_argument_number(context, args, 1)?;
            let volume = ogma_argument_number(context, args, 2)?;
            Ok(HostCallCompletion::Normal(OgmaValue::boolean(
                enqueue_tone(&queue, frequency, duration, volume),
            )))
        },
    )?;

    for (parent, property, child, root) in [
        (engine, "entities", entities, entities_root),
        (engine, "physics", physics, physics_root),
        (engine, "input", input, input_root),
        (engine, "time", time, time_root),
        (engine, "audio", audio, audio_root),
        (input, "gamepad", gamepad, gamepad_root),
    ] {
        context.define_own_data_property(parent, property, child)?;
        context.release(root)?;
    }

    let global = context.global_this()?;
    context.define_own_data_property(global, "engine", engine)?;
    context.release(engine_root)?;
    Ok(())
}

pub struct OgmaScriptEngine {
    context: OwnedContext,
    hooks: HashMap<GameHookKey, String>,
    host: Arc<Mutex<HostState>>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum GameHookKey {
    Initialize,
    Update,
    Shutdown,
}

impl GameHookKey {
    fn name(self) -> &'static str {
        match self {
            Self::Initialize => "__ogma_initialize",
            Self::Update => "__ogma_update",
            Self::Shutdown => "__ogma_shutdown",
        }
    }
}

impl OgmaScriptEngine {
    pub fn new(script_path: &Path, audio_queue: Arc<ArrayQueue<f32>>) -> Result<Self> {
        let source = fs::read_to_string(script_path)
            .with_context(|| format!("read game script {}", script_path.display()))?;
        let is_typescript = script_path
            .extension()
            .is_some_and(|extension| extension == "ts" || extension == "tsx");
        Self::from_source_with_language(&source, audio_queue, is_typescript)
    }

    pub fn from_source(source: &str, audio_queue: Arc<ArrayQueue<f32>>) -> Result<Self> {
        Self::from_source_with_language(source, audio_queue, false)
    }

    fn from_source_with_language(
        source: &str,
        audio_queue: Arc<ArrayQueue<f32>>,
        is_typescript: bool,
    ) -> Result<Self> {
        let wrapped = format!(
            "{source}\n\
             function __ogma_initialize() {{ if (globalThis.game && typeof globalThis.game.initialize === 'function') globalThis.game.initialize(globalThis.engine); }}\n\
             function __ogma_update() {{ if (globalThis.game && typeof globalThis.game.update === 'function') globalThis.game.update(globalThis.engine); }}\n\
             function __ogma_shutdown() {{ if (globalThis.game && typeof globalThis.game.shutdown === 'function') globalThis.game.shutdown(globalThis.engine); }}\n"
        );
        let allocator = Allocator::default();
        let source_file = OgmaSourceFile::new(
            "brick-breaker",
            if is_typescript {
                "memory:///brick-breaker.ts"
            } else {
                "memory:///brick-breaker.js"
            },
            None,
            wrapped.as_str(),
        )
        .map_err(|error| anyhow::anyhow!("create Ogma source file: {error:?}"))?;
        let parsed = if is_typescript {
            parse_typescript(
                &allocator,
                &source_file,
                ParseRequestOptions::default(),
                false,
            )
        } else {
            parse(&allocator, &source_file, ParseRequestOptions::default())
        }
        .map_err(|error| anyhow::anyhow!("parse Brick Breaker script with Ogma: {error:?}"))?;
        let compiled = compile_to_bytecode(&parsed)
            .map_err(|error| anyhow::anyhow!("lower Brick Breaker to verified OGMB: {error:?}"))?;
        let artifacts: Vec<Vec<u8>> = compiled
            .functions
            .iter()
            .map(|function| function.artifact.bytes.clone())
            .collect();

        let engine = OgmaEngine::new(OgmaEngineConfig::default())
            .map_err(|error| anyhow::anyhow!("create Ogma Engine: {error:?}"))?;
        let mut context = engine
            .create_owned_context()
            .map_err(|error| anyhow::anyhow!("create owned Ogma Context: {error:?}"))?;
        let host = Arc::new(Mutex::new(HostState {
            next_entity_id: 1,
            ..HostState::default()
        }));
        install_ogma_engine_api(&mut context, &host, &audio_queue)
            .context("install Brick Breaker host API")?;

        context
            .load_module(artifacts)
            .map_err(|error| anyhow::anyhow!("load verified Brick Breaker OGMB: {error:?}"))?;
        let functions = context
            .functions()
            .map_err(|error| anyhow::anyhow!("list Brick Breaker functions: {error:?}"))?;
        let program = compiled
            .functions
            .first()
            .context("OGMB has no program function")?;
        let report = context
            .execute_persistent(&program.id, &[], ExecutionRequest::default())
            .map_err(|error| anyhow::anyhow!("evaluate Brick Breaker script in Ogma: {error:?}"))?;
        Self::finish_completion(&mut context, report.completion, "evaluate game script")?;

        let mut hooks = HashMap::new();
        for hook in [
            GameHookKey::Initialize,
            GameHookKey::Update,
            GameHookKey::Shutdown,
        ] {
            if let Some(function) = functions
                .iter()
                .find(|function| function.name == hook.name())
            {
                hooks.insert(hook, function.id.clone());
            }
        }
        Ok(Self {
            context,
            hooks,
            host,
        })
    }

    fn finish_completion(
        context: &mut OwnedContext,
        completion: PersistentCompletion,
        action: &str,
    ) -> Result<()> {
        match completion {
            PersistentCompletion::Return(handle) => {
                context
                    .release(handle)
                    .context("release Ogma completion value")?;
                Ok(())
            }
            PersistentCompletion::Throw(handle) => {
                let value = context.resolve(handle).context("resolve Ogma exception")?;
                let message = context
                    .read_string_utf16(value)
                    .ok()
                    .and_then(|units| String::from_utf16(&units).ok())
                    .unwrap_or_else(|| format!("non-string Ogma exception {value:?}"));
                context.release(handle).ok();
                anyhow::bail!("{action}: {message}")
            }
            PersistentCompletion::Interrupted(reason) => {
                anyhow::bail!("{action} interrupted by Ogma: {reason:?}")
            }
        }
    }

    fn call_hook(&mut self, hook: GameHookKey) -> Result<()> {
        let Some(function_id) = self.hooks.get(&hook).cloned() else {
            return Ok(());
        };
        // The lifecycle host consumes only completion. Avoid rebuilding a full
        // source-map snapshot for every hot update() invocation.
        let report = self
            .context
            .execute_persistent(
                &function_id,
                &[],
                ExecutionRequest {
                    capture_last_location: false,
                    ..ExecutionRequest::default()
                },
            )
            .map_err(|error| anyhow::anyhow!("execute {}() in Ogma: {error:?}", hook.name()))?;
        Self::finish_completion(&mut self.context, report.completion, hook.name())
    }

    pub fn initialize(&mut self) -> Result<()> {
        self.call_hook(GameHookKey::Initialize)
    }

    pub fn update(&mut self) -> Result<()> {
        self.call_hook(GameHookKey::Update)
    }

    pub fn shutdown(&mut self) -> Result<()> {
        self.call_hook(GameHookKey::Shutdown)
    }

    pub fn set_frame(
        &self,
        delta_seconds: f32,
        keys_down: HashSet<String>,
        keys_pressed: HashSet<String>,
        positions: HashMap<u32, [f32; 2]>,
        collisions: Vec<CollisionEvent>,
    ) {
        let mut state = lock(&self.host);
        state.frame.delta_seconds = delta_seconds;
        state.frame.keys_down = keys_down;
        state.frame.keys_pressed = keys_pressed;
        state.frame.gamepad = GamepadState::default();
        state.frame.positions = positions;
        state.frame.collisions = collisions;
    }

    pub fn set_gamepad_state(&self, gamepad: GamepadState) {
        lock(&self.host).frame.gamepad = gamepad;
    }

    pub fn update_frame(
        &mut self,
        delta_seconds: f32,
        keys_down: &mut HashSet<String>,
        keys_pressed: &mut HashSet<String>,
        gamepad: GamepadState,
        positions: &mut HashMap<u32, [f32; 2]>,
        collisions: &mut Vec<CollisionEvent>,
    ) -> Result<()> {
        {
            let mut state = lock(&self.host);
            state.frame.delta_seconds = delta_seconds;
            std::mem::swap(&mut state.frame.keys_down, keys_down);
            std::mem::swap(&mut state.frame.keys_pressed, keys_pressed);
            state.frame.gamepad = gamepad;
            std::mem::swap(&mut state.frame.positions, positions);
            std::mem::swap(&mut state.frame.collisions, collisions);
        }
        let result = self.update();
        {
            let mut state = lock(&self.host);
            std::mem::swap(&mut state.frame.keys_down, keys_down);
            std::mem::swap(&mut state.frame.keys_pressed, keys_pressed);
            std::mem::swap(&mut state.frame.positions, positions);
            std::mem::swap(&mut state.frame.collisions, collisions);
        }
        result
    }

    pub fn drain_commands(&self) -> Vec<RuntimeCommand> {
        std::mem::take(&mut lock(&self.host).commands)
    }

    pub fn drain_commands_into(&self, commands: &mut Vec<RuntimeCommand>) {
        commands.clear();
        let mut state = lock(&self.host);
        std::mem::swap(commands, &mut state.commands);
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ScriptBackend {
    #[default]
    QuickJs,
    Ogma,
}

impl ScriptBackend {
    pub fn from_env() -> Result<Self> {
        match std::env::var("CGE_SCRIPT_BACKEND")
            .unwrap_or_else(|_| "quickjs".to_owned())
            .to_ascii_lowercase()
            .as_str()
        {
            "quickjs" | "quickjs-ng" => Ok(Self::QuickJs),
            "ogma" => Ok(Self::Ogma),
            value => {
                anyhow::bail!("unsupported CGE_SCRIPT_BACKEND={value:?}; expected quickjs or ogma")
            }
        }
    }
}

pub enum ScriptRuntime {
    QuickJs(ScriptEngine),
    Ogma(Box<OgmaScriptEngine>),
}

impl ScriptRuntime {
    pub fn new(
        script_path: &Path,
        audio_queue: Arc<ArrayQueue<f32>>,
        backend: ScriptBackend,
    ) -> Result<Self> {
        match backend {
            ScriptBackend::QuickJs => {
                Ok(Self::QuickJs(ScriptEngine::new(script_path, audio_queue)?))
            }
            ScriptBackend::Ogma => Ok(Self::Ogma(Box::new(OgmaScriptEngine::new(
                script_path,
                audio_queue,
            )?))),
        }
    }

    pub fn backend(&self) -> ScriptBackend {
        match self {
            Self::QuickJs(_) => ScriptBackend::QuickJs,
            Self::Ogma(_) => ScriptBackend::Ogma,
        }
    }

    pub fn initialize(&mut self) -> Result<()> {
        match self {
            Self::QuickJs(script) => script.initialize(),
            Self::Ogma(script) => script.initialize(),
        }
    }

    pub fn set_frame(
        &self,
        delta_seconds: f32,
        keys_down: HashSet<String>,
        keys_pressed: HashSet<String>,
        positions: HashMap<u32, [f32; 2]>,
        collisions: Vec<CollisionEvent>,
    ) {
        match self {
            Self::QuickJs(script) => script.set_frame(
                delta_seconds,
                keys_down,
                keys_pressed,
                positions,
                collisions,
            ),
            Self::Ogma(script) => script.set_frame(
                delta_seconds,
                keys_down,
                keys_pressed,
                positions,
                collisions,
            ),
        }
    }

    pub fn set_gamepad_state(&self, gamepad: GamepadState) {
        match self {
            Self::QuickJs(script) => script.set_gamepad_state(gamepad),
            Self::Ogma(script) => script.set_gamepad_state(gamepad),
        }
    }

    pub fn update_frame(
        &mut self,
        delta_seconds: f32,
        keys_down: &mut HashSet<String>,
        keys_pressed: &mut HashSet<String>,
        gamepad: GamepadState,
        positions: &mut HashMap<u32, [f32; 2]>,
        collisions: &mut Vec<CollisionEvent>,
    ) -> Result<()> {
        match self {
            Self::QuickJs(script) => script.update_frame(
                delta_seconds,
                keys_down,
                keys_pressed,
                gamepad,
                positions,
                collisions,
            ),
            Self::Ogma(script) => script.update_frame(
                delta_seconds,
                keys_down,
                keys_pressed,
                gamepad,
                positions,
                collisions,
            ),
        }
    }

    pub fn drain_commands(&self) -> Vec<RuntimeCommand> {
        match self {
            Self::QuickJs(script) => script.drain_commands(),
            Self::Ogma(script) => script.drain_commands(),
        }
    }

    pub fn drain_commands_into(&self, commands: &mut Vec<RuntimeCommand>) {
        match self {
            Self::QuickJs(script) => script.drain_commands_into(commands),
            Self::Ogma(script) => script.drain_commands_into(commands),
        }
    }

    pub fn shutdown(&mut self) -> Result<()> {
        match self {
            Self::QuickJs(script) => script.shutdown(),
            Self::Ogma(script) => script.shutdown(),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn allocate_entity_id(state: &mut HostState) -> rquickjs::Result<u32> {
    let entity_id = state.next_entity_id;
    state.next_entity_id = state
        .next_entity_id
        .checked_add(1)
        .ok_or_else(|| rquickjs::Error::new_from_js("entity id", "u32 overflow"))?;
    Ok(entity_id)
}

fn parse_body_type(value: &str) -> rquickjs::Result<RigidBodyKind> {
    RigidBodyKind::parse(value).map_err(|_| {
        rquickjs::Error::new_from_js("body type", "expected static, kinematic or dynamic")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn audio_queue() -> Arc<ArrayQueue<f32>> {
        Arc::new(ArrayQueue::new(32_768))
    }

    #[test]
    fn gamepad_host_api_exposes_connection_axis_and_edge_triggered_buttons() {
        let script_source = r#"
            globalThis.game = {
                initialize() {},
                update(engine) {
                    this.connected = engine.input.gamepad.connected();
                    this.axis = engine.input.gamepad.leftStickX();
                    this.southDown = engine.input.gamepad.isDown("South");
                    this.southPressed = engine.input.gamepad.wasPressed("South");
                    this.dpadLeftDown = engine.input.gamepad.isDown("DPadLeft");
                    this.dpadLeftPressed = engine.input.gamepad.wasPressed("DPadLeft");
                },
                shutdown() {}
            };
        "#;
        let script = ScriptEngine::from_source(script_source, audio_queue()).unwrap();
        script.set_gamepad_state(GamepadState {
            connected: true,
            left_stick_x: -0.625,
            south_down: true,
            south_pressed: true,
            dpad_left_down: true,
            dpad_left_pressed: false,
            ..GamepadState::default()
        });
        script.update().unwrap();

        let game = script.hooks.game.as_ref().unwrap().clone();
        script
            .context
            .with(|ctx| -> rquickjs::Result<()> {
                let game = game.restore(&ctx)?;
                assert!(game.get::<_, bool>("connected")?);
                assert_eq!(game.get::<_, f32>("axis")?, -0.625);
                assert!(game.get::<_, bool>("southDown")?);
                assert!(game.get::<_, bool>("southPressed")?);
                assert!(game.get::<_, bool>("dpadLeftDown")?);
                assert!(!game.get::<_, bool>("dpadLeftPressed")?);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn javascript_owns_game_creation_physics_and_audio_commands() {
        let source = r#"
            globalThis.game = {
                initialize() {
                    const kinematicEntity = engine.entities.createRectangle({
                        x: 0, y: -3, width: 1.4, height: 0.2,
                        r: 0.2, g: 0.8, b: 1, a: 1
                    });
                    engine.physics.createBox({
                        entityId: kinematicEntity, x: 0, y: -3, width: 1.4, height: 0.2,
                        bodyType: "kinematic", density: 0, friction: 0,
                        restitution: 0.9, gravityScale: 0, bullet: false
                    });
                    this.audioAccepted = engine.audio.playTone(440, 0.05, 0.2);
                    this.invalidAudioAccepted = engine.audio.playTone(0, 0.05, 0.2);
                },
                update() {
                    if (engine.input.wasPressed("Space")) {
                        engine.physics.setLinearVelocity(1, 2, 4);
                    }
                },
                shutdown() {}
            };
        "#;
        let queue = audio_queue();
        let script = ScriptEngine::from_source(source, Arc::clone(&queue)).unwrap();

        script.initialize().unwrap();
        let commands = script.drain_commands();
        assert!(commands.iter().any(|command| matches!(
            command,
            RuntimeCommand::CreateRectangle { entity_id: 1, .. }
        )));
        assert!(commands.iter().any(|command| matches!(
            command,
            RuntimeCommand::CreateBoxBody {
                entity_id: 1,
                body_type: RigidBodyKind::Kinematic,
                ..
            }
        )));
        assert!(!queue.is_empty());
        let (audio_accepted, invalid_audio_accepted) = script
            .context
            .with(|ctx| {
                let game: Object<'_> = ctx.globals().get("game")?;
                Ok::<_, rquickjs::Error>((
                    game.get::<_, bool>("audioAccepted")?,
                    game.get::<_, bool>("invalidAudioAccepted")?,
                ))
            })
            .unwrap();
        assert!(audio_accepted);
        assert!(!invalid_audio_accepted);

        script.set_frame(
            1.0 / 60.0,
            HashSet::new(),
            HashSet::from(["Space".to_owned()]),
            HashMap::new(),
            Vec::new(),
        );
        script.update().unwrap();
        assert!(script.drain_commands().iter().any(|command| matches!(
            command,
            RuntimeCommand::SetLinearVelocity {
                entity_id: 1,
                velocity: [2.0, 4.0]
            }
        )));
    }

    #[test]
    fn collision_queries_are_repeatable_and_replaced_for_each_frame() {
        let source = r#"
            globalThis.game = {
                firstCount: 0,
                secondCount: 0,
                firstEntityA: 0,
                initialize() {},
                update() {
                    this.firstCount = engine.physics.collisionCount();
                    this.secondCount = engine.physics.collisionCount();
                    this.firstEntityA = engine.physics.collisionEntityA(0) ?? 0;
                },
                shutdown() {}
            };
        "#;
        let script = ScriptEngine::from_source(source, audio_queue()).unwrap();

        script.set_frame(
            1.0 / 60.0,
            HashSet::new(),
            HashSet::new(),
            HashMap::new(),
            vec![CollisionEvent {
                entity_a: 42,
                entity_b: 7,
            }],
        );
        script.update().unwrap();

        let first_frame = script
            .context
            .with(|ctx| {
                let game: Object<'_> = ctx.globals().get("game")?;
                Ok::<_, rquickjs::Error>((
                    game.get::<_, u32>("firstCount")?,
                    game.get::<_, u32>("secondCount")?,
                    game.get::<_, u32>("firstEntityA")?,
                ))
            })
            .unwrap();
        assert_eq!(first_frame, (1, 1, 42));

        script.set_frame(
            1.0 / 60.0,
            HashSet::new(),
            HashSet::new(),
            HashMap::new(),
            Vec::new(),
        );
        script.update().unwrap();

        let next_frame = script
            .context
            .with(|ctx| {
                let game: Object<'_> = ctx.globals().get("game")?;
                Ok::<_, rquickjs::Error>((
                    game.get::<_, u32>("firstCount")?,
                    game.get::<_, u32>("secondCount")?,
                    game.get::<_, u32>("firstEntityA")?,
                ))
            })
            .unwrap();
        assert_eq!(next_frame, (0, 0, 0));
    }

    #[test]
    fn javascript_receives_native_positions_and_collision_events() {
        let source = r#"
            globalThis.game = {
                collisionCount: 0,
                x: 0,
                initialize() {},
                update() {
                    const x = engine.entities.getPositionX(42);
                    const y = engine.entities.getPositionY(42);
                    if (x !== undefined) this.x = x;
                    if (y !== undefined) this.y = y;
                    const count = engine.physics.collisionCount();
                    for (let index = 0; index < count; index += 1) {
                        this.collisionCount += 1;
                        this.lastEntityA = engine.physics.collisionEntityA(index);
                        this.lastEntityB = engine.physics.collisionEntityB(index);
                    }
                },
                shutdown() {}
            };
        "#;
        let script = ScriptEngine::from_source(source, audio_queue()).unwrap();
        script.set_frame(
            0.016,
            HashSet::new(),
            HashSet::new(),
            HashMap::from([(42, [3.0, -2.0])]),
            vec![CollisionEvent {
                entity_a: 42,
                entity_b: 7,
            }],
        );
        script.update().unwrap();

        script
            .context
            .with(|ctx| -> rquickjs::Result<()> {
                let game: Object = ctx.globals().get("game")?;
                assert_eq!(game.get::<_, f32>("x")?, 3.0);
                assert_eq!(game.get::<_, f32>("y")?, -2.0);
                assert_eq!(game.get::<_, u32>("collisionCount")?, 1);
                assert_eq!(game.get::<_, u32>("lastEntityA")?, 42);
                assert_eq!(game.get::<_, u32>("lastEntityB")?, 7);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn cached_lifecycle_hooks_preserve_this_binding_and_engine_argument() {
        let source = r#"
            globalThis.game = {
                calls: 0,
                engineMatches: true,
                initialize(engine) {
                    this.calls += 1;
                    this.engineMatches = this.engineMatches && engine === globalThis.engine;
                },
                update(engine) {
                    this.calls += 1;
                    this.engineMatches = this.engineMatches && engine === globalThis.engine;
                },
                shutdown(engine) {
                    this.calls += 1;
                    this.engineMatches = this.engineMatches && engine === globalThis.engine;
                }
            };
        "#;
        let script = ScriptEngine::from_source(source, audio_queue()).unwrap();
        script.initialize().unwrap();
        script.update().unwrap();
        script.shutdown().unwrap();

        script
            .context
            .with(|ctx| -> rquickjs::Result<()> {
                let game: Object<'_> = ctx.globals().get("game")?;
                assert_eq!(game.get::<_, u32>("calls")?, 3);
                assert!(game.get::<_, bool>("engineMatches")?);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn batch_position_api_fills_reusable_typed_array() {
        let source = r#"
            globalThis.game = {
                output: new Float32Array(4),
                initialize() {},
                update(engine) {
                    engine.entities.readPositions([42, 7], this.output);
                },
                shutdown() {}
            };
        "#;
        let script = ScriptEngine::from_source(source, audio_queue()).unwrap();
        script.set_frame(
            1.0 / 60.0,
            HashSet::new(),
            HashSet::new(),
            HashMap::from([(42, [3.5, -2.25]), (7, [10.0, 4.5])]),
            Vec::new(),
        );
        script.update().unwrap();

        script
            .context
            .with(|ctx| -> rquickjs::Result<()> {
                let values: Vec<f32> = ctx.eval("Array.from(game.output)")?;
                assert_eq!(values, vec![3.5, -2.25, 10.0, 4.5]);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn batch_position_api_fills_reusable_dense_array() {
        let source = r#"
            globalThis.game = {
                output: [0, 0, 0, 0],
                initialize: function() {},
                update: function(engine) {
                    engine.entities.readPositions([42, 7], this.output);
                },
                shutdown: function() {}
            };
        "#;
        let script = ScriptEngine::from_source(source, audio_queue()).unwrap();
        script.set_frame(
            1.0 / 60.0,
            HashSet::new(),
            HashSet::new(),
            HashMap::from([(42, [3.5, -2.25]), (7, [10.0, 4.5])]),
            Vec::new(),
        );
        script.update().unwrap();

        script
            .context
            .with(|ctx| -> rquickjs::Result<()> {
                let values: Vec<f32> = ctx.eval("Array.from(game.output)")?;
                assert_eq!(values, vec![3.5, -2.25, 10.0, 4.5]);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn ogma_batch_position_api_fills_reusable_managed_array() {
        let source = r#"
            globalThis.game = {
                output: [0, 0, 0, 0],
                initialize: function() {},
                update: function(engine) {
                    engine.entities.readPositions([42, 7], this.output);
                },
                shutdown: function() {}
            };
        "#;
        let mut script = OgmaScriptEngine::from_source(source, audio_queue()).unwrap();
        script.set_frame(
            1.0 / 60.0,
            HashSet::new(),
            HashSet::new(),
            HashMap::from([(42, [3.5, -2.25]), (7, [10.0, 4.5])]),
            Vec::new(),
        );
        script.update().expect("Ogma host batch API update");
        let global = script.context.global_this().expect("globalThis");
        let game = script.context.get_property(global, "game").expect("game");
        let output = script.context.get_property(game, "output").expect("output");
        let values = (0..4)
            .map(|index| {
                script
                    .context
                    .get_property(output, &index.to_string())
                    .expect("output element")
                    .as_number()
                    .expect("number element")
            })
            .collect::<Vec<_>>();
        assert_eq!(values, vec![3.5, -2.25, 10.0, 4.5]);
    }

    #[test]
    fn batch_position_api_rejects_mismatched_output_buffer_length() {
        let source = r#"
            globalThis.game = {
                initialize() {},
                update(engine) {
                    engine.entities.readPositions([1, 2], new Float32Array(2));
                },
                shutdown() {}
            };
        "#;
        let script = ScriptEngine::from_source(source, audio_queue()).unwrap();
        assert!(script.update().is_err());
    }
    #[test]
    fn zero_copy_frame_handoff_restores_all_caller_owned_buffers() {
        let source = r#"
            globalThis.game = {
                observed: null,
                initialize() {},
                update(engine) {
                    this.observed = {
                        x: engine.entities.getPositionX(42),
                        down: engine.input.isDown("A"),
                        pressed: engine.input.wasPressed("Space"),
                        collisions: engine.physics.collisionCount()
                    };
                },
                shutdown() {}
            };
        "#;
        let script = ScriptEngine::from_source(source, audio_queue()).unwrap();
        let mut keys_down = HashSet::from([String::from("A")]);
        let mut keys_pressed = HashSet::from([String::from("Space")]);
        let mut positions = HashMap::from([(42, [3.5, -2.25])]);
        let mut collisions = vec![CollisionEvent {
            entity_a: 42,
            entity_b: 7,
        }];

        script
            .update_frame(
                1.0 / 60.0,
                &mut keys_down,
                &mut keys_pressed,
                GamepadState::default(),
                &mut positions,
                &mut collisions,
            )
            .unwrap();

        assert!(keys_down.contains("A"));
        assert!(keys_pressed.contains("Space"));
        assert_eq!(positions.get(&42), Some(&[3.5, -2.25]));
        assert_eq!(collisions.len(), 1);
        assert_eq!((collisions[0].entity_a, collisions[0].entity_b), (42, 7));

        script
            .context
            .with(|ctx| -> rquickjs::Result<()> {
                let game: Object<'_> = ctx.globals().get("game")?;
                let observed: Object<'_> = game.get("observed")?;
                assert_eq!(observed.get::<_, f32>("x")?, 3.5);
                assert!(observed.get::<_, bool>("down")?);
                assert!(observed.get::<_, bool>("pressed")?);
                assert_eq!(observed.get::<_, u32>("collisions")?, 1);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn zero_copy_frame_handoff_restores_buffers_when_script_fails() {
        let source = r#"
            globalThis.game = {
                initialize() {},
                update() { throw new Error("expected test failure"); },
                shutdown() {}
            };
        "#;
        let script = ScriptEngine::from_source(source, audio_queue()).unwrap();
        let mut keys_down = HashSet::from([String::from("D")]);
        let mut keys_pressed = HashSet::new();
        let mut positions = HashMap::from([(5, [1.0, 2.0])]);
        let mut collisions = vec![CollisionEvent {
            entity_a: 5,
            entity_b: 6,
        }];

        assert!(
            script
                .update_frame(
                    1.0 / 60.0,
                    &mut keys_down,
                    &mut keys_pressed,
                    GamepadState::default(),
                    &mut positions,
                    &mut collisions,
                )
                .is_err()
        );
        assert!(keys_down.contains("D"));
        assert!(keys_pressed.is_empty());
        assert_eq!(positions.get(&5), Some(&[1.0, 2.0]));
        assert_eq!(collisions.len(), 1);
        assert_eq!((collisions[0].entity_a, collisions[0].entity_b), (5, 6));
    }
    #[test]
    fn runtime_propagates_script_errors_instead_of_silently_skipping_updates() {
        let script = ScriptEngine::from_source(
            "globalThis.game = { update() { throw new Error('game update failed'); } };",
            audio_queue(),
        )
        .unwrap();
        assert!(script.update().is_err());
    }

    fn game_path(relative: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative)
    }

    fn initial_entity_positions(commands: &[RuntimeCommand]) -> HashMap<u32, [f32; 2]> {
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

    #[test]
    fn ogma_backend_loads_pinned_javascript_and_runs_headless_lifecycle() {
        let audio = Arc::new(ArrayQueue::new(4096));
        let mut script = OgmaScriptEngine::new(&game_path("assets/game.js"), Arc::clone(&audio))
            .expect("pinned game.js compiles and loads on Ogma");
        script.initialize().expect("Ogma initialize hook");

        let initial_commands = script.drain_commands();
        assert!(
            initial_commands.iter().any(|command| matches!(
                command,
                RuntimeCommand::CreateRectangle { .. }
                    | RuntimeCommand::CreateCircle { .. }
                    | RuntimeCommand::CreateText { .. }
            )),
            "game initialization must create scene entities"
        );
        assert!(
            initial_commands.iter().any(|command| matches!(
                command,
                RuntimeCommand::CreateBoxBody { .. } | RuntimeCommand::CreateCircleBody { .. }
            )),
            "game initialization must create physics bodies"
        );

        let mut positions = initial_entity_positions(&initial_commands);
        let mut keys_down = HashSet::new();
        let mut keys_pressed = HashSet::new();
        let mut collisions = Vec::new();
        for _ in 0..3 {
            script
                .update_frame(
                    1.0 / 60.0,
                    &mut keys_down,
                    &mut keys_pressed,
                    GamepadState::default(),
                    &mut positions,
                    &mut collisions,
                )
                .expect("Ogma update hook runs headlessly");
            for command in script.drain_commands() {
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
        script.shutdown().expect("Ogma shutdown hook");
    }

    // Keep the recorded frame inputs explicit to make differential fixtures readable.
    #[allow(clippy::too_many_arguments)]
    fn assert_backend_frame_parity(
        quickjs: &ScriptEngine,
        ogma: &mut OgmaScriptEngine,
        quickjs_positions: &mut HashMap<u32, [f32; 2]>,
        ogma_positions: &mut HashMap<u32, [f32; 2]>,
        delta_seconds: f32,
        keys_down: &[&str],
        keys_pressed: &[&str],
        gamepad: GamepadState,
        collisions: &[CollisionEvent],
    ) -> Vec<RuntimeCommand> {
        let mut quickjs_keys_down = keys_down.iter().map(|key| (*key).to_owned()).collect();
        let mut quickjs_keys_pressed = keys_pressed.iter().map(|key| (*key).to_owned()).collect();
        let mut quickjs_collisions = collisions.to_vec();
        quickjs
            .update_frame(
                delta_seconds,
                &mut quickjs_keys_down,
                &mut quickjs_keys_pressed,
                gamepad,
                quickjs_positions,
                &mut quickjs_collisions,
            )
            .expect("QuickJS frame executes");

        let mut ogma_keys_down = keys_down.iter().map(|key| (*key).to_owned()).collect();
        let mut ogma_keys_pressed = keys_pressed.iter().map(|key| (*key).to_owned()).collect();
        let mut ogma_collisions = collisions.to_vec();
        ogma.update_frame(
            delta_seconds,
            &mut ogma_keys_down,
            &mut ogma_keys_pressed,
            gamepad,
            ogma_positions,
            &mut ogma_collisions,
        )
        .expect("Ogma frame executes");

        let quickjs_commands = quickjs.drain_commands();
        let ogma_commands = ogma.drain_commands();
        assert_eq!(
            quickjs_commands, ogma_commands,
            "both backends must emit identical host commands for the same recorded frame"
        );
        assert_eq!(
            quickjs_keys_down,
            keys_down.iter().map(|key| (*key).to_owned()).collect()
        );
        assert_eq!(
            ogma_keys_down,
            keys_down.iter().map(|key| (*key).to_owned()).collect()
        );
        assert_eq!(
            quickjs_keys_pressed,
            keys_pressed.iter().map(|key| (*key).to_owned()).collect()
        );
        assert_eq!(
            ogma_keys_pressed,
            keys_pressed.iter().map(|key| (*key).to_owned()).collect()
        );
        assert_eq!(quickjs_collisions, collisions);
        assert_eq!(ogma_collisions, collisions);
        ogma_commands
    }

    #[test]
    fn quickjs_and_ogma_emit_identical_commands_for_recorded_game_frames() {
        let quickjs = ScriptEngine::new(&game_path("assets/game.js"), audio_queue())
            .expect("pinned game.js loads on QuickJS-NG");
        let mut ogma = OgmaScriptEngine::new(&game_path("assets/game.js"), audio_queue())
            .expect("pinned game.js loads on Ogma");

        quickjs.initialize().expect("QuickJS initialize");
        ogma.initialize().expect("Ogma initialize");
        let quickjs_initial = quickjs.drain_commands();
        let ogma_initial = ogma.drain_commands();
        assert_eq!(
            quickjs_initial, ogma_initial,
            "both backends must create the same entities and physics bodies during initialization"
        );

        let ball_id = quickjs_initial
            .iter()
            .find_map(|command| match command {
                RuntimeCommand::CreateCircle { entity_id, .. } => Some(*entity_id),
                _ => None,
            })
            .expect("initial scene contains the ball");
        let brick_id = quickjs_initial
            .iter()
            .find_map(|command| match command {
                RuntimeCommand::CreateRectangle {
                    entity_id,
                    width,
                    height,
                    ..
                } if (*width - 0.88).abs() < f32::EPSILON
                    && (*height - 0.32).abs() < f32::EPSILON =>
                {
                    Some(*entity_id)
                }
                _ => None,
            })
            .expect("initial scene contains bricks");

        let mut quickjs_positions = initial_entity_positions(&quickjs_initial);
        let mut ogma_positions = initial_entity_positions(&ogma_initial);

        // A recorded sequence covers keyboard launch, digital paddle input,
        // analog/d-pad gamepad input, and one ball/brick collision.
        assert_backend_frame_parity(
            &quickjs,
            &mut ogma,
            &mut quickjs_positions,
            &mut ogma_positions,
            1.0 / 60.0,
            &[],
            &["Space"],
            GamepadState::default(),
            &[],
        );
        assert_backend_frame_parity(
            &quickjs,
            &mut ogma,
            &mut quickjs_positions,
            &mut ogma_positions,
            1.0 / 60.0,
            &["A"],
            &[],
            GamepadState::default(),
            &[],
        );
        assert_backend_frame_parity(
            &quickjs,
            &mut ogma,
            &mut quickjs_positions,
            &mut ogma_positions,
            1.0 / 60.0,
            &[],
            &[],
            GamepadState {
                connected: true,
                left_stick_x: 0.25,
                dpad_right_down: true,
                ..GamepadState::default()
            },
            &[],
        );
        assert_backend_frame_parity(
            &quickjs,
            &mut ogma,
            &mut quickjs_positions,
            &mut ogma_positions,
            1.0 / 60.0,
            &[],
            &[],
            GamepadState::default(),
            &[CollisionEvent {
                entity_a: ball_id,
                entity_b: brick_id,
            }],
        );

        quickjs.shutdown().expect("QuickJS shutdown");
        ogma.shutdown().expect("Ogma shutdown");
    }

    #[test]
    fn quickjs_and_ogma_match_victory_lives_and_set_based_restart() {
        let quickjs = ScriptEngine::new(&game_path("assets/game.js"), audio_queue())
            .expect("pinned game.js loads on QuickJS-NG");
        let mut ogma = OgmaScriptEngine::new(&game_path("assets/game.js"), audio_queue())
            .expect("pinned game.js loads on Ogma");
        quickjs.initialize().expect("QuickJS initialize");
        ogma.initialize().expect("Ogma initialize");

        let quickjs_initial = quickjs.drain_commands();
        let ogma_initial = ogma.drain_commands();
        assert_eq!(quickjs_initial, ogma_initial);
        let ball_id = quickjs_initial
            .iter()
            .find_map(|command| match command {
                RuntimeCommand::CreateCircle { entity_id, .. } => Some(*entity_id),
                _ => None,
            })
            .expect("ball entity");
        let brick_ids: Vec<u32> = quickjs_initial
            .iter()
            .filter_map(|command| match command {
                RuntimeCommand::CreateRectangle {
                    entity_id,
                    width,
                    height,
                    ..
                } if (*width - 0.88).abs() < f32::EPSILON
                    && (*height - 0.32).abs() < f32::EPSILON =>
                {
                    Some(*entity_id)
                }
                _ => None,
            })
            .collect();
        assert_eq!(brick_ids.len(), 36, "the initial arena has 36 bricks");

        let mut quickjs_positions = initial_entity_positions(&quickjs_initial);
        let mut ogma_positions = initial_entity_positions(&ogma_initial);

        // Launch, then report one collision per brick in a deterministic batch.
        assert_backend_frame_parity(
            &quickjs,
            &mut ogma,
            &mut quickjs_positions,
            &mut ogma_positions,
            1.0 / 60.0,
            &[],
            &["Space"],
            GamepadState::default(),
            &[],
        );
        let collisions: Vec<_> = brick_ids
            .iter()
            .map(|entity_id| CollisionEvent {
                entity_a: ball_id,
                entity_b: *entity_id,
            })
            .collect();
        let victory_commands = assert_backend_frame_parity(
            &quickjs,
            &mut ogma,
            &mut quickjs_positions,
            &mut ogma_positions,
            1.0 / 60.0,
            &[],
            &[],
            GamepadState::default(),
            &collisions,
        );
        assert_eq!(
            victory_commands
                .iter()
                .filter(|command| matches!(command, RuntimeCommand::DestroyEntity { .. }))
                .count(),
            36,
            "all bricks must be removed when their collisions are processed"
        );
        assert!(
            victory_commands.iter().any(|command| matches!(
                command,
                RuntimeCommand::SetText { value, .. } if value == "VICTORY"
            )),
            "last brick removal must transition to victory"
        );
        assert!(
            victory_commands.iter().any(|command| matches!(
                command,
                RuntimeCommand::SetText { value, .. } if value == "SCORE 3600"
            )),
            "each brick contributes 100 points"
        );

        // Restart from victory (empty Set), then launch from the gamepad.
        let victory_restart = assert_backend_frame_parity(
            &quickjs,
            &mut ogma,
            &mut quickjs_positions,
            &mut ogma_positions,
            1.0 / 60.0,
            &[],
            &["Space"],
            GamepadState::default(),
            &[],
        );
        assert_eq!(
            victory_restart
                .iter()
                .filter(|command| matches!(
                    command,
                    RuntimeCommand::CreateRectangle { width, height, .. }
                        if (*width - 0.88).abs() < f32::EPSILON
                            && (*height - 0.32).abs() < f32::EPSILON
                ))
                .count(),
            36
        );

        let gamepad_launch = GamepadState {
            connected: true,
            south_pressed: true,
            ..GamepadState::default()
        };
        assert_backend_frame_parity(
            &quickjs,
            &mut ogma,
            &mut quickjs_positions,
            &mut ogma_positions,
            1.0 / 60.0,
            &[],
            &[],
            gamepad_launch,
            &[],
        );

        // Lose all three lives. Each loss returns to ready, so launch again.
        for (loss_index, launch_input) in [GamepadState::default(); 3].into_iter().enumerate() {
            quickjs_positions.insert(ball_id, [0.0, -4.1]);
            ogma_positions.insert(ball_id, [0.0, -4.1]);
            let loss_commands = assert_backend_frame_parity(
                &quickjs,
                &mut ogma,
                &mut quickjs_positions,
                &mut ogma_positions,
                1.0 / 60.0,
                &[],
                &[],
                launch_input,
                &[],
            );
            assert!(
                loss_commands.iter().any(|command| matches!(
                    command,
                    RuntimeCommand::SetBodyPosition { entity_id, position }
                        if *entity_id == ball_id && *position == [0.0, -2.88]
                )),
                "{loss_index} life loss must reset the ball position"
            );
            if loss_index < 2 {
                let keys_pressed: &[&str] = if loss_index == 0 { &["Space"] } else { &[] };
                let gamepad = if loss_index == 1 {
                    gamepad_launch
                } else {
                    GamepadState::default()
                };
                assert_backend_frame_parity(
                    &quickjs,
                    &mut ogma,
                    &mut quickjs_positions,
                    &mut ogma_positions,
                    1.0 / 60.0,
                    &[],
                    keys_pressed,
                    gamepad,
                    &[],
                );
            }
        }

        // Game-over restart must iterate all remaining Set entries before
        // clearing and rebuilding the 36-brick arena.
        let game_over_restart = assert_backend_frame_parity(
            &quickjs,
            &mut ogma,
            &mut quickjs_positions,
            &mut ogma_positions,
            1.0 / 60.0,
            &[],
            &["Space"],
            GamepadState::default(),
            &[],
        );
        assert_eq!(
            game_over_restart
                .iter()
                .filter(|command| matches!(command, RuntimeCommand::DestroyEntity { .. }))
                .count(),
            36,
            "restart must iterate and destroy every remaining brick entity"
        );
        assert_eq!(
            game_over_restart
                .iter()
                .filter(|command| matches!(command, RuntimeCommand::DestroyBody { .. }))
                .count(),
            36,
            "restart must iterate and destroy every remaining brick body"
        );
        assert_eq!(
            game_over_restart
                .iter()
                .filter(|command| matches!(
                    command,
                    RuntimeCommand::CreateRectangle { width, height, .. }
                        if (*width - 0.88).abs() < f32::EPSILON
                            && (*height - 0.32).abs() < f32::EPSILON
                ))
                .count(),
            36,
            "restart must rebuild the arena after clearing the Set"
        );

        quickjs.shutdown().expect("QuickJS shutdown");
        ogma.shutdown().expect("Ogma shutdown");
    }

    #[test]
    fn ogma_backend_compiles_the_pinned_typescript_source_directly() {
        let mut script = OgmaScriptEngine::new(&game_path("scripts/game.ts"), audio_queue())
            .expect("pinned game.ts compiles through Ogma TypeScript frontend");
        script.initialize().expect("TypeScript initialize hook");
        let commands = script.drain_commands();
        assert!(
            commands.iter().any(|command| matches!(
                command,
                RuntimeCommand::CreateRectangle { .. } | RuntimeCommand::CreateCircle { .. }
            )),
            "TypeScript game initialization must create entities"
        );
        script.shutdown().expect("TypeScript shutdown hook");
    }
}

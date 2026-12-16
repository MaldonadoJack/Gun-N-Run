use avian3d::prelude::*;
use bevy::{
    camera::Exposure,
    gltf::{Gltf, GltfMesh, GltfNode},
    math::Vec3Swizzles,
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};
use controller_avian::*;
use rand::Rng;
use std::f32::consts::TAU;

mod controller_avian;

const SPAWN_POINT: Vec3 = Vec3::new(5.0, 1.925, 0.0);
const NORMAL_FOV: f32 = TAU / 5.0;
const AIM_TRANSITION_SPEED: f32 = 12.0;
const NORMAL_SENSITIVITY: f32 = 0.001;
const SENSITIVITY_TRANSITION_SPEED: f32 = 0.008;
const HIP_FIRE_SPREAD: f32 = 0.025;
const CROSSHAIR_LINE_LENGTH: f32 = 12.0;
const CROSSHAIR_NORMAL_GAP: f32 = 8.0;
const CROSSHAIR_AIM_GAP: f32 = 3.0;
const HIT_MARKER_DURATION: f32 = 0.15;
const TRACER_DURATION: f32 = 0.5;
const MUZZLE_OFFSET: Vec3 = Vec3::new(0.35, -0.2, -1.0);
const GUN_MODEEL_OFFSET: Vec3 = Vec3::new(0.35, -0.3, -0.7);
const FIRE_RATE_RPM: f32 = 140.0;
const FIRE_INTERVAL: f32 = 60.0 / FIRE_RATE_RPM;
const FPS_MAP_SCALE: f32 = 1.75;
const PLAYGROUND_STEP_OFFSET: f32 = 0.0;
const FPS_MAP_STEP_OFFSET: f32 = 0.05;
const FPS_ENEMY_POSITIONS: [Vec3; 8] = [
    Vec3::new(-17.12, 1.4, -16.32),
    Vec3::new(-13.04, 1.4, 0.23),
    Vec3::new(-18.14, 1.7, 20.23),
    Vec3::new(4.41, 1.44, 33.57),
    Vec3::new(19.90, 1.44, 26.17),
    Vec3::new(-20.76, 1.43, -33.72),
    Vec3::new(8.91, 1.46, -31.46),
    Vec3::new(23.62, 1.47, -36.21),
];

fn main() {
    App::new()
        .insert_resource(GlobalAmbientLight {
            brightness: 10000.0,
            ..default()
        })
        .insert_resource(ClearColor(Color::linear_rgb(0.035, 0.06, 0.12)))
        .insert_resource(AimState::default())
        .insert_resource(HitMarkerState::default())
        .insert_resource(TracerState::default())
        .insert_resource(FireState::default())
        .insert_resource(Ammo::default())
        .insert_resource(GameSettings::default())
        .add_plugins(DefaultPlugins)
        .add_plugins(PhysicsPlugins::default()) // COMMENT OUT WHEN TESTING COLLIDERS
        // .add_plugins((PhysicsPlugins::default(), PhysicsDebugPlugin)) // UNCOMMENT WHEN TESTING COLLIDERS
        .add_plugins(FpsControllerPlugin)
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                scene_colliders,
                display_text,
                update_jump_hud,
                update_ammo_hud,
            ),
        )
        .add_systems(
            Update,
            (
                manage_cursor,
                update_aim_state,
                update_aim_camera,
                update_aim_sensitivity,
                update_crosshair,
                shoot,
                reload,
                update_hit_marker,
                enemy_strafe,
                respawn,
                despawn_defeated_enemies,
                reset_enemies,
                update_tracer,
                settings_input,
                update_settings_menu,
                apply_settings,
                tag_generated_map_colliders,
                toggle_map,
                apply_map_step_offset,
            )
                .chain(),
        )
        .run();
}

fn setup(
    mut commands: Commands,
    mut window: Query<&mut Window>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut window = window.single_mut().unwrap();
    window.title = String::from("Gun N Run");

    commands.spawn((
        DirectionalLight {
            illuminance: light_consts::lux::FULL_DAYLIGHT,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 7.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let height = 3.0;
    let logical_entity = commands
        .spawn((
            Collider::cylinder(0.5, height),
            Friction {
                dynamic_coefficient: 0.0,
                static_coefficient: 0.0,
                combine_rule: CoefficientCombine::Min,
            },
            Restitution {
                coefficient: 0.0,
                combine_rule: CoefficientCombine::Min,
            },
            LinearVelocity::ZERO,
            RigidBody::Dynamic,
            LockedAxes::ROTATION_LOCKED,
            Mass(1.0),
            GravityScale(0.0),
            Transform::from_translation(SPAWN_POINT),
            LogicalPlayer,
            FpsControllerInput {
                pitch: -TAU / 12.0,
                yaw: TAU * 5.0 / 8.0,
                ..default()
            },
            FpsController {
                air_acceleration: 80.0,
                sensitivity: NORMAL_SENSITIVITY,
                ..default()
            },
        ))
        .insert(CameraConfig {
            height_offset: -0.5,
        })
        .id();

    let camera_entity = commands
        .spawn((
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov: NORMAL_FOV,
                ..default()
            }),
            Exposure::SUNLIGHT,
            RenderPlayer { logical_entity },
        ))
        .id();

    let gun_scene = assets.load("desert_eagle.glb#Scene0");

    commands.entity(camera_entity).with_children(|parent| {
        parent.spawn((
            WorldAssetRoot(gun_scene),
            Transform {
                translation: GUN_MODEEL_OFFSET,
                rotation: Quat::from_rotation_y(TAU / 2.0),
                scale: Vec3::splat(0.04),
            },
        ));
    });

    commands.insert_resource(MainScene {
        fps_map: assets.load("Maps/LowPolyFPS4_Demo1.glb"),
        playground: assets.load("playground.glb"),
        fps_loaded: false,
        playground_loaded: false,
        active_map: MapId::FpsMap,
    });

    commands.spawn((
        Text::new(""),
        DebugText,
        TextFont {
            font: assets.load("fira_mono.ttf").into(),
            font_size: FontSize::Px(18.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(5.0),
            left: Val::Px(5.0),
            ..default()
        },
    ));

    commands.spawn((
        Text::new("Ammo: 12/12"),
        AmmoText,
        TextFont {
            font: assets.load("fira_mono.ttf").into(),
            font_size: FontSize::Px(26.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(30.0),
            bottom: Val::Px(30.0),
            ..default()
        },
    ));

    commands.spawn((
        Text::new("Double Jump: READY"),
        JumpText,
        TextFont {
            font: assets.load("fira_mono.ttf").into(),
            font_size: FontSize::Px(22.0),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgb(0.1, 0.5, 0.1)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(30.0),
            bottom: Val::Px(30.0),
            padding: UiRect::all(Val::Px(8.0)),
            ..default()
        },
    ));

    commands.spawn((
        Text::new("WASD Move\nSpace Jump\nCtrl Crouch\nShift Sprint\nLMB Fire\nRMB Aim\nF3 Menu\nF4 Change Map"),
        KeyLayoutText,
        TextFont {
            font: assets.load("fira_mono.ttf").into(),
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(20.0),
            top: Val::Px(20.0),
            ..default()
        },
    ));

    commands.spawn((
        Text::new(""),
        SettingsText,
        TextFont {
            font: assets.load("fira_mono.ttf").into(),
            font_size: FontSize::Px(24.0),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(25.0),
            top: Val::Percent(20.0),
            width: Val::Percent(50.0),
            padding: UiRect::all(Val::Px(20.0)),
            display: Display::None,
            ..default()
        },
    ));

    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            width: Val::Px(0.0),
            height: Val::Px(0.0),
            ..default()
        })
        .with_children(|parent| {
            parent.spawn((
                CrosshairPart::Top,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(-1.0),
                    top: Val::Px(-(CROSSHAIR_NORMAL_GAP + CROSSHAIR_LINE_LENGTH)),
                    width: Val::Px(2.0),
                    height: Val::Px(12.0),
                    ..default()
                },
                BackgroundColor(Color::WHITE),
            ));
            parent.spawn((
                CrosshairPart::Bottom,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(-1.0),
                    top: Val::Px(CROSSHAIR_NORMAL_GAP),
                    width: Val::Px(2.0),
                    height: Val::Px(12.0),
                    ..default()
                },
                BackgroundColor(Color::WHITE),
            ));
            parent.spawn((
                CrosshairPart::Left,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(-(CROSSHAIR_NORMAL_GAP + CROSSHAIR_LINE_LENGTH)),
                    top: Val::Px(-1.0),
                    width: Val::Px(12.0),
                    height: Val::Px(2.0),
                    ..default()
                },
                BackgroundColor(Color::WHITE),
            ));
            parent.spawn((
                CrosshairPart::Right,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(CROSSHAIR_NORMAL_GAP),
                    top: Val::Px(-1.0),
                    width: Val::Px(12.0),
                    height: Val::Px(2.0),
                    ..default()
                },
                BackgroundColor(Color::WHITE),
            ));
        });

    let enemy_mesh = meshes.add(Cuboid::new(1.0, 2.0, 1.0));

    let enemy_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.8, 0.1, 0.1),
        ..default()
    });

    for position in FPS_ENEMY_POSITIONS {
        commands.spawn((
            Mesh3d(enemy_mesh.clone()),
            MeshMaterial3d(enemy_material.clone()),
            Transform::from_translation(position),
            Collider::cuboid(1.0, 2.0, 1.0),
            RigidBody::Kinematic,
            Enemy,
            EnemySpawn { position },
            MapObject {
                map: MapId::FpsMap,
            },
            Health {
                current: 100.0,
                maximum: 100.0,
            },
        ));
    }
}

fn respawn(mut query: Query<(&mut Transform, &mut LinearVelocity)>) {
    for (mut transform, mut velocity) in &mut query {
        if transform.translation.y > -50.0 {
            continue;
        }

        velocity.0 = Vec3::ZERO;
        transform.translation = SPAWN_POINT;
    }
}

// Makes a resource for Bevy to keep track off that will check whether player is aiming or not
#[derive(Resource, Default)]
struct AimState {
    is_aiming: bool,
}

fn update_aim_state(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    cursor: Single<&CursorOptions>,
    mut aim_state: ResMut<AimState>,
) {
    let cursor_locked = cursor.grab_mode == CursorGrabMode::Locked;
    let aim_button_held = mouse_buttons.pressed(MouseButton::Right);

    aim_state.is_aiming = cursor_locked && aim_button_held;
}

fn move_toward(current: f32, target: f32, max_delta: f32) -> f32 {
    let difference = target - current;

    if difference.abs() <= max_delta {
        target
    } else {
        current + difference.signum() * max_delta
    }
}

fn update_aim_camera(
    aim_state: Res<AimState>,
    settings: Res<GameSettings>,
    time: Res<Time>,
    mut camera_query: Query<&mut Projection, With<Camera3d>>,
) {
    let target_fov = if aim_state.is_aiming {
        settings.fov * 0.8
    } else {
        settings.fov
    };

    let max_change = AIM_TRANSITION_SPEED * time.delta_secs();

    for mut projection in &mut camera_query {
        if let Projection::Perspective(perspective) = &mut *projection {
            perspective.fov = move_toward(perspective.fov, target_fov, max_change);
        }
    }
}

fn update_aim_sensitivity(
    aim_state: Res<AimState>,
    settings: Res<GameSettings>,
    time: Res<Time>,
    mut controller_query: Query<&mut FpsController, With<LogicalPlayer>>,
) {
    let target_sensitivity = if aim_state.is_aiming {
        settings.sensitivity * 0.5
    } else {
        settings.sensitivity
    };

    let max_change = SENSITIVITY_TRANSITION_SPEED * time.delta_secs();

    for mut controller in &mut controller_query {
        controller.sensitivity =
            move_toward(controller.sensitivity, target_sensitivity, max_change);
    }
}

#[derive(Component)]
struct EnemySpawn {
    position: Vec3,
}

#[derive(Component)]
struct Enemy;

#[derive(Component)]
struct Health {
    current: f32,
    maximum: f32,
}

fn despawn_defeated_enemies(
    mut commands: Commands,
    mut enemy_query: Query<(Entity, &Health, &mut Visibility), With<Enemy>>
) {
    for (entity, health, mut visibility) in &mut enemy_query {
        if health.current <= 0.0 {
            *visibility = Visibility::Hidden;
            commands.entity(entity).insert(ColliderDisabled);
        }
    }
}

fn reset_enemies(
    keys: Res<ButtonInput<KeyCode>>,
    main_scene: Res<MainScene>,
    mut commands: Commands,
    mut enemy_query: Query<(Entity, &mut Health, &mut Transform, &mut Visibility, &EnemySpawn), With<Enemy>>,
) {
    if !keys.just_pressed(KeyCode::F1) {
        return;
    }

    for (entity, mut health, mut transform, mut visibility, spawn) in &mut enemy_query {
        health.current = health.maximum;
        transform.translation = spawn.position;

        if main_scene.active_map == MapId::FpsMap {
            *visibility = Visibility::Visible;
        }
        
        commands.entity(entity).remove::<ColliderDisabled>();
    }
}

fn shoot(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    cursor: Single<&CursorOptions>,
    aim_state: Res<AimState>,
    spatial_query: SpatialQuery,
    camera_query: Single<&GlobalTransform, With<Camera3d>>,
    player_query: Single<Entity, With<LogicalPlayer>>,
    time: Res<Time>,
    mut fire_state: ResMut<FireState>,
    mut enemy_query: Query<&mut Health, With<Enemy>>,
    mut hit_marker: ResMut<HitMarkerState>,
    mut tracer: ResMut<TracerState>,
    mut ammo: ResMut<Ammo>,
) {
    fire_state.cooldown = (fire_state.cooldown - time.delta_secs()).max(0.0);

    // Prevents shooting if player is not tabbed into game
    if cursor.grab_mode != CursorGrabMode::Locked {
        return;
    }

    if ammo.current == 0 {
        return;
    }

    // This check makes sure that only 1 bullet is fired per left click
    if !mouse_buttons.just_pressed(MouseButton::Left) {
        return;
    }

    if fire_state.cooldown > 0.0 {
        return;
    }

    fire_state.cooldown = FIRE_INTERVAL;
    ammo.current -= 1;

    let camera_transform = camera_query.into_inner();
    let player_entity = player_query.into_inner();

    let camera_origin = camera_transform.translation(); // gets camera world position
    let rotation = camera_transform.to_scale_rotation_translation().1;

    let tracer_origin = camera_origin + rotation * MUZZLE_OFFSET;

    let forward = rotation * Vec3::NEG_Z;
    let right = rotation * Vec3::X;
    let up = rotation * Vec3::Y;

    let direction_vector = if aim_state.is_aiming {
        forward
    } else {
        let mut rng = rand::rng();

        let horizontal_spread = rng.random_range(-HIP_FIRE_SPREAD..=HIP_FIRE_SPREAD);
        let vertical_spread = rng.random_range(-HIP_FIRE_SPREAD..=HIP_FIRE_SPREAD);

        (forward + right * horizontal_spread + up * vertical_spread).normalize()
    };
    let direction = Dir3::new(direction_vector).unwrap();

    let filter = SpatialQueryFilter::default().with_excluded_entities([player_entity]); // makes sure the ray does not hit the player
    let max_distance = 100.0; // max distance for ray
    let solid = true;

    let hit = spatial_query.cast_ray(camera_origin, direction, max_distance, solid, &filter);

    let tracer_end = if let Some(hit_data) = &hit {
        camera_origin + direction_vector * hit_data.distance
    } else {
        camera_origin + direction_vector * max_distance
    };

    tracer.start = tracer_origin;
    tracer.end = tracer_end;
    tracer.remaining_time = TRACER_DURATION;

    // if an entity is hit make sure it looses 25.0 health
    if let Some(hit_data) = hit {
        if let Ok(mut health) = enemy_query.get_mut(hit_data.entity) {
            health.current -= 25.0;
            hit_marker.remaining_time = HIT_MARKER_DURATION;
        }
    }
}

fn reload(keys: Res<ButtonInput<KeyCode>>, mut ammo: ResMut<Ammo>) {
    if keys.just_pressed(KeyCode::KeyR) {
        ammo.current = ammo.magazine_size;
    }
}

fn update_ammo_hud(ammo: Res<Ammo>, mut query: Query<&mut Text, With<AmmoText>>) {
    let Ok(mut text) = query.single_mut() else {
        return;
    };

    text.0 = format!("Ammo: {} / {}", ammo.current, ammo.magazine_size);
}

#[derive(Resource, Default)]
struct TracerState {
    start: Vec3,
    end: Vec3,
    remaining_time: f32,
}

fn update_tracer(time: Res<Time>, mut tracer: ResMut<TracerState>, mut gizmos: Gizmos) {
    if tracer.remaining_time <= 0.0 {
        return;
    }

    tracer.remaining_time = (tracer.remaining_time - time.delta_secs()).max(0.0);

    gizmos.line(tracer.start, tracer.end, Color::srgb(1.0, 0.75, 0.15));
}

#[derive(Component)]
enum CrosshairPart {
    Top,
    Bottom,
    Left,
    Right,
}

fn update_crosshair(
    aim_state: Res<AimState>,
    mut crosshair_query: Query<(&CrosshairPart, &mut Node)>,
) {
    let gap = if aim_state.is_aiming {
        CROSSHAIR_AIM_GAP
    } else {
        CROSSHAIR_NORMAL_GAP
    };

    for (part, mut node) in &mut crosshair_query {
        match part {
            CrosshairPart::Top => {
                node.top = Val::Px(-(gap + CROSSHAIR_LINE_LENGTH));
            }
            CrosshairPart::Bottom => {
                node.top = Val::Px(gap);
            }
            CrosshairPart::Left => {
                node.left = Val::Px(-(gap + CROSSHAIR_LINE_LENGTH));
            }
            CrosshairPart::Right => {
                node.left = Val::Px(gap);
            }
        }
    }
}

#[derive(Resource, Default)]
struct FireState {
    cooldown: f32,
}

#[derive(Resource, Default)]
struct HitMarkerState {
    remaining_time: f32,
}

fn update_hit_marker(
    time: Res<Time>,
    mut hit_marker: ResMut<HitMarkerState>,
    mut crosshair_query: Query<&mut BackgroundColor, With<CrosshairPart>>,
) {
    hit_marker.remaining_time = (hit_marker.remaining_time - time.delta_secs()).max(0.0);

    let crosshair_color = if hit_marker.remaining_time > 0.0 {
        Color::srgb(1.0, 0.05, 0.05)
    } else {
        Color::WHITE
    };

    for mut background_color in &mut crosshair_query {
        background_color.0 = crosshair_color;
    }
}

#[derive(Component)]
struct StrafeMovement {
    start_position: Vec3,
    distance: f32,
    speed: f32,
}

fn enemy_strafe(
    time: Res<Time>,
    mut enemy_query: Query<(&mut Transform, &StrafeMovement), With<Enemy>>,
) {
    for (mut transform, movement) in &mut enemy_query {
        let movement_offset = (time.elapsed_secs() * movement.speed).sin() * movement.distance;

        transform.translation = movement.start_position + Vec3::X * movement_offset;
    }
}

#[derive(Resource)]
struct GameSettings {
    menu_open: bool,
    fov: f32,
    sensitivity: f32,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            menu_open: false,
            fov: NORMAL_FOV,
            sensitivity: NORMAL_SENSITIVITY,
        }
    }
}

fn settings_input(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<GameSettings>) {
    if keys.just_pressed(KeyCode::F3) {
        settings.menu_open = !settings.menu_open;
    }

    if !settings.menu_open {
        return;
    }

    if keys.just_pressed(KeyCode::ArrowUp) {
        settings.fov = (settings.fov + 0.05).clamp(0.8, 2.5);
    }

    if keys.just_pressed(KeyCode::ArrowDown) {
        settings.fov = (settings.fov - 0.05).clamp(0.8, 2.5);
    }

    if keys.just_pressed(KeyCode::ArrowRight) {
        settings.sensitivity = (settings.sensitivity + 0.0001).clamp(0.0001, 0.01);
    }

    if keys.just_pressed(KeyCode::ArrowLeft) {
        settings.sensitivity = (settings.sensitivity - 0.0001).clamp(0.0001, 0.01);
    }
}

fn update_settings_menu(
    settings: Res<GameSettings>,
    mut query: Query<(&mut Text, &mut Node), With<SettingsText>>,
) {
    let Ok((mut text, mut node)) = query.single_mut() else {
        return;
    };

    node.display = if settings.menu_open {
        Display::Flex
    } else {
        Display::None
    };

    text.0 = format!(
        "SETTINGS\n\n\
         FOV: {:.2}\n\
         Sensitivity: {:.4}\n\n\
         Arrow Up/Down: Change FOV \n\
         Arrow Left/Right: Change sensitivity\n\
         F3: Close settings",
        settings.fov, settings.sensitivity
    );
}

fn apply_settings(
    settings: Res<GameSettings>,
    mut camera_query: Query<&mut Projection, With<Camera3d>>,
    mut controller_query: Query<&mut FpsController, With<LogicalPlayer>>,
) {
    if !settings.is_changed() {
        return;
    }

    for mut projection in &mut camera_query {
        if let Projection::Perspective(projection) = &mut *projection {
            projection.fov = settings.fov;
        }
    }

    for mut controller in &mut controller_query {
        controller.sensitivity = settings.sensitivity;
    }
}

#[derive(Component)]
struct SettingsText;

#[derive(Component)]
struct DebugText;

#[derive(Component)]
struct AmmoText;

#[derive(Resource)]
struct Ammo {
    current: u32,
    magazine_size: u32,
}

impl Default for Ammo {
    fn default() -> Self {
        Self {
            current: 12,
            magazine_size: 12,
        }
    }
}

#[derive(Component)]
struct JumpText;

fn update_jump_hud(
    controller_query: Query<&FpsController, With<LogicalPlayer>>,
    mut jump_query: Query<(&mut Text, &mut BackgroundColor), With<JumpText>>,
) {
    let Ok(controller) = controller_query.single() else {
        return;
    };

    let Ok((mut text, mut background)) = jump_query.single_mut() else {
        return;
    };

    text.0 = format!(
        "Double Jump: {}",
        if controller.air_jumps_remaining > 0 {
            "READY"
        } else {
            "NONE"
        }
    );

    background.0 = if controller.air_jumps_remaining > 0 {
        Color::srgb(0.1, 0.5, 0.1)
    } else {
        Color::srgb(0.65, 0.05, 0.05)
    };
}

fn apply_map_step_offset(
    main_scene: Res<MainScene>,
    mut player_query: Query<&mut FpsController, With<LogicalPlayer>>,
) {
    if !main_scene.is_changed() {
        return;
    }

    let step_offset = match main_scene.active_map {
        MapId::FpsMap => FPS_MAP_STEP_OFFSET,
        MapId::Playground =>PLAYGROUND_STEP_OFFSET,
    };

    for mut controller in &mut player_query {
        controller.experimental_step_offset = step_offset;
    }
}

#[derive(Component)]
struct KeyLayoutText;

#[derive(Clone, Copy, PartialEq, Eq)]
enum MapId {
    FpsMap,
    Playground,
}

#[derive(Component)]
struct MapObject {
    map: MapId,
}

#[derive(Component)]
struct MapRoot;

#[derive(Resource)]
struct MainScene {
    fps_map: Handle<Gltf>,
    playground: Handle<Gltf>,
    fps_loaded: bool,
    playground_loaded: bool,
    active_map: MapId,
}

fn scene_colliders(
    mut commands: Commands,
    mut main_scene: ResMut<MainScene>,
    gltf_assets: Res<Assets<Gltf>>,
) {
    if !main_scene.fps_loaded {
        if let Some(gltf) = gltf_assets.get(&main_scene.fps_map) {
            load_map(
                &mut commands,
                gltf,
                MapId::FpsMap,
                true,
            );

            main_scene.fps_loaded = true;
        }
    }

    if !main_scene.playground_loaded {
        if let Some(gltf) = gltf_assets.get(&main_scene.playground) {
            load_map(
                &mut commands,
                gltf,
                MapId::Playground,
                false,
            );

            main_scene.playground_loaded = true;
        }
    }
}

fn load_map(
    commands: &mut Commands,
    gltf: &Gltf,
    map: MapId,
    enabled: bool,
) {
    let scene = gltf.scenes.first().unwrap().clone();

    commands.spawn((
        WorldAssetRoot(scene),
        MapRoot,
        MapObject { map },
        RigidBody::Static,
        ColliderConstructorHierarchy::new(ColliderConstructor::TrimeshFromMeshWithConfig(
            TrimeshFlags::all(),
        )),
        if map == MapId::FpsMap {
            Transform::from_scale(Vec3::splat(FPS_MAP_SCALE))
        } else {
            Transform::default()
        },
        if enabled {
            Visibility::Visible
        } else {
            Visibility::Hidden
        },
    ));
}

fn toggle_map(
    keys: Res<ButtonInput<KeyCode>>,
    mut main_scene: ResMut<MainScene>,
    mut commands: Commands,
    mut map_visuals: Query<(&MapObject, &mut Visibility)>,
    map_colliders: Query<(Entity, &MapObject), With<Collider>>,
) {
    if !keys.just_pressed(KeyCode::F4) {
        return;
    }

    main_scene.active_map = match main_scene.active_map {
        MapId::FpsMap => MapId::Playground,
        MapId::Playground => MapId::FpsMap,
    };

    let active_map = main_scene.active_map;

    for (map_object, mut visibility) in &mut map_visuals {
        *visibility = if map_object.map == active_map {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    for (entity, map_object) in &map_colliders {
        if map_object.map == active_map {
            commands.entity(entity).remove::<ColliderDisabled>();
        } else {
            commands.entity(entity).insert(ColliderDisabled);
        }
    }
}

fn tag_generated_map_colliders(
    mut commands: Commands,
    main_scene: Res<MainScene>,
    map_roots: Query<(Entity, &MapObject), With<MapRoot>>,
    children: Query<&Children>,
    colliders: Query<Entity, With<Collider>>,
    map_tags: Query<Option<&MapObject>>,
) {
    for (root_entity, map_object) in &map_roots {
        for descendant in children.iter_descendants(root_entity) {
            let is_collider = colliders.get(descendant).is_ok();
            let already_tagged = map_tags.get(descendant).ok().flatten().is_some();

            if !is_collider || already_tagged {
                continue;
            }

            let mut entity = commands.entity(descendant);

            entity.insert(MapObject {
                map: map_object.map,
            });

            if map_object.map != main_scene.active_map {
                entity.insert(ColliderDisabled);
            }
        }
    }
}

fn manage_cursor(
    btn: Res<ButtonInput<MouseButton>>,
    key: Res<ButtonInput<KeyCode>>,
    mut cursor: Single<&mut CursorOptions>,
    mut controller_query: Query<&mut FpsController>,
) {
    if btn.just_pressed(MouseButton::Left) {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
        for mut controller in &mut controller_query {
            controller.enable_input = true;
        }
    }
    if key.just_pressed(KeyCode::Escape) {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
        for mut controller in &mut controller_query {
            controller.enable_input = false;
        }
    }
}

fn display_text(
    controller_query: Query<(&Transform, &LinearVelocity), With<LogicalPlayer>>,
    mut text_query: Query<&mut Text, With<DebugText>>,
    aim_state: Res<AimState>,
) {
    let Ok((transform, velocity)) = controller_query.single() else {
        return;
    };

    let Ok(mut text) = text_query.single_mut() else {
        return;
    };

    text.0 = format!(
        "Vel: {:.2}, {:.2}, {:.2}\nPos: {:.2}, {:.2}, {:.2}\nSpd: {:.2}\nAiming: {}",
        velocity.0.x,
        velocity.0.y,
        velocity.0.z,
        transform.translation.x,
        transform.translation.y,
        transform.translation.z,
        velocity.0.xy().length(),
        aim_state.is_aiming,
    );
}
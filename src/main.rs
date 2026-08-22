mod camera_plugin;
mod entities;
mod models;
mod scene_plugin;
mod store;

use bevy::{
    asset::io::web::WebAssetPlugin, dev_tools::fps_overlay::FpsOverlayPlugin, log::LogPlugin,
    prelude::*,
};
use bevy_egui::prelude::*;
use bevy_inspector_egui::{DefaultInspectorConfigPlugin, quick::WorldInspectorPlugin};

use crate::{
    camera_plugin::CameraPlugin,
    entities::{Follower, Joint, JointCurrent, JointTarget, RestPose},
    models::JointExtras,
    scene_plugin::ScenePlugin,
    store::MachineScene,
};

fn main() {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Joints".into(),
                    name: Some("Joints".into()),
                    fit_canvas_to_parent: true,
                    ..default()
                }),
                ..default()
            })
            .set(WebAssetPlugin {
                silence_startup_warning: true,
            })
            .set(AssetPlugin {
                meta_check: bevy::asset::AssetMetaCheck::Never,
                ..default()
            })
            .set(LogPlugin::default()),
    );
    app.add_plugins((
        FpsOverlayPlugin::default(),
        EguiPlugin::default(),
        DefaultInspectorConfigPlugin,
        WorldInspectorPlugin::new(),
        CameraPlugin,
        ScenePlugin,
    ));
    app.add_systems(Startup, load_models);
    app.add_systems(
        Update,
        (
            keyboard_controls,
            bind_joints,
            (smooth_joints, apply_joints, update_followers).chain(),
        ),
    );
    app.add_systems(EguiPrimaryContextPass, draw_controls);

    app.run();
}

fn load_models(mut commands: Commands, asset_server: Res<AssetServer>) {
    let handle = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/UNIDACHS_750.glb"));
    commands.insert_resource(MachineScene(handle.clone()));
    commands.spawn(SceneRoot(handle.clone()));
}

fn bind_joints(
    mut commands: Commands,
    query: Query<(Entity, &GltfExtras, &Transform), Added<GltfExtras>>,
) {
    for (entity, extras, transform) in &query {
        info!("{extras:?}");
        let Ok(extras) = serde_json::from_str::<JointExtras>(&extras.value) else {
            continue;
        };

        // if extras.joint == "follower" {
        //     if let Some(target_name) = extras.foll.as_deref() {
        //         if let Some((target_e, _)) = named.iter().find(|(_, n)| n.as_str() == target_name) {
        //             commands.entity(entity).insert(Follower(target_e));
        //         }
        //     }
        //     return;
        // }

        let joint = match extras.joint.as_str() {
            "revolute" => {
                let a = extras.axis_local_gltf.unwrap_or([1.0, 0.0, 0.0]);
                let l = extras.limits_deg.unwrap_or([-180.0, 180.0]);
                Joint::Revolute {
                    axis: Vec3::from(a).normalize(),
                    rest_deg: extras.rest_value_deg.unwrap_or(0.0),
                    min_deg: l[0],
                    max_deg: l[1],
                    continuous: extras.continuous,
                }
            }
            "prismatic" => {
                let a = extras.axis_parent_gltf.unwrap_or([0.0, 1.0, 0.0]);
                let l = extras.limits_m.unwrap_or([0.0, 0.0]);
                Joint::Prismatic {
                    axis: Vec3::from(a).normalize(),
                    rest_m: extras.rest_value_m.unwrap_or(0.0),
                    min_m: l[0],
                    max_m: l[1],
                }
            }
            _ => continue, // root и follower обрабатываются отдельно
        };

        let rest_val = extras.rest_value_deg.or(extras.rest_value_m).unwrap_or(0.0);
        commands.entity(entity).insert((
            joint,
            RestPose {
                translation: transform.translation,
                rotation: transform.rotation,
            },
            JointTarget(rest_val),
            JointCurrent(rest_val),
        ));
    }
}

fn apply_joints(mut q: Query<(&Joint, &RestPose, &JointCurrent, &mut Transform)>) {
    for (joint, rest, cur, mut tf) in &mut q {
        match *joint {
            Joint::Revolute {
                axis,
                rest_deg,
                min_deg,
                max_deg,
                continuous,
            } => {
                let v = if continuous {
                    wrap_degree(cur.0, min_deg, max_deg)
                } else {
                    cur.0.clamp(min_deg, max_deg)
                };
                let delta = (v - rest_deg).to_radians();
                tf.rotation = rest.rotation * Quat::from_axis_angle(axis, delta);
            }
            Joint::Prismatic {
                axis,
                rest_m,
                min_m,
                max_m,
            } => {
                let v = cur.0.clamp(min_m, max_m);
                tf.translation = rest.translation + axis * (v - rest_m);
            }
        }
    }
}

#[inline]
fn wrap_degree(v: f32, min: f32, max: f32) -> f32 {
    let span = max - min;
    if span <= 0.0 {
        return v;
    }
    min + (v - min).rem_euclid(span)
}

fn update_followers(
    transforms: Query<&GlobalTransform>,
    mut queue: Query<(&Follower, &ChildOf, &mut Transform, &GlobalTransform)>,
) {
    queue
        .iter_mut()
        .for_each(|(follower, child_of, mut transform, global_transform)| {
            let Ok(target_gt) = transforms.get(**follower) else {
                return;
            };
            let dir =
                (target_gt.translation() - global_transform.translation()).normalize_or_zero();
            if dir == Vec3::ZERO {
                return;
            }
            // ориентация локальной +Y на цель с переводом в систему родителя
            let world_rot = Quat::from_rotation_arc(Vec3::Y, dir);
            let parent_rot = transforms
                .get(child_of.parent())
                .map(|p| p.rotation())
                .unwrap_or(Quat::IDENTITY);
            transform.rotation = parent_rot.inverse() * world_rot;
        });
}

fn smooth_joints(time: Res<Time>, mut q: Query<(&JointTarget, &mut JointCurrent)>) {
    let k = 1.0 - (-12.0 * time.delta_secs()).exp(); // инвариантно к частоте кадров
    for (target, mut cur) in &mut q {
        cur.0 += (target.0 - cur.0) * k;
    }
}

fn set_joint(query: &mut Query<(&Name, &mut JointTarget)>, node: &str, value: f32) {
    query.iter_mut().for_each(|(name, mut target)| {
        if name.as_str() == node {
            target.0 = value;
        }
    });
}

fn keyboard_controls(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut q: Query<(&Name, &mut JointTarget)>,
) {
    let deg = 45.0 * time.delta_secs();
    let meters = 1.0 * time.delta_secs();

    for (name, mut target) in &mut q {
        match name.as_str() {
            "UNI750_corpus" => {
                if keyboard.pressed(KeyCode::ArrowLeft) {
                    target.0 -= deg;
                }
                if keyboard.pressed(KeyCode::ArrowRight) {
                    target.0 += deg;
                }
            }

            "UNI750_boom" => {
                if keyboard.pressed(KeyCode::ArrowDown) {
                    target.0 -= deg;
                }
                if keyboard.pressed(KeyCode::ArrowUp) {
                    target.0 += deg;
                }
            }

            "UNI750_tele" => {
                if keyboard.pressed(KeyCode::PageDown) {
                    target.0 -= meters;
                }
                if keyboard.pressed(KeyCode::PageUp) {
                    target.0 += meters;
                }
            }

            "UNI750_breaker" => {
                if keyboard.pressed(KeyCode::Home) {
                    target.0 -= deg;
                }
                if keyboard.pressed(KeyCode::End) {
                    target.0 += deg;
                }
            }

            "UNI750_cab" => {
                if keyboard.pressed(KeyCode::Insert) {
                    target.0 -= deg;
                }
                if keyboard.pressed(KeyCode::Delete) {
                    target.0 += deg;
                }
            }

            _ => {}
        }
    }
}

fn draw_controls(mut egui_ctx: EguiContexts) -> Result {
    egui::Window::new("Controls")
        .anchor(egui::Align2::LEFT_TOP, [10.0, 10.0])
        .resizable(false)
        .collapsible(false)
        .show(egui_ctx.ctx_mut()?, |ui| {
            ui.label("← / →        Rotate platform");
            ui.label("↓ / ↑        Boom");
            ui.label("PgDn / PgUp  Telescope");
            ui.label("Home / End   Breaker");
            ui.label("Ins / Del    Cab");
        });
    Ok(())
}

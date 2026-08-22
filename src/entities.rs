use bevy::prelude::*;

#[derive(Component)]
pub enum Joint {
    Revolute {
        axis:       Vec3,
        rest_deg:   f32,
        min_deg:    f32,
        max_deg:    f32,
        continuous: bool,
    },
    Prismatic {
        axis:   Vec3,
        rest_m: f32,
        min_m:  f32,
        max_m:  f32,
    },
}

#[derive(Component)]
pub struct RestPose {
    pub translation: Vec3,
    pub rotation:    Quat,
}

#[derive(Component)]
pub struct JointTarget(pub f32); // заданное значение сустава (градусы или метры)

#[derive(Component)]
pub struct JointCurrent(pub f32); // сглаженное значение, из которого считается трансформ

#[derive(Component, Deref, DerefMut)]
pub struct Follower(pub Entity);

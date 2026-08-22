#[derive(serde::Deserialize, Debug, Clone)]
pub struct JointExtras {
    pub joint:            String, // revolute | prismatic | follower | root
    #[serde(default)]
    pub axis_local_gltf:  Option<[f32; 3]>, // для revolute
    #[serde(default)]
    pub axis_parent_gltf: Option<[f32; 3]>, // для prismatic
    #[serde(default)]
    pub rest_value_deg:   Option<f32>,
    #[serde(default)]
    pub rest_value_m:     Option<f32>,
    #[serde(default)]
    pub limits_deg:       Option<[f32; 2]>,
    #[serde(default)]
    pub limits_m:         Option<[f32; 2]>,
    #[serde(default)]
    pub continuous:       bool, // true — значение заворачивается, а не отсекается
}

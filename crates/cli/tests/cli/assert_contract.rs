use serde_json::Value;

const SAMPLES: &str = include_str!("../fixtures/contract_v1.json");
const VOLATILE_FIELDS: [&str; 12] = [
    "program_version",
    "schema_version",
    "task_id",
    "event_id",
    "related_id",
    "created_at",
    "updated_at",
    "duration_ms",
    "workspace",
    "path",
    "settings_file",
    "state_dir",
];

fn mask(value: &mut Value) {
    if let Some(items) = value.as_array_mut() {
        items.iter_mut().for_each(mask);
        return;
    }
    for name in VOLATILE_FIELDS {
        if let Some(field) = value.get_mut(name) {
            mask_field(field);
        }
    }
    for name in ["files", "model_call"] {
        if let Some(nested) = value.get_mut(name) {
            mask(nested);
        }
    }
}

fn mask_field(field: &mut Value) {
    if field.is_string() {
        *field = "*".into();
    }
    if field.is_u64() {
        *field = 0.into();
    }
}

pub fn assert_contract(name: &str, mut actual: Value) {
    mask(&mut actual);
    let samples: Value = serde_json::from_str(SAMPLES).expect("contract samples");
    assert_eq!(actual, samples[name], "{name}");
}

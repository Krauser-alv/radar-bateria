use crate::domain::Device;
#[cfg(not(feature = "custom-protocol"))]
use crate::domain::Level;
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct Candidate {
    #[serde(flatten)]
    pub device: Device,
    pub calibration: bool,
    // A second view of this exact device, established from OS identity.
    pub related_id: Option<String>,
}

pub fn receiver_name(name: &str) -> bool {
    let name = name.to_lowercase();
    ["receiver", "receptor", "dongle", "récepteur", "empfänger"]
        .iter()
        .any(|word| name.contains(word))
}

pub fn category(name: &str) -> &'static str {
    let name = name.to_lowercase();
    if [
        "xbox",
        "controller",
        "gamepad",
        "dualsense",
        "dualshock",
        "8bitdo",
        "mando",
    ]
    .iter()
    .any(|s| name.contains(s))
    {
        "controller"
    } else if ["mouse", "ratón", "trackball", "mx master", "mx anywhere"]
        .iter()
        .any(|s| name.contains(s))
    {
        "mouse"
    } else if ["keyboard", "teclado", "keychron", "mx keys"]
        .iter()
        .any(|s| name.contains(s))
    {
        "keyboard"
    } else if [
        "headset",
        "headphone",
        "buds",
        "airpods",
        "air dots",
        "audífonos",
        "wh-",
        "wf-",
        "qc45",
    ]
    .iter()
    .any(|s| name.contains(s))
    {
        "headset"
    } else {
        "other"
    }
}

#[cfg(not(feature = "custom-protocol"))]
pub fn samples(at: u64, count: usize) -> Vec<Device> {
    let labels = [
        ("Xbox Wireless Controller", "controller", 76),
        ("G733 Gaming Headset", "headset", 85),
        ("Mouse inalámbrico", "mouse", 92),
        ("Teclado", "keyboard", 97),
    ];
    (0..count)
        .map(|i| {
            let (name, kind, level) = labels[i % labels.len()];
            Device {
                id: format!("demo:{i}"),
                name: if i < 4 {
                    name.into()
                } else {
                    format!("{name} {}", i / 4 + 1)
                },
                category: kind.into(),
                source: "demo".into(),
                connection: "simulation".into(),
                level: Level::Percent(level),
                charging: i == 2,
                at,
            }
        })
        .collect()
}

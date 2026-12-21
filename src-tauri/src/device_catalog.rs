#[cfg(not(feature = "custom-protocol"))]
use crate::domain::{Device, Level};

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

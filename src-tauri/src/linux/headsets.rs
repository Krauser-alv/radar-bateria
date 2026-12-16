use serde::Serialize;
use std::sync::atomic::AtomicBool;

#[derive(Clone, Serialize)]
pub struct DiscoveredHid {
    pub id: String,
}

#[derive(Serialize)]
pub struct CapturedReport;

pub fn discover() -> Vec<DiscoveredHid> {
    Vec::new()
}

pub fn capture(_: &DiscoveredHid, _: &AtomicBool) -> Vec<CapturedReport> {
    Vec::new()
}

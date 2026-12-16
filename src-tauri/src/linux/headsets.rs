use crate::domain::{Device, HidCalibration};
use serde::Serialize;
use std::{collections::BTreeMap, sync::atomic::AtomicBool};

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

pub fn calibrated(
    _: &[DiscoveredHid],
    _: &BTreeMap<String, HidCalibration>,
    _: u64,
) -> Vec<Device> {
    Vec::new()
}

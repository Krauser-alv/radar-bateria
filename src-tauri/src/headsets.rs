use crate::{
    domain::{Device, HidCalibration, Level},
    native::wide,
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    mem::size_of,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::HumanInterfaceDevice::*,
        Foundation::{
            CloseHandle, GetLastError, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE,
            INVALID_HANDLE_VALUE,
        },
        Storage::FileSystem::{
            CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ,
            FILE_SHARE_WRITE, OPEN_EXISTING,
        },
        System::{
            Threading::CreateEventW,
            IO::{CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED},
        },
    },
};

#[link(name = "cfgmgr32", kind = "raw-dylib")]
extern "system" {
    fn CM_Get_Device_Interface_List_SizeW(
        size: *mut u32,
        guid: *const GUID,
        id: *const u16,
        flags: u32,
    ) -> u32;
    fn CM_Get_Device_Interface_ListW(
        guid: *const GUID,
        id: *const u16,
        buffer: *mut u16,
        size: u32,
        flags: u32,
    ) -> u32;
}

// G733 HID++ command and G HUB voltage tables from Battery Hub (MIT, LICENSE-BATTERY-HUB).
fn voltages(pid: u16) -> Option<&'static [u16; 21]> {
    match pid {
        0x0ab5 => Some(&[
            4175, 4127, 4086, 4054, 4001, 3968, 3944, 3914, 3875, 3840, 3818, 3800, 3783, 3771,
            3759, 3744, 3725, 3695, 3675, 3630, 3341,
        ]),
        0x0afe => Some(&[
            3871, 3850, 3836, 3825, 3814, 3805, 3797, 3790, 3783, 3777, 3768, 3755, 3745, 3736,
            3725, 3709, 3688, 3683, 3678, 3626, 3460,
        ]),
        0x0b1f => Some(&[
            4107, 4063, 4024, 3978, 3961, 3934, 3902, 3860, 3837, 3819, 3804, 3791, 3780, 3769,
            3752, 3734, 3719, 3693, 3681, 3640, 3309,
        ]),
        _ => None,
    }
}

pub fn is_g733(vid: u16, pid: u16) -> bool {
    vid == 0x046d && voltages(pid).is_some()
}

#[derive(Debug, PartialEq)]
enum Response {
    Unrelated,
    Offline,
    Battery(u8, bool),
}

fn decode(frame: &[u8], points: &[u16; 21]) -> Response {
    match frame {
        [0x11, _, 0xff, 0x08, 0x0a, ..] => Response::Offline,
        [0x11, _, 0x08, 0x0a, hi, lo, state, ..] => {
            let mv = u16::from_be_bytes([*hi, *lo]);
            if mv < points[20] {
                return Response::Offline;
            }
            let level = if mv >= points[0] {
                100
            } else {
                points
                    .windows(2)
                    .enumerate()
                    .find_map(|(i, pair)| {
                        let [high, low] = [pair[0], pair[1]];
                        (mv >= low).then(|| {
                            let span = u32::from(high - low);
                            let rise = u32::from(mv - low) * 5;
                            95 - i as u8 * 5 + ((rise + span / 2) / span) as u8
                        })
                    })
                    .unwrap_or(0)
            };
            Response::Battery(level, *state == 3)
        }
        _ => Response::Unrelated,
    }
}

struct Handle(HANDLE);
impl Handle {
    fn valid(raw: HANDLE) -> Option<Self> {
        (!raw.is_null() && raw != INVALID_HANDLE_VALUE).then(|| Self(raw))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn interfaces() -> Vec<String> {
    let mut guid = GUID::default();
    let mut len = 0;
    unsafe {
        HidD_GetHidGuid(&mut guid);
        if CM_Get_Device_Interface_List_SizeW(&mut len, &guid, null(), 0) != 0
            || !(2..=131072).contains(&len)
        {
            return Vec::new();
        }
    }
    let mut list = vec![0u16; len as usize];
    if unsafe { CM_Get_Device_Interface_ListW(&guid, null(), list.as_mut_ptr(), len, 0) } != 0 {
        return Vec::new();
    }
    list.split(|ch| *ch == 0)
        .take_while(|path| !path.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

#[derive(Serialize, Clone)]
pub struct DiscoveredHid {
    pub id: String,
    name: String,
    category: String,
    channels: usize,
    relevant: bool,
    calibration: bool,
    related_id: Option<String>,
    connection: &'static str,
    #[serde(skip)]
    paths: Vec<String>,
}

impl DiscoveredHid {
    pub fn candidate(&self, at: u64) -> Option<crate::device_catalog::Candidate> {
        self.relevant.then(|| crate::device_catalog::Candidate {
            device: Device {
                id: self.id.clone(),
                name: self.name.clone(),
                category: self.category.clone(),
                source: "hid".into(),
                connection: self.connection.into(),
                level: Level::Unknown,
                charging: false,
                at,
            },
            calibration: self.calibration,
            related_id: self.related_id.clone(),
        })
    }

    pub fn can_calibrate(&self) -> bool {
        self.calibration
    }
}

pub fn discover(bluetooth_enabled: bool, explicit: bool) -> Vec<DiscoveredHid> {
    let bluetooth = (bluetooth_enabled && explicit)
        .then(crate::devices::bluetooth_containers)
        .unwrap_or_default();
    let mut devices = BTreeMap::<String, DiscoveredHid>::new();
    for path in interfaces().into_iter().take(160) {
        if receiver_id(&path.to_ascii_lowercase()).is_some() {
            continue;
        }
        let transport = crate::devices::hid_transport(&path);
        if !bluetooth_enabled && transport == "bluetooth" {
            continue;
        }
        let Some(handle) = Handle::valid(unsafe {
            CreateFileW(
                wide(&path).as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        }) else {
            continue;
        };
        let mut data = HIDD_ATTRIBUTES {
            Size: size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        if !unsafe { HidD_GetAttributes(handle.0, &mut data) } || data.VendorID == 0 {
            continue;
        }
        let name = hid_string(&handle, HidD_GetProductString)
            .unwrap_or_else(|| crate::i18n::text("Periférico", "Peripheral").into());
        let container = crate::devices::hid_container(&path);
        let related_id = container
            .as_ref()
            .and_then(|key| bluetooth.get(key))
            .cloned()
            .flatten();
        let serial = container
            .or_else(|| {
                hid_string(&handle, HidD_GetSerialNumberString)
                    .filter(|value| !value.trim().is_empty())
            })
            .or_else(|| {
                path.split('#')
                    .nth(2)
                    .and_then(|id| id.rsplit_once('&').map(|(prefix, _)| prefix.to_owned()))
            })
            .unwrap_or_else(|| path.to_owned());
        let id = format!("hid:{:04x}:{:04x}:{serial}", data.VendorID, data.ProductID);
        if id.len() > 256 {
            continue;
        }
        let caps = caps(&handle);
        let kind = match caps.as_ref().map(|caps| (caps.UsagePage, caps.Usage)) {
            Some((1, 2)) => "mouse",
            Some((1, 4 | 5 | 8)) => "controller",
            Some((1, 6)) => "keyboard",
            _ => crate::devices::category(&name),
        };
        let receiver = crate::device_catalog::receiver_name(&name);
        let relevant = kind != "other" || receiver;
        let calibration = caps.as_ref().is_some_and(|caps| {
            caps.UsagePage >= 0xff00 && (2..=128).contains(&caps.InputReportByteLength)
        });
        let connection = if related_id.is_some() {
            "bluetooth"
        } else {
            transport
        };
        let connection = if connection == "usb" && receiver {
            "usb_receiver"
        } else {
            connection
        };
        let category = kind.to_owned();
        devices
            .entry(id.clone())
            .and_modify(|device| {
                device.channels += 1;
                device.calibration |= calibration;
                if !device.relevant && relevant {
                    device.name = name.clone();
                    device.category = category.clone();
                }
                device.relevant |= relevant;
                device.paths.push(path.clone());
            })
            .or_insert(DiscoveredHid {
                id,
                name,
                category,
                channels: 1,
                relevant,
                calibration,
                related_id,
                connection,
                paths: vec![path],
            });
    }
    devices.into_values().collect()
}

#[derive(Serialize)]
pub struct CapturedReport {
    usage_page: u16,
    usage: u16,
    report_id: u8,
    count: u32,
    bytes: Vec<u8>,
}

struct InputReports {
    handle: Handle,
    event: Handle,
    caps: HIDP_CAPS,
}

impl Handle {
    fn open_read(path: &str) -> Option<Self> {
        Self::valid(unsafe {
            CreateFileW(
                wide(path).as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            )
        })
    }
}

impl InputReports {
    fn open(path: &str) -> Option<Self> {
        let handle = Handle::open_read(path)?;
        let caps = caps(&handle)?;
        if caps.UsagePage < 0xff00 || !(2..=128).contains(&caps.InputReportByteLength) {
            return None;
        }
        let event = Handle::valid(unsafe { CreateEventW(null(), 1, 0, null()) })?;
        Some(Self {
            handle,
            event,
            caps,
        })
    }

    fn next(&self, timeout: u32) -> Option<Vec<u8>> {
        let mut bytes = vec![0u8; usize::from(self.caps.InputReportByteLength)];
        let size = transfer(&self.handle, &self.event, timeout, |io, out| unsafe {
            ReadFile(
                self.handle.0,
                bytes.as_mut_ptr(),
                bytes.len() as u32,
                out,
                io,
            )
        })?;
        bytes.truncate(size);
        (size > 1).then_some(bytes)
    }
}

pub fn capture(device: &DiscoveredHid, cancel: &AtomicBool) -> Vec<CapturedReport> {
    let channels: Vec<_> = device
        .paths
        .iter()
        .filter_map(|path| InputReports::open(path))
        .take(12)
        .collect();
    if channels.is_empty() {
        return Vec::new();
    }
    let begin = Instant::now();
    let mut reports: Vec<CapturedReport> = Vec::new();
    while begin.elapsed() < Duration::from_secs(30) && !cancel.load(Ordering::Relaxed) {
        for channel in &channels {
            if cancel.load(Ordering::Relaxed) {
                return Vec::new();
            }
            let Some(bytes) = channel.next(50) else {
                continue;
            };
            let page = channel.caps.UsagePage;
            let usage = channel.caps.Usage;
            if let Some(report) = reports
                .iter_mut()
                .find(|r| r.usage_page == page && r.usage == usage && r.bytes == bytes)
            {
                report.count += 1;
            } else if reports.len() < 24 {
                reports.push(CapturedReport {
                    usage_page: page,
                    usage,
                    report_id: bytes[0],
                    count: 1,
                    bytes,
                });
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    reports
}

pub fn calibrated(
    inventory: &[DiscoveredHid],
    configured: &BTreeMap<String, HidCalibration>,
    at: u64,
) -> Vec<Device> {
    inventory
        .iter()
        .filter_map(|candidate| {
            let profile = configured.get(&candidate.id)?;
            let level = candidate
                .paths
                .iter()
                .filter_map(|path| InputReports::open(path))
                .filter(|input| {
                    input.caps.UsagePage == profile.usage_page && input.caps.Usage == profile.usage
                })
                .find_map(|input| {
                    let bytes = input.next(100)?;
                    let value = u32::from(*bytes.get(profile.offset)?);
                    let max = u32::from(profile.maximum);
                    (bytes[0] == profile.report_id && max > 0)
                        .then(|| (value * 100).div_ceil(max).min(100) as u8)
                });
            Some(Device {
                id: candidate.id.clone(),
                name: profile.name.clone(),
                category: profile.category.clone(),
                source: "calibrated_hid".into(),
                connection: candidate.connection.into(),
                level: level.map_or(Level::Unknown, Level::Percent),
                charging: false,
                at,
            })
        })
        .collect()
}

fn hid_string(
    handle: &Handle,
    read: unsafe extern "system" fn(HANDLE, *mut std::ffi::c_void, u32) -> bool,
) -> Option<String> {
    let mut buffer = [0u16; 96];
    if !unsafe {
        read(
            handle.0,
            buffer.as_mut_ptr().cast(),
            std::mem::size_of_val(&buffer) as u32,
        )
    } {
        return None;
    }
    let value: String = String::from_utf16_lossy(
        &buffer[..buffer
            .iter()
            .position(|ch| *ch == 0)
            .unwrap_or(buffer.len())],
    )
    .chars()
    .filter(|ch| !ch.is_control())
    .collect();
    (!value.trim().is_empty()).then(|| value.trim().to_owned())
}

fn caps(handle: &Handle) -> Option<HIDP_CAPS> {
    let mut data = PHIDP_PREPARSED_DATA::default();
    let mut caps = HIDP_CAPS::default();
    unsafe {
        if !HidD_GetPreparsedData(handle.0, &mut data) {
            return None;
        }
        let status = HidP_GetCaps(data, &mut caps);
        HidD_FreePreparsedData(data);
        (status == HIDP_STATUS_SUCCESS).then_some(caps)
    }
}

fn transfer(
    handle: &Handle,
    event: &Handle,
    timeout: u32,
    start: impl FnOnce(*mut OVERLAPPED, *mut u32) -> i32,
) -> Option<usize> {
    let mut io = OVERLAPPED {
        hEvent: event.0,
        ..Default::default()
    };
    let mut bytes = 0;
    if start(&mut io, &mut bytes) != 0 {
        return Some(bytes as usize);
    }
    unsafe {
        if GetLastError() != ERROR_IO_PENDING {
            return None;
        }
        if GetOverlappedResultEx(handle.0, &io, &mut bytes, timeout, 0) != 0 {
            return Some(bytes as usize);
        }
        CancelIoEx(handle.0, &io);
        // Keep both the OVERLAPPED and its buffer alive until cancellation completes.
        GetOverlappedResult(handle.0, &io, &mut bytes, 1);
    }
    None
}

fn read(path: &str) -> Option<Option<(u8, bool)>> {
    let handle = Handle::valid(unsafe {
        CreateFileW(
            wide(path).as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            null_mut(),
        )
    })?;
    let mut properties = HIDD_ATTRIBUTES {
        Size: size_of::<HIDD_ATTRIBUTES>() as u32,
        ..Default::default()
    };
    if !unsafe { HidD_GetAttributes(handle.0, &mut properties) } || properties.VendorID != 0x046d {
        return None;
    }
    let points = voltages(properties.ProductID)?;
    let caps = caps(&handle)?;
    if (caps.UsagePage, caps.Usage) != (0xff43, 0x0202)
        || !(7..=512).contains(&caps.InputReportByteLength)
        || !(20..=512).contains(&caps.OutputReportByteLength)
    {
        return None;
    }
    // The outer value identifies the battery collection, even when the headset is silent.
    Some((|| {
        let event = Handle::valid(unsafe { CreateEventW(null(), 1, 0, null()) })?;
        let mut request = vec![0u8; caps.OutputReportByteLength as usize];
        request[..4].copy_from_slice(&[0x11, 0xff, 0x08, 0x0a]);
        unsafe {
            HidD_FlushQueue(handle.0);
        }
        if transfer(&handle, &event, 500, |io, bytes| unsafe {
            WriteFile(handle.0, request.as_ptr(), request.len() as u32, bytes, io)
        })? != request.len()
        {
            return None;
        }
        let mut frame = vec![0u8; caps.InputReportByteLength as usize];
        let until = Instant::now() + Duration::from_millis(1500);
        while let Some(remaining) = until.checked_duration_since(Instant::now()) {
            let timeout = (remaining.as_millis() as u32).max(1);
            let count = transfer(&handle, &event, timeout, |io, bytes| unsafe {
                ReadFile(handle.0, frame.as_mut_ptr(), frame.len() as u32, bytes, io)
            })?;
            match decode(frame.get(..count)?, points) {
                Response::Unrelated => {}
                Response::Offline => return None,
                Response::Battery(level, charging) => return Some((level, charging)),
            }
        }
        None
    })())
}

// Check the actual telephony collection, not a revision-specific MI/COL number.
fn phone_handle(path: &str) -> Option<Handle> {
    let handle = Handle::open_read(path)?;
    let info = caps(&handle)?;
    if (info.UsagePage, info.Usage, info.InputReportByteLength) != (0x0b, 1, 2) {
        return None;
    }
    let mut data = PHIDP_PREPARSED_DATA::default();
    let mut button = HIDP_BUTTON_CAPS::default();
    let mut count = 1;
    unsafe {
        if !HidD_GetPreparsedData(handle.0, &mut data) {
            return None;
        }
        // Telephony / Phone Mute. Require exactly one instance on report 8.
        let status =
            HidP_GetSpecificButtonCaps(HidP_Input, 0x0b, 0, 0x2f, &mut button, &mut count, data);
        HidD_FreePreparsedData(data);
        (status == HIDP_STATUS_SUCCESS && count == 1 && button.ReportID == 8).then_some(handle)
    }
}

pub(crate) fn microphone_muted(path: &str) -> Option<bool> {
    let handle = phone_handle(path)?;
    let mut report = [0x08u8, 0];
    // Read the current telephony state only, never an audio stream or a control write.
    unsafe { HidD_GetInputReport(handle.0, report.as_mut_ptr().cast(), report.len() as u32) }
        .then(|| crate::microphone::g733_mute(&report))
        .flatten()
}

fn phone_path(paths: &[(String, String)], accepts: impl Fn(&str) -> bool) -> Option<&str> {
    let mut phones = paths.iter().filter(|(_, path)| accepts(path));
    let (_, path) = phones.next()?;
    phones.next().is_none().then_some(path.as_str())
}

fn receiver_groups(
    paths: impl IntoIterator<Item = String>,
    container: impl Fn(&str) -> Option<String>,
) -> BTreeMap<String, Vec<(String, String)>> {
    let mut groups: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for path in paths {
        let Some(id) = receiver_id(&path.to_ascii_lowercase()) else {
            continue;
        };
        let group =
            container(&path).map_or_else(|| format!("hid:{id}"), |key| format!("usb:{key}"));
        groups.entry(group).or_default().push((id, path));
    }
    for paths in groups.values_mut() {
        paths.sort();
    }
    groups
}

pub fn scan(at: u64, links: &mut crate::microphone::Links) -> Vec<Device> {
    receiver_groups(interfaces(), crate::devices::hid_container)
        .into_iter()
        .map(|(group, paths)| {
            let mut primary = None;
            let battery = paths.iter().find_map(|(id, path)| {
                let value = read(path)?;
                primary.get_or_insert(id);
                value
            });
            let id = primary.unwrap_or(&paths[0].0);
            if battery.is_some() {
                let endpoint = group.strip_prefix("usb:");
                // receiver_groups confines the search to this physical USB container.
                let phone = phone_path(&paths, |path| phone_handle(path).is_some());
                links.insert(
                    format!("g733:{id}"),
                    crate::microphone::Link::G733 {
                        endpoint: endpoint.map(str::to_owned),
                        phone: phone.map(str::to_owned),
                    },
                );
            }
            let (level, charging) = battery.map_or((Level::Unknown, false), |(level, charging)| {
                (Level::Percent(level), charging)
            });
            Device {
                id: format!("g733:{id}"),
                name: "G733 Gaming Headset".into(),
                category: "headset".into(),
                source: "logitech_g733".into(),
                connection: "usb_receiver".into(),
                level,
                charging,
                at,
            }
        })
        .collect()
}

fn receiver_id(path: &str) -> Option<String> {
    let mut segments = path.split('#');
    segments.next()?;
    let hardware = segments.next()?;
    let mut fields = hardware.split('&');
    let vid = u16::from_str_radix(fields.next()?.strip_prefix("vid_")?, 16).ok()?;
    let pid = u16::from_str_radix(fields.next()?.strip_prefix("pid_")?, 16).ok()?;
    if !is_g733(vid, pid) {
        return None;
    }
    let instance = segments.next()?;
    // Collections of a composite HID interface share an instance prefix.
    let (interface, instance) = match (hardware.rsplit_once("&col"), instance.rsplit_once('&')) {
        (Some((interface, _)), Some((parent, _))) => (interface, parent),
        _ => (hardware, instance),
    };
    Some(format!("{interface}:{instance}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn phone_is_unique_and_belongs_to_the_battery_receiver() {
        for pid in ["0AB5", "0AFE", "0B1F"] {
            let path = format!(r"\?hid#VID_046D&PID_{pid}&MI_04&COL05#7&receiver&0&0001#{{hid}}");
            let other = path.replace("receiver", "other");
            let battery = path.replace("COL05", "COL03");
            let groups = receiver_groups([other, path.clone(), battery], |_| None);
            assert_eq!(groups.len(), 2);
            let group = groups.values().find(|g| g.len() == 2).unwrap();
            assert_eq!(
                phone_path(group, |p| p.contains("COL05")),
                Some(path.as_str())
            );
            assert_eq!(phone_path(group, |_| true), None);
            assert_eq!(phone_path(group, |_| false), None);
        }
    }

    #[test]
    fn g733_groups_collections_by_receiver_and_excludes_other_devices() {
        let audio = r"\\?\hid#vid_046d&pid_0ab5&mi_03&col01#7&receiver&0&0000#{hid}";
        let battery = r"\\?\hid#vid_046d&pid_0ab5&mi_03&col03#7&receiver&0&0002#{hid}";
        assert!(receiver_id(audio).is_some());
        assert_eq!(receiver_id(audio), receiver_id(battery));
        assert_ne!(
            receiver_id(audio),
            receiver_id(&audio.replace("receiver", "other"))
        );
        assert!(receiver_id(&battery.replace("vid_046d", "vid_03f0")).is_none());
        let auxiliary = audio.replace("mi_03", "mi_01");
        let second_receiver = audio.replace("receiver", "other");
        let grouped = receiver_groups(
            [
                audio.to_owned(),
                battery.to_owned(),
                auxiliary,
                second_receiver,
            ],
            |path| {
                Some(
                    if path.contains("other") {
                        "second"
                    } else {
                        "first"
                    }
                    .into(),
                )
            },
        );
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped["usb:first"].len(), 3);
        assert_eq!(grouped["usb:second"].len(), 1);
    }

    #[test]
    fn g733_decodes_each_model_and_ignores_other_or_offline_reports() {
        for (pid, mv) in [(0x0ab5, 4054u16), (0x0afe, 3825), (0x0b1f, 3978)] {
            let curve = voltages(pid).unwrap();
            let [hi, lo] = mv.to_be_bytes();
            assert_eq!(
                decode(&[0x11, 0xff, 0x08, 0x0a, hi, lo, 3], curve),
                Response::Battery(85, true)
            );
            assert_eq!(
                decode(&[0x11, 0xff, 0x08, 0x1a, hi, lo, 3], curve),
                Response::Unrelated
            );
            assert_eq!(
                decode(&[0x11, 0xff, 0xff, 0x08, 0x0a, 5], curve),
                Response::Offline
            );
            assert_eq!(
                decode(&[0x11, 0xff, 0x08, 0x0a, 0, 0, 0], curve),
                Response::Offline
            );
        }
    }
}

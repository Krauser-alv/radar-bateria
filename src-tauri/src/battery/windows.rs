use super::{ChargeState, InternalReading, InternalScan, SystemCharge};
use std::{
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Devices::DeviceAndDriverInstallation::{
        CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW,
        CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CR_BUFFER_SMALL, CR_SUCCESS, GUID_DEVCLASS_BATTERY,
    },
    Foundation::{GENERIC_READ, HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    },
    System::{Power::*, IO::DeviceIoControl},
};

fn system_status() -> Option<SYSTEM_POWER_STATUS> {
    let mut status = SYSTEM_POWER_STATUS::default();
    (unsafe { GetSystemPowerStatus(&mut status) } != 0 && status.BatteryFlag != 255)
        .then_some(status)
}

fn system_reading(status: SYSTEM_POWER_STATUS, at: u64) -> Option<SystemCharge> {
    let percent = status.BatteryLifePercent;
    if status.BatteryFlag & 128 != 0 || percent > 100 {
        return None;
    }
    let state = if status.BatteryFlag & 8 != 0 {
        ChargeState::Charging
    } else {
        match status.ACLineStatus {
            0 => ChargeState::Discharging,
            1 if percent == 100 => ChargeState::Full,
            1 => ChargeState::Connected,
            _ => ChargeState::Unknown,
        }
    };
    Some(SystemCharge {
        percent: f64::from(percent),
        state,
        at: Some(at),
    })
}

pub fn scan() -> InternalScan {
    let system = system_status();
    // This fast system call also avoids opening battery class handles on desktops.
    if system
        .as_ref()
        .is_some_and(|status| status.BatteryFlag & 128 != 0)
    {
        return InternalScan::default();
    }
    let Some(paths) = battery_paths() else {
        return InternalScan {
            incomplete: true,
            ..InternalScan::default()
        };
    };
    let mut result = InternalScan::default();
    for path in paths
        .split_inclusive(|unit| *unit == 0)
        .take_while(|part| part.len() > 1)
    {
        match reading(path) {
            Ok(Some(reading)) => result.batteries.push(reading),
            Ok(None) => {}
            Err(()) => result.incomplete = true,
        }
    }
    result
        .batteries
        .sort_by(|left, right| left.id.cmp(&right.id));
    // Ignore system-status UPS readings when the battery class has no internal pack.
    if !result.batteries.is_empty() {
        result.system = system.and_then(|status| system_reading(status, crate::now()));
    }
    result
}

fn battery_paths() -> Option<Vec<u16>> {
    let flags = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    // The enumerated set may change between the size and the list calls.
    for _ in 0..3 {
        let mut size = 0;
        if unsafe {
            CM_Get_Device_Interface_List_SizeW(&mut size, &GUID_DEVCLASS_BATTERY, null(), flags)
        } != CR_SUCCESS
            || !(1..=64 * 1024).contains(&size)
        {
            return None;
        }
        let mut buffer = vec![0; size as usize];
        match unsafe {
            CM_Get_Device_Interface_ListW(
                &GUID_DEVCLASS_BATTERY,
                null(),
                buffer.as_mut_ptr(),
                size,
                flags,
            )
        } {
            CR_SUCCESS => return Some(buffer),
            CR_BUFFER_SMALL => continue,
            _ => return None,
        }
    }
    None
}

fn query<I, O: Default>(handle: &OwnedHandle, code: u32, input: &I) -> Option<O> {
    let mut output = O::default();
    let mut bytes = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle.as_raw_handle() as HANDLE,
            code,
            (input as *const I).cast(),
            size_of::<I>() as u32,
            (&mut output as *mut O).cast(),
            size_of::<O>() as u32,
            &mut bytes,
            null_mut(),
        )
    };
    (ok != 0 && bytes as usize == size_of::<O>()).then_some(output)
}

fn reading(path: &[u16]) -> Result<Option<InternalReading>, ()> {
    // The three query IOCTLs require FILE_READ_ACCESS. No write handle is needed.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(());
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    let tag: u32 = query(&handle, IOCTL_BATTERY_QUERY_TAG, &0u32).ok_or(())?;
    if tag == 0 {
        return Ok(None);
    }
    let information = BATTERY_QUERY_INFORMATION {
        BatteryTag: tag,
        InformationLevel: BatteryInformation,
        AtRate: 0,
    };
    let info: BATTERY_INFORMATION =
        query(&handle, IOCTL_BATTERY_QUERY_INFORMATION, &information).ok_or(())?;
    if info.Capabilities & BATTERY_SYSTEM_BATTERY == 0
        || info.Capabilities & BATTERY_IS_SHORT_TERM != 0
    {
        return Ok(None);
    }
    let status: Option<BATTERY_STATUS> = query(
        &handle,
        IOCTL_BATTERY_QUERY_STATUS,
        &BATTERY_WAIT_STATUS {
            BatteryTag: tag,
            ..Default::default()
        },
    );
    let known = |value: u32| (value != BATTERY_UNKNOWN_CAPACITY).then_some(f64::from(value));
    let charge = status.and_then(|status| {
        let remaining = known(status.Capacity)?;
        let full = known(info.FullChargedCapacity).filter(|n| *n > 0.0)?;
        let percent = remaining / full * 100.0;
        (percent <= 105.0).then_some(percent.min(100.0))
    });
    let state = status.map_or(ChargeState::Unknown, |status| {
        if status.PowerState & BATTERY_CHARGING != 0 {
            ChargeState::Charging
        } else if status.PowerState & BATTERY_DISCHARGING != 0 {
            ChargeState::Discharging
        } else if status.PowerState & BATTERY_POWER_ON_LINE != 0 && charge == Some(100.0) {
            ChargeState::Full
        } else if status.PowerState & BATTERY_POWER_ON_LINE != 0 {
            ChargeState::Connected
        } else {
            ChargeState::Unknown
        }
    });
    let time_to_empty = if state == ChargeState::Discharging {
        query::<_, u32>(
            &handle,
            IOCTL_BATTERY_QUERY_INFORMATION,
            &BATTERY_QUERY_INFORMATION {
                InformationLevel: BatteryEstimatedTime,
                ..information
            },
        )
        .filter(|time| *time != BATTERY_UNKNOWN_TIME)
        .map(u64::from)
    } else {
        None
    };
    let absolute = info.Capabilities & BATTERY_CAPACITY_RELATIVE == 0;
    // Stable local slot identifier without retaining the raw device interface path.
    let id = path
        .iter()
        .flat_map(|unit| unit.to_le_bytes())
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte.to_ascii_lowercase())).wrapping_mul(0x100000001b3)
        });
    Ok(Some(InternalReading {
        id: format!("internal:{id:016x}"),
        charge,
        design_mwh: absolute.then(|| known(info.DesignedCapacity)).flatten(),
        full_mwh: absolute.then(|| known(info.FullChargedCapacity)).flatten(),
        cycles: (info.CycleCount != 0 && info.CycleCount != u32::MAX).then_some(info.CycleCount),
        state,
        time_to_empty,
        at: Some(crate::now()),
    }))
}

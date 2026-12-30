export function transportGroup(device){
  if(device.source==='xinput')return 'xinput'
  if(['bluetooth','bluetooth_le'].includes(device.connection) || ['ble','bluetooth_windows'].includes(device.source))return 'bluetooth'
  if(['usb','usb_receiver','wired'].includes(device.connection) || ['hid','linux_hid','windows_hid','calibrated_hid','logitech_g733'].includes(device.source))return 'usb'
  return 'other'
}

export function matchesDiscovery(device, filter, query, labels=[]){
  if(filter!=='all' && transportGroup(device)!==filter)return false
  const trimmed=(query ?? '').trim()
  if(!trimmed) return true
  const normalize=text=>text.normalize('NFD').replace(/\p{Diacritic}/gu,'').toLocaleLowerCase()
  const index=normalize([device.name,device.manufacturer,device.category,device.source,...labels].filter(Boolean).join(' '))
  return normalize(trimmed).split(/\s+/).every(word=>index.includes(word))
}

// XInput's wired report describes the current power source. It does not establish
// that the controller lacks a battery when used wirelessly.
function hasTemporaryWiredPower(device){
  return device.level==='wired' && device.source==='xinput'
}

function hasBattery(level) {
  return (Number.isInteger(level?.percent) && level.percent>=0 && level.percent<=100) ||
    (Number.isInteger(level?.tier) && level.tier>=0 && level.tier<=3)
}

export function discoveryGroups(snapshot, settings) {
  const known = new Map((snapshot.known_devices ?? []).filter(device=>device.category!=='internal').map(device=>[device.id,device]))
  const tracked = id=>settings.tracked===null || settings.tracked.includes(id)
  const detected = new Map()
  for(const candidate of snapshot.discovery ?? []) detected.set(candidate.id,candidate)
  for(const reading of snapshot.devices ?? []) {
    if(reading.category==='internal') continue
    const indexed=detected.get(reading.id)
    const connection=reading.connection==='manual' && indexed ? indexed.connection : reading.connection
    detected.set(reading.id,{...indexed,...reading,connection})
  }
  // Only relations reported by the OS can identify two rows as one device.
  // Keep registered IDs so preferences and history stay with their original record.
  for(const [id,device] of detected) {
    const primary=device.related_id
    if(!primary || primary===id || !detected.has(primary)) continue
    const aliasSaved=tracked(id) || Boolean(settings.devices[id])
    const primarySaved=tracked(primary) || Boolean(settings.devices[primary])
    const preferCalibration=device.calibration && !hasBattery(detected.get(primary).level)
    if(!aliasSaved && (primarySaved || !preferCalibration)) detected.delete(id)
    else if(!primarySaved) detected.delete(primary)
  }
  const compatible=[],other=[],registered=[]
  for(const device of detected.values()) {
    const hidden=Boolean(settings.devices[device.id]?.hidden)
    const battery=hasBattery(device.level)
    let status='no_reading'
    if(battery) status='battery'
    else if(device.level==='wired') status='wired'
    else if(device.connection==='usb_receiver') status='receiver'
    else if(device.calibration) status='calibration'
    else if(device.source==='hid' || device.source==='linux_hid') status='manual_only'
    const row={...device,status,hidden,known:known.has(device.id),tracked:tracked(device.id)}
    if(row.tracked && !hidden) registered.push(row)
    else if(battery || hasTemporaryWiredPower(device)) compatible.push(row)
    else other.push(row)
  }
  for(const device of known.values()) {
    if(detected.has(device.id) || !tracked(device.id)) continue
    const hidden=Boolean(settings.devices[device.id]?.hidden)
    const row={...device,status:'disconnected',level:'unknown',hidden,known:true,tracked:true}
    registered.push(row)
  }
  const addable=compatible.filter(device=>!device.hidden && !device.tracked)
  const pending=addable.length + other.filter(device=>!device.hidden && !device.tracked && device.level!=='wired').length
  return {compatible,other,registered,addable,pending}
}

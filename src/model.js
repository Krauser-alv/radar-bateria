export const appName = 'Radar de Batería'
export const labels = ['Crítica', 'Baja', 'Media', 'Completa']
export const kinds = { controller:'Mando', mouse:'Mouse', keyboard:'Teclado', headset:'Audífonos', other:'Otro' }
export const sources = { xinput:'XInput', upower:'UPower', bluetooth_windows:'Bluetooth de Windows', ble:'BLE Battery Service', windows_hid:'Mando HID de Windows', logitech_g733:'Receptor USB Logitech', manual:'Lectura manual', calibrated_hid:'HID calibrado', demo:'Ejemplo' }
export const themeModes = ['system','light','dark','custom','contrast']
export const clone = value => JSON.parse(JSON.stringify(value))
export const defaultTheme = {
  version:1, mode:'system', background:'#34251f', text:'#fff4e8',
  accent:'#f4ae96', good:'#f4ae96', low:'#ffd48a', critical:'#ff9da9', font:'system', radius:13, spacing:8,
}
export const defaultProfile = {
  id:'gaming', name:'General', style:1, size:100, opacity:50, smart:true, alerts:true,
  horizontal:false, controllers:false, categories:[], excluded:[], detached:[], positions:{},
  theme:defaultTheme, threshold:20, tier_threshold:1,
}
export function defaults() {
  return {
    version:4, enabled:true, active:'gaming', shortcut:'Ctrl+Alt+B', shortcut_enabled:true, overlay_game:false,
    startup_minimized:true, compact_cards:false, manual_order:false, device_order:[], reduce_motion:false,
    notify_charging:false, notify_charged:false, notify_stale:false, stale_days:7,
    devices:{}, tracked:[], show_internal_batteries:null, manual_devices:{}, calibrated_devices:{}, startup:false, tray_close:true, poll_secs:30, poll_devices_secs:30, bluetooth:true, history:true, retention:90, migrated:false,
    profiles:[clone(defaultProfile)],
  }
}
export function samples(count=2) {
  const readings = [
    ['Xbox Wireless Controller','controller',76], ['G733 Gaming Headset','headset',85],
    ['Mouse inalámbrico','mouse',92], ['Teclado','keyboard',97],
  ]
  return Array.from({length:count}, (_,i) => {
    const [name,category,percent]=readings[i%readings.length]
    return {id:'demo:'+i, name, icon:category, category, source:'demo', level:{percent},
      charging:i===2, low:false, demo:true}
  })
}
export function levelText(level) {
  if (typeof level?.percent === 'number') return level.percent+' %'
  if (typeof level?.tier === 'number') return labels[level.tier] ?? 'Sin lectura'
  return level === 'wired' ? 'Por cable' : 'Sin lectura'
}
export function tone(row) {
  if (row.level?.tier===0 || row.level?.percent<=20) return 'critical'
  if (row.level?.tier===1 || row.level?.percent<=40) return 'low'
  if (row.charging) return 'charge'
  return 'good'
}
export function selected(items,id,on) {
  return on ? [...new Set([...items,id])] : items.filter(item=>item!==id)
}
export function isSelectable(device,settings,now=Date.now()/1000) {
  const level = device.level
  return !settings.devices[device.id]?.hidden && now-device.at <= 65 &&
    (Number.isInteger(level?.tier) && level.tier>=0 && level.tier<=3 ||
     Number.isInteger(level?.percent) && level.percent>=0 && level.percent<=100)
}
export function parseTheme(text) {
  if (new TextEncoder().encode(text).length>8192) throw Error('El tema supera 8 KB.')
  const value=JSON.parse(text)
  const allowed=Object.keys(defaultTheme)
  if (!value || typeof value!=='object' || Array.isArray(value) || Object.keys(value).length!==allowed.length ||
      allowed.some(k=>!(k in value)) || value.version!==1 || !themeModes.includes(value.mode) ||
      !['system','mono','serif'].includes(value.font) || !Number.isInteger(value.radius) || value.radius<0 || value.radius>28 ||
      !Number.isInteger(value.spacing) || value.spacing<4 || value.spacing>20 ||
      ['background','text','accent','good','low','critical'].some(k=>typeof value[k]!=='string' || !/^#[0-9a-f]{6}$/i.test(value[k]))) {
    throw Error('El archivo no contiene un tema Volt válido.')
  }
  return value
}
export function csv(points) {
  const cell = value => {
    const string=String(value)
    const safe=/^[\t\r\n =+\-@]/.test(string) ? "'"+string : string
    return '"'+safe.replaceAll('"','""')+'"'
  }
  return ['Dispositivo,Nombre,Fuente,Sesión,Inicio UTC,Fin UTC,Tipo,Nivel,Cargando',
    ...points.map(p=>[p.device,p.name,p.source,p.session,new Date(p.at*1000).toISOString(),
      new Date(p.until*1000).toISOString(),p.kind,p.level,p.charging?'sí':'no'].map(cell).join(','))].join('\r\n')
}

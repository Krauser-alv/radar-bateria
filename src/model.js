import {computed} from 'vue'
import {t} from './i18n.js'
export const appName = 'Radar de Batería'
export const labels = computed(()=>[t('ui.critica'), t('ui.baja'), t('ui.media'), t('ui.completa')])
export const kinds = computed(()=>({ controller:t('ui.mando'), mouse:t('ui.mouse'), keyboard:t('ui.teclado'), headset:t('ui.audifonos'), other:t('ui.otro') }))
export const sources = computed(()=>({ xinput:'XInput', upower:'UPower', bluetooth_windows:t('ui.bluetooth_de_windows'), ble:'BLE Battery Service', windows_hid:t('ui.mando_hid_de_windows'), logitech_g733:t('ui.receptor_usb_logitech'), manual:t('ui.lectura_manual'), calibrated_hid:t('ui.hid_calibrado'), ...(import.meta.env && import.meta.env.DEV ? {demo:t('ui.ejemplo')} : {}) }))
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
    appearance:{palette:'titanium',icon:'bolt',surface:'solid',glass_intensity:50,hud_glass:false},
    navigation:'dock', rail_expanded:false, version:4, check_updates:true, update_prompt_seen:true, language:'system', enabled:true, active:'gaming', shortcut:'Ctrl+Alt+B', shortcut_enabled:true, overlay_game:false,
    startup_minimized:true, compact_cards:false, manual_order:false, device_order:[], reduce_motion:false,
    notify_charging:false, notify_charged:false, notify_stale:false, stale_days:7,
    devices:{}, tracked:[], show_internal_batteries:null, manual_devices:{}, calibrated_devices:{}, startup:false, tray_close:true, poll_secs:30, poll_devices_secs:30, bluetooth:true, history:true, retention:0, migrated:false,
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
export function displayName(device,options={}) {
  if(options.alias)return options.alias
  const internal=device.category==='internal' && /^Batería interna (\d+)$/.exec(device.name)
  return internal?t('native.internal_battery',{count:internal[1]}):device.name
}
// Visual weight for XInput levels, never a measured percentage. Mirrors Level::score.
const tierScores = [5,35,65,100]
export function chargeScore(level) {
  return level?.percent ?? tierScores[level?.tier]
}
export function levelText(level) {
  if (typeof level?.percent === 'number') return level.percent+' %'
  if (typeof level?.tier === 'number') return labels.value[level.tier] ?? t('ui.sin_lectura')
  return level === 'wired' ? t('ui.por_cable') : t('ui.sin_lectura')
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
  if (new TextEncoder().encode(text).length>8192) throw Error(t('ui.el_tema_supera_8_kb'))
  const value=JSON.parse(text)
  const allowed=Object.keys(defaultTheme)
  if (!value || typeof value!=='object' || Array.isArray(value) || Object.keys(value).length!==allowed.length ||
      allowed.some(k=>!(k in value)) || value.version!==1 || !themeModes.includes(value.mode) ||
      !['system','mono','serif'].includes(value.font) || !Number.isInteger(value.radius) || value.radius<0 || value.radius>28 ||
      !Number.isInteger(value.spacing) || value.spacing<4 || value.spacing>20 ||
      ['background','text','accent','good','low','critical'].some(k=>typeof value[k]!=='string' || !/^#[0-9a-f]{6}$/i.test(value[k]))) {
    throw Error(t('ui.el_archivo_no_contiene_un_tema_volt_valido'))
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

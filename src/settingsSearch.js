import {t} from './i18n.js'

// One catalog for every settings entry that the global command palette can find.
export const settingsCategories=[
  ['appearance','ui.apariencia'],
  ['indicator','ui.indicador_flotante'],
  ['notifications','ui.notificaciones'],
  ['monitoring','redesign.monitoring'],
  ['data','redesign.storage'],
  ['support','redesign.support'],
]
export const settingsCatalog=[
  {category:'appearance',id:'setting-palette',label:'appearance.color',keywords:'redesign.key_theme'},
  {category:'appearance',id:'setting-icon',label:'appearance.icon',keywords:'redesign.key_theme'},
  {category:'appearance',id:'setting-theme',label:'ui.tema',keywords:'redesign.key_theme'},
  {category:'appearance',id:'setting-language',label:'ui.idioma',keywords:'redesign.key_language'},
  {category:'appearance',id:'setting-cards',label:'ui.tamano_de_las_tarjetas',keywords:'ui.tarjetas_detalladas_o_una_cuadricula_compacta'},
  {category:'appearance',id:'setting-order',label:'ui.orden_de_los_dispositivos',keywords:'ui.primero_los_mas_urgentes_o_arrastra_las_tarjetas_a_tu_orden'},
  {category:'appearance',id:'setting-reduce-motion',label:'ui.reducir_animaciones',keywords:'ui.desactiva_las_transiciones_y_el_resaltado_al_pasar_el_raton'},
  {category:'appearance',id:'setting-navigation',label:'navigation.style',keywords:'navigation.key'},
  {category:'appearance',id:'setting-rendering',label:'appearance.memory',keywords:'appearance.memory_hint',platform:'desktop'},
  {category:'indicator',id:'setting-hud',label:'ui.mostrar_dispositivos_conectados',keywords:'redesign.key_mic redesign.hud_visibility_hint'},
  {category:'indicator',id:'setting-style',label:'ui.estilo',keywords:'ui.estilo_del_indicador'},
  {category:'indicator',id:'setting-orientation',label:'ui.orientacion',keywords:'ui.orientacion'},
  {category:'indicator',id:'setting-size',label:'ui.tamano',keywords:'ui.tamano'},
  {category:'indicator',id:'setting-controllers',label:'ui.solo_mandos',keywords:'ui.solo_mandos'},
  {category:'indicator',id:'setting-opacity',label:'ui.opacidad',keywords:'redesign.hud_opacity_hint'},
  {category:'indicator',id:'setting-hud-glass',label:'appearance.hud_glass',keywords:'appearance.hud_glass_hint'},
  {category:'indicator',id:'setting-smart',label:'ui.opacidad_inteligente',keywords:'ui.sube_la_opacidad_al_100_cuando_la_bateria_este_baja'},
  {category:'indicator',id:'setting-game',label:'ui.modo_de_juego_automatico',keywords:'ui.muestra_el_indicador_cuando_la_ventana_activa_ocupa_toda_la_pantalla'},
  {category:'indicator',id:'setting-shortcut',label:'ui.atajo_del_indicador',keywords:'redesign.key_mic'},
  {category:'notifications',id:'setting-notifications',label:'ui.notificaciones',keywords:'ui.umbral_de_bateria_baja'},
  {category:'notifications',id:'setting-low-alerts',label:'ui.avisos_de_bateria_baja',keywords:'ui.avisa_cuando_un_dispositivo_baja_del_umbral'},
  {category:'notifications',id:'setting-threshold',label:'ui.umbral_de_aviso',keywords:'ui.avisa_a_este_nivel_o_por_debajo'},
  {category:'notifications',id:'setting-test-battery',label:'ui.prueba_de_bateria_baja',keywords:'ui.probar_notificacion'},
  {category:'notifications',id:'setting-charge-alert',label:'ui.aviso_de_carga',keywords:'ui.avisa_cuando_un_dispositivo_empieza_a_cargar'},
  {category:'notifications',id:'setting-full-alert',label:'ui.aviso_de_carga_completa',keywords:'ui.avisa_cuando_un_dispositivo_termina_de_cargar'},
  {category:'notifications',id:'setting-stale-alert',label:'ui.aviso_de_lectura_antigua',keywords:'ui.avisa_si_se_pasa_mucho_tiempo_sin_una_lectura_usa_el_historial_local'},
  {category:'notifications',id:'setting-stale-days',label:'ui.avisar_despues_de',keywords:'ui.dias_hasta_el_aviso'},
  {category:'monitoring',id:'setting-startup-toggle',label:'ui.abrir_al_iniciar_sesion',keywords:'redesign.key_startup'},
  {category:'monitoring',id:'setting-startup-minimized',label:'ui.iniciar_minimizado',keywords:'ui.empieza_en_la_bandeja_sin_ventana'},
  {category:'monitoring',id:'setting-tray-close',label:'ui.seguir_al_cerrar_la_ventana',keywords:'ui.mantiene_el_indicador_y_las_lecturas_activos_en_segundo_plano'},
  {category:'monitoring',id:'setting-interval',label:'ui.intervalo_de_actualizacion',keywords:'ui.frecuencia_de_lectura_para_bluetooth_usb_y_otros_perifericos redesign.interval_presets'},
  {category:'monitoring',id:'setting-bluetooth',label:'ui.lecturas_bluetooth',keywords:'ui.intervalo_de_actualizacion'},
  {category:'monitoring',id:'setting-internal',label:'ui.bateria_interna_en_dispositivos',keywords:'ui.la_bateria_del_equipo_siempre_esta_disponible_en_salud_de_bateria',platform:'native'},
  {category:'monitoring',id:'setting-xinput-interval',label:'ui.intervalo_de_xinput',keywords:'ui.frecuencia_de_lectura_para_mandos_xbox_compatibles_con_xinput',platform:'desktop'},
  {category:'monitoring',id:'setting-xinput-threshold',label:'ui.umbral_de_bateria_baja',keywords:'ui.xinput_informa_por_niveles_de_carga',platform:'desktop'},
  {category:'data',id:'setting-history',label:'redesign.storage',keywords:'redesign.key_data ui.historial',platform:'native'},
  {category:'support',id:'setting-updates',label:'about.updates',keywords:'redesign.key_updates',platform:'native'},
  {category:'support',id:'setting-help',label:'ui.ayuda',keywords:'about.support'},
]
const categoryLabels=new Map(settingsCategories)

export const normalizeSearch=text=>text.normalize('NFD').replace(/\p{Diacritic}/gu,'').toLocaleLowerCase()

export function searchSettings(query,{native=false,linux=false}={}){
  const terms=normalizeSearch(query.trim()).split(/\s+/).filter(Boolean)
  if(!terms.length) return []
  return settingsCatalog.filter(item=>{
    if(item.platform==='native' && !native) return false
    if(item.platform==='desktop' && (!native || linux)) return false
    const text=normalizeSearch(t(item.label)+' '+item.keywords.split(' ').map(key=>t(key)).join(' '))
    return terms.every(term=>text.includes(term))
  }).map(item=>({
    key:'setting:'+item.category+':'+item.id,
    category:item.category,
    settingId:item.id,
    label:t(item.label),
    context:t(categoryLabels.get(item.category) ?? 'ui.ajustes'),
  }))
}

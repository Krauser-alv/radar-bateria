<script setup>
import {t,regionalLocale,plural,localizedTarget} from './i18n.js'
import {computed,onUnmounted,ref,shallowRef,watch} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {BatteryMedium,Download,Trash2} from 'lucide-vue-next'
import {labels,sources} from './model.js'
const props=defineProps({native:Boolean, visible:Boolean, enabled:Boolean, onError:Function, revision:Number,initialDevice:{type:String,default:''},initialDays:{type:Number,default:30},navigationRequest:{type:Number,default:0}})
const periods=[7,30,90,180,365,730,0]
const device=ref(props.initialDevice),days=ref(props.initialDays),view=shallowRef({devices:[],points:[],sessions:0,hours:0,total_points:0})
const loading=ref(false),available=ref(false),busy=ref(false),status=ref('')
const confirmation=ref(null),dialog=ref(null)
const selectedName=computed(()=>view.value.devices.find(([id])=>id===device.value)?.[1])
const canExport=computed(()=>available.value && !loading.value && !busy.value && view.value.points.length>0)
const canSplit=computed(()=>available.value && !loading.value && !busy.value && props.enabled && Boolean(selectedName.value))
const canClear=computed(()=>available.value && !loading.value && !busy.value && (device.value?Boolean(selectedName.value):view.value.devices.length>0))
let request=0
async function load(){
  if (!props.native || !props.visible) return
  const id=++request
  loading.value=true
  try {
    const result=await invoke('history_view',{device:device.value||null,days:days.value})
    if(id===request){
      view.value=result
      available.value=true
    }
  }catch(error){
    if(id===request){
      available.value=false
      props.onError(error)
    }
  }finally{
    if(id===request) loading.value=false
  }
}
onUnmounted(()=>{request++})
watch([device,days,()=>props.visible,()=>props.revision,()=>props.navigationRequest],
  ([selected,period,visible,revision,navigation],[previousDevice,previousDays,wasVisible,previousRevision,previousNavigation])=>{
    if(navigation!==previousNavigation && (selected!==props.initialDevice || period!==props.initialDays)){
      device.value=props.initialDevice
      days.value=props.initialDays
      return
    }
    const filtersChanged=selected!==previousDevice || period!==previousDays
    if(filtersChanged) status.value=''
    if(!visible){request++;loading.value=false}
    else if(filtersChanged || visible!==wasVisible || revision!==previousRevision) void load()
  },{immediate:true})
const series=computed(()=>{
  const all=view.value.points
  if (!device.value || !all.length) return null
  const range=Math.max(1,all.at(-1).until-all[0].at)
  const kind=all.at(-1).kind
  const matching=all.filter(p=>p.kind===kind)
  const segments=[]
  for(const p of matching){
    const x=12+(p.at-all[0].at)/range*576
    const end=12+(p.until-all[0].at)/range*576
    const y=108-(p.level/(kind==='tier'?3:100))*96
    if(segments.at(-1)?.id!==p.session) segments.push({id:p.session,path:[],charging:p.charging})
    segments.at(-1).path.push([x,y],[end,y])
  }
  return {kind,segments,from:new Date(all[0].at*1000),end:new Date(all.at(-1).until*1000)}
})
async function exportCsv(){
  if(!canExport.value) return
  busy.value=true
  status.value=''
  try {
    if(await invoke('export_history_csv',{device:device.value||null,days:days.value})) status.value=t('ui.csv_guardado')
  }catch(error){props.onError(error)}
  finally{busy.value=false}
}
async function recordReplacement(){
  if(!canSplit.value) return
  busy.value=true
  status.value=''
  try {
    await invoke('history_action',{kind:'split',device:device.value})
    status.value=t('ui.cambio_de_pilas_registrado_la_proxima_lectura_iniciara_una_sesion_nueva')
    await load()
  }catch(error){props.onError(error)}
  finally{busy.value=false}
}
function askToClear(){
  if(!canClear.value) return
  confirmation.value={id:device.value||null,name:selectedName.value}
  dialog.value.showModal()
}
function closeConfirmation(){
  dialog.value.close()
}
async function clearHistory(){
  if(!confirmation.value || busy.value) return
  const {id}=confirmation.value
  busy.value=true
  status.value=''
  try {
    await invoke('history_action',{kind:'clear',device:id})
    closeConfirmation()
    await load()
    status.value=id?t('ui.historial_del_dispositivo_borrado'):t('ui.historial_borrado')
  }catch(error){props.onError(error)}
  finally{busy.value=false}
}
</script>
<template>
  <section class="card">
    <div class="section-heading"><div><h2>{{t('ui.sesiones_de_bateria')}}</h2><p>{{t('ui.lecturas_guardadas_en_este_equipo')}}</p></div></div>
    <div class="field-grid">
      <label>{{t('ui.dispositivo')}}<select v-model="device" :disabled="busy"><option value="">{{t('ui.todos_los_dispositivos')}}</option><option v-if="device && !selectedName" :value="device">{{t('ui.dispositivo_sin_historial')}}</option><option v-for="[id,name] in view.devices" :key="id" :value="id">{{name}}</option></select></label>
      <label>{{t('ui.periodo')}}<select v-model.number="days" :disabled="busy"><option v-for="period in periods" :key="period" :value="period">{{period?t('data.days',{days:period}):t('history.all_time')}}</option></select></label>
    </div>
    <p v-if="!enabled" role="status">{{t('ui.el_registro_esta_pausado')}}</p>
    <div class="metrics"><div><strong>{{view.sessions}}</strong><span>{{t('ui.sesiones')}}</span></div><div><strong>{{view.hours.toLocaleString(regionalLocale,{maximumFractionDigits:2})}} h</strong><span>{{t('ui.descarga_observada')}}</span></div></div>
    <div v-if="series" class="chart">
      <svg viewBox="0 0 600 120" role="img" :aria-label="series.kind==='tier'?t('ui.niveles_xinput_por_sesion'):t('ui.porcentaje_de_bateria_por_sesion')">
        <path v-for="y in [12,44,76,108]" :key="y" :d="'M 12 '+y+' H 588'" class="chart-grid"/>
        <polyline v-for="g in series.segments" :key="g.id" :points="g.path.map(p=>p.join(',')).join(' ')" :class="{charging:g.charging}"/>
      </svg>
      <div class="chart-dates"><span>{{series.from.toLocaleDateString(regionalLocale)}}</span><span>{{series.end.toLocaleDateString(regionalLocale)}}</span></div>
      <small v-if="view.total_points>view.points.length">{{t('data.chart_recent',{count:view.points.length})}}</small>
      <small v-if="series.kind==='tier'">{{labels.join(' · ')}}</small>
    </div>
    <p v-else class="muted">{{loading?t('ui.cargando_lecturas'):view.points.length?t('ui.elige_un_dispositivo_para_ver_su_curva'):t('ui.aun_no_hay_lecturas_en_este_periodo')}}</p>
    <div v-if="device" class="summary">
      <strong v-if="view.estimate">{{view.estimate.low_minutes}}–{{view.estimate.high_minutes}} {{t('ui.min_hasta')}} {{localizedTarget(view.estimate.target)}}</strong>
      <strong v-else>{{t('ui.aprendiendo')}}</strong>
      <p>{{view.estimate ? plural('history.comparable',view.estimate.cycles) : t('ui.hacen_falta_ciclos_comparables_con_transiciones_observadas_y_una_lectura_activa')}}</p>
      <p v-if="view.estimate?.evaluated">{{t('ui.evaluacion_temporal')}} {{view.estimate.evaluated}} {{t('ui.ciclos_error_mediano')}} {{view.estimate.median_error_minutes}} {{t('ui.min_cobertura')}} {{view.estimate.interval_coverage}} %</p>
    </div>
    <div class="actions history-actions">
      <button type="button" :disabled="!canExport" @click="exportCsv"><Download :size="15" aria-hidden="true"/> {{t('ui.exportar_csv')}}</button>
      <button type="button" :disabled="!canSplit" @click="recordReplacement"><BatteryMedium :size="15" aria-hidden="true"/> {{t('ui.cambie_las_pilas')}}</button>
      <button type="button" class="danger" :disabled="!canClear" @click="askToClear"><Trash2 :size="15" aria-hidden="true"/> {{device?t('ui.borrar_historial_del_dispositivo'):t('ui.borrar_historial')}}</button>
    </div>
    <div v-if="!loading && !busy" class="history-hints">
      <p v-if="!available">{{t('ui.el_historial_local_no_esta_disponible')}}</p>
      <template v-else>
        <p v-if="!canExport">{{t('ui.exportar_csv_requiere_lecturas_en_el_periodo_seleccionado')}}</p>
        <p v-if="!canSplit">{{enabled?t('ui.selecciona_un_dispositivo_con_lecturas_guardadas_para_registrar_el_cambio_de_pilas'):t('ui.activa_el_registro_de_lecturas_para_registrar_un_cambio_de_pilas')}}</p>
        <p v-if="!canClear">{{device?t('ui.este_dispositivo_no_tiene_historial_que_borrar'):t('ui.no_hay_historial_guardado_para_borrar')}}</p>
      </template>
    </div>
    <p v-if="status" class="history-status" role="status">{{status}}</p>
    <dialog ref="dialog" class="history-confirmation" aria-labelledby="history-clear-title" :aria-describedby="enabled?'history-clear-description history-clear-future':'history-clear-description'"
      @close="confirmation=null" @cancel="busy && $event.preventDefault()">
      <h2 id="history-clear-title">{{confirmation?.id?t('ui.borrar_el_historial_del_dispositivo'):t('ui.borrar_todo_el_historial')}}</h2>
      <p id="history-clear-description" v-if="confirmation?.id">{{t('history.delete_device',{name:confirmation.name})}}</p>
      <p id="history-clear-description" v-else>{{t('ui.se_eliminaran_las_lecturas_y_estimaciones_de_todos_los_dispositivos_tus_dispositivos_s')}}</p>
      <p v-if="enabled" id="history-clear-future">{{t('ui.las_proximas_lecturas_se_seguiran_guardando')}}</p>
      <div class="actions">
        <button type="button" autofocus :disabled="busy" @click="closeConfirmation">{{t('ui.cancelar')}}</button>
        <button type="button" class="confirm-delete" :disabled="busy" @click="clearHistory"><Trash2 :size="15" aria-hidden="true"/> {{busy?t('ui.borrando'):t('ui.borrar_historial')}}</button>
      </div>
    </dialog>
    <details v-if="view.points.length" class="history-details"><summary>{{t('ui.lecturas_recientes')}}</summary>
      <div v-for="(p,i) in view.points.slice(-15).reverse()" :key="i" class="reading-line">
        <span>{{p.name}} <small>{{sources[p.source]||p.source}}</small></span>
        <strong>{{p.kind==='tier'?labels[p.level]:p.level+' %'}}{{p.charging?' · '+t('ui.cargando_2'):''}}</strong>
        <time>{{new Date(p.at*1000).toLocaleString(regionalLocale)}}</time>
      </div>
    </details>
  </section>
</template>

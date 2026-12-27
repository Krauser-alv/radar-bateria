<script setup>
import {readingSource} from './readingSource.js'
import {t,regionalLocale,plural} from './i18n.js'
import {computed,ref} from 'vue'
import {ChevronDown,Laptop} from 'lucide-vue-next'
import DeviceIcon from './DeviceIcon.vue'
import {levelText} from './model.js'

const props=defineProps({
  entry:Object,name:String,internal:Boolean,initiallyOpen:Boolean,options:Object,
})
const emit=defineEmits(['metadata'])
const opened=ref(props.initiallyOpen)
const metadata=computed(()=>props.options ?? props.entry.metadata)
const trends=computed(()=>props.entry.trends)
const status=computed(()=>props.entry.stale?t('ui.lectura_antigua'):
  props.entry.manual?t('ui.lectura_manual'):
  trends.value?.estimated_total_minutes!=null || trends.value?.ordinal_minutes!=null?t('redesign.estimate_ready'):
  trends.value?.valid_sessions?t('ui.analizando'):t('redesign.collecting'))
const chargeLabel=computed(()=>props.entry.charge==='unknown'?t('ui.sin_lectura'):levelText(props.entry.charge))
const ordinalBand=computed(()=>trends.value?.ordinal_band?.map(tier=>levelText({tier}).toLowerCase()).join(t('ui.a')))
const chart=computed(()=>{
  const values=trends.value?.chart
  if(!values || values.length<2) return ''
  const max=Math.max(...values)
  return values.map((value,index)=>[3+194*index/(values.length-1),31-27*value/max].join(',')).join(' ')
})
const dischargeChart=computed(()=>{
  const points=trends.value?.recent_charge
  if(!points || points.length<2)return null
  const start=points[0][0], span=points.at(-1)[0]-start
  if(span<=0)return null
  const ordinate=trends.value.tier?3:100
  const chartPoints=points.map(([at,level])=>[3+194*(at-start)/span,36-32*level/ordinate])
  const path=chartPoints.slice(1).reduce((line,[x,y])=>line+(trends.value.tier?' H'+x+' V'+y:' L'+x+','+y),'M'+chartPoints[0].join(','))
  return {path,first:points[0][1],last:points.at(-1)[1]}
})
const number=computed(()=>new Intl.NumberFormat(regionalLocale.value,{maximumFractionDigits:1}))
const date=computed(()=>new Intl.DateTimeFormat(regionalLocale.value,{dateStyle:'medium'}))
const today=new Date()
const localToday=[today.getFullYear(),String(today.getMonth()+1).padStart(2,'0'),String(today.getDate()).padStart(2,'0')].join('-')
const percent=value=>value==null?t('ui.sin_lectura'):number.value.format(value)+' %'
const energy=value=>value==null?t('ui.sin_lectura'):number.value.format(value)+' mWh'
const day=value=>value?date.value.format(value*1000):t('ui.sin_registro')
function age(value){
  const [year,month,day]=value.split('-').map(Number)
  const months=Math.max(0,(today.getFullYear()-year)*12+today.getMonth()+1-month-Number(today.getDate()<day))
  const years=Math.floor(months/12), remainder=months%12
  if(!months) return t('ui.menos_de_un_mes')
  return [years && plural('health.age_year',years),remainder && plural('health.age_month',remainder)].filter(Boolean).join(' ')
}
function duration(minutes){
  if(minutes==null) return '—'
  if(minutes<1) return '<1 min'
  const hours=Math.floor(minutes/60), rest=minutes%60
  return [hours && hours+' h',rest && rest+' min'].filter(Boolean).join(' ')
}
function update(key,value){
  emit('metadata',{...metadata.value,[key]:value || null,...(key==='cells_changed'?{cells_changed_at:null}:{})})
}
const condition=computed(()=>({good:t('ui.bueno'),moderate:t('ui.desgaste_moderado'),reduced:t('ui.capacidad_reducida')}))
const states=computed(()=>({charging:t('ui.cargando_2'),discharging:t('ui.en_descarga'),full:t('ui.carga_completa'),connected:t('ui.conectada_a_la_corriente')}))
const confidence=computed(()=>({none:t('ui.sin_datos'),collecting:t('ui.analizando'),low:t('ui.baja'),medium:t('ui.media'),high:t('ui.alta')}))
const direction=computed(()=>({stable:t('ui.estable'),down:t('ui.decreciente'),up:t('ui.creciente'),unknown:t('ui.por_determinar')}))
const messages=computed(()=>({
  stale:t('ui.comprueba_la_conexion_la_lectura_esta_desactualizada_o_el_dispositivo_no_esta_disponib'),
  manufacturer:t('ui.la_capacidad_es_inferior_al_80_de_la_de_diseno_consulta_las_recomendaciones_del_fabric'),
  more_data:props.entry.stale?'':t('ui.se_necesitan_mas_sesiones_comparables_para_evaluar_la_autonomia'),
  manual:t('ui.la_lectura_manual_sirve_para_consultar_la_carga_registrada'),
  drain:t('ui.la_ultima_descarga_fue_mas_corta_que_las_recientes_revisa_el_volumen_la_iluminacion_o_'),
  decline:t('ui.la_autonomia_observada_ha_disminuido_respecto_a_los_primeros_registros_comparables_el_'),
  try_cells:t('ui.la_perdida_de_autonomia_es_sostenida_considera_probar_otro_juego_de_pilas_alcalinas'),
  stable:t('ui.la_autonomia_se_ha_mantenido_estable_en_las_sesiones_comparables'),
}))
const powerOptions=computed(()=>({
  unknown:t('ui.desconocido'),integrated:t('ui.bateria_integrada'),alkaline:t('ui.pilas_alcalinas'),
  rechargeable_cells:t('ui.pilas_recargables'),removable:t('ui.bateria_recargable_extraible'),
}))
</script>

<template>
  <details class="card health-card" :open="opened" @toggle="opened=$event.target.open">
    <summary>
      <span class="health-card-title">
        <span class="minor-icon"><Laptop v-if="internal" :size="18" aria-hidden="true"/><DeviceIcon v-else :row="entry" :size="18"/></span>
        <span class="health-identity"><strong>{{name}}</strong><small v-if="!internal">{{[readingSource(entry),chargeLabel].filter(Boolean).join(' · ')}}</small></span>
        <span v-if="!internal" class="health-status">{{status}}</span>
        <ChevronDown class="health-chevron" :size="16" aria-hidden="true"/>
      </span>
      <template v-if="internal">
        <span class="health-metric"><span>{{t('ui.salud_estimada')}}</span><strong>{{percent(entry.health)}}</strong></span>
        <span v-if="entry.health!=null" class="charge-track health-track" :data-condition="entry.condition" aria-hidden="true"><span :style="{width:Math.min(entry.health,100)+'%'}"></span></span>
        <span class="health-caption">{{entry.stale?t('ui.lectura_antigua'):condition[entry.condition] || t('ui.capacidad_sin_verificar')}}</span>
      </template>
      <template v-else>
        <span class="health-metric">
          <span>{{trends.estimated_total_minutes!=null?t('ui.autonomia_total_estimada'):ordinalBand?t('ui.duracion_del_tramo_observado'):t('ui.duracion_del_tramo_de_referencia')}}</span>
          <strong>{{duration(trends.estimated_total_minutes ?? trends.ordinal_minutes ?? trends.observed_segment_minutes)}}</strong>
        </span>
        <span class="health-caption" v-if="trends.estimated_total_minutes!=null">{{t('ui.extrapolacion_de_100_a_0')}}</span>
        <span class="health-caption" v-else-if="ordinalBand">{{t('ui.tramo_de_nivel')}} {{ordinalBand}}</span>
        <span class="health-caption" v-else-if="trends.observed_segment_minutes!=null">{{trends.tier?t('ui.tramo_de_nivel_medio_a_critico'):t('ui.tramo_de_80_a_60')}}</span>
        <span class="health-caption" v-else>{{confidence[trends.confidence]}}</span>
        <progress v-if="trends.rate_min_sessions && trends.estimated_total_minutes==null" class="health-progress" :value="Math.min(trends.valid_sessions,trends.rate_min_sessions)" :max="trends.rate_min_sessions" :aria-label="t('redesign.progress')"/>
        <span class="health-session-line"><small>{{trends.rate_min_sessions && trends.estimated_total_minutes==null?t('redesign.session_progress',{count:number.format(trends.valid_sessions),target:number.format(trends.rate_min_sessions)}):t('redesign.sessions',{count:number.format(trends.valid_sessions)})}}</small><small>{{duration(Math.round(trends.observed_seconds/60))}} · {{t('redesign.observed')}}</small></span>
        <span v-if="trends.change_percent!=null" class="health-caption"
          :data-direction="trends.direction">{{direction[trends.direction]}} · {{trends.change_percent>0?'+':''}}{{number.format(trends.change_percent)}} %</span>
      </template>
    </summary>
    <div v-if="opened" class="health-details">
      <dl v-if="internal" class="health-rows">
        <div><dt>{{t('ui.carga_actual')}}</dt><dd>{{percent(entry.charge)}}</dd></div>
        <div v-if="states[entry.state]"><dt>{{t('ui.estado_de_carga')}}</dt><dd>{{states[entry.state]}}</dd></div>
        <div><dt>{{t('ui.capacidad_de_diseno')}}</dt><dd>{{energy(entry.design_mwh)}}</dd></div>
        <div><dt>{{t('ui.capacidad_maxima_actual')}}</dt><dd>{{energy(entry.full_mwh)}}</dd></div>
        <div v-if="entry.wear!=null"><dt>{{t('ui.desgaste_estimado')}}</dt><dd>{{percent(entry.wear)}}</dd></div>
        <div v-if="entry.cycles!=null"><dt>{{t('ui.ciclos_de_carga')}}</dt><dd>{{number.format(entry.cycles)}}</dd></div>
        <div v-if="entry.runtime_minutes!=null"><dt>{{t('ui.autonomia_al_ritmo_actual')}}</dt><dd>{{duration(entry.runtime_minutes)}}</dd></div>
      </dl>
      <template v-else>
        <figure v-if="dischargeChart" class="health-chart discharge-chart">
          <figcaption>{{t('redesign.recent_discharge')}}</figcaption>
          <svg viewBox="0 0 200 40" preserveAspectRatio="none" role="img" :aria-label="t('redesign.discharge_range',{from:levelText(trends.tier?{tier:dischargeChart.first}:{percent:dischargeChart.first}),to:levelText(trends.tier?{tier:dischargeChart.last}:{percent:dischargeChart.last})})"><path :d="dischargeChart.path"/></svg>
        </figure>
        <p v-else class="health-empty-chart">{{t('redesign.no_chart')}}</p>
        <dl class="health-rows">
          <div><dt>{{entry.manual?t('ui.carga_registrada'):t('ui.carga_actual')}}</dt><dd>{{entry.receiver_waiting?t('discover.receiver'):entry.charge==='unknown'?t('ui.sin_lectura'):levelText(entry.charge)}}{{entry.charging?t('ui.cargando'):''}}</dd></div>
          <div v-if="readingSource(entry)"><dt>{{t('reading.origin')}}</dt><dd>{{readingSource(entry)}}</dd></div>
          <div v-if="trends.estimated_total_minutes!=null && trends.observed_segment_minutes!=null"><dt>{{t('ui.tramo_observado_de_80_a_60')}}</dt><dd>{{duration(trends.observed_segment_minutes)}}</dd></div>
          <div v-if="trends.baseline_minutes!=null"><dt>{{trends.rate_band?t('ui.estimacion_total_inicial'):t('ui.tramo_inicial')}}</dt><dd>{{duration(trends.baseline_minutes)}}</dd></div>
          <div v-if="trends.recent_minutes!=null"><dt>{{trends.rate_band?t('ui.estimacion_total_reciente'):t('ui.tramo_reciente')}}</dt><dd>{{duration(trends.recent_minutes)}}</dd></div>
          <div v-if="trends.rate_per_hour!=null"><dt>{{t('ui.tasa_de_descarga_observada')}}</dt><dd>{{number.format(trends.rate_per_hour)}} {{t('ui.puntos_porcentuales_h')}}</dd></div>
          <div><dt>{{t('ui.descarga_observada_acumulada')}}</dt><dd>{{duration(Math.round(trends.observed_seconds/60))}}</dd></div>
          <div><dt>{{t('ui.sesiones_comparables')}}</dt><dd>{{number.format(trends.valid_sessions)}}</dd></div>
          <div><dt>{{t('ui.confianza')}}</dt><dd>{{confidence[trends.confidence]}}</dd></div>
          <div v-if="trends.last_full"><dt>{{t('ui.ultima_carga_completa_detectada')}}</dt><dd>{{day(trends.last_full)}}</dd></div>
        </dl>
        <figure v-if="chart" class="health-chart">
          <figcaption>{{trends.rate_band?t('ui.tendencia_de_autonomia_total_estimada'):t('ui.tendencia_del_tramo_observado')}}</figcaption>
          <svg viewBox="0 0 200 34" preserveAspectRatio="none" role="img" :aria-label="t('ui.resultados_por_sesion_en_minutos')+trends.chart.join(', ')">
            <polyline :points="chart"/>
          </svg>
        </figure>
        <p v-if="trends.rate_band" class="health-caption">{{t('health.estimate_range',{high:trends.rate_band[0],low:trends.rate_band[1]})}}</p>
        <p v-if="trends.valid_sessions" class="health-caption">{{t('ui.el_acumulado_suma_los_intervalos_aceptados_de_descarga_el_periferico_puede_estar_en_re')}}</p>
      </template>
      <dl v-if="metadata.installed || metadata.cells_changed || metadata.cells_changed_at || trends?.first_seen" class="health-rows">
        <div v-if="metadata.installed"><dt>{{t('ui.antiguedad_desde_la_instalacion')}}</dt><dd>{{age(metadata.installed)}}</dd></div>
        <div v-else-if="trends?.first_seen"><dt>{{t('ui.en_seguimiento_desde_el_primer_registro_conservado')}}</dt><dd>{{day(trends.first_seen)}}</dd></div>
        <div v-if="metadata.cells_changed || metadata.cells_changed_at"><dt>{{t('ui.ultimo_cambio_de_pilas')}}</dt><dd>{{metadata.cells_changed || day(metadata.cells_changed_at)}}</dd></div>
      </dl>
      <div v-if="entry.recommendation || entry.recommendations?.length" class="health-advice">
        <h3>{{t('ui.recomendaciones')}}</h3>
        <p v-for="key in (internal?[entry.recommendation]:entry.recommendations).filter(key=>messages[key])" :key="key">{{messages[key]}}</p>
      </div>
      <details class="advanced health-settings">
        <summary>{{t('ui.datos_de_la_bateria')}} <ChevronDown :size="14" aria-hidden="true"/></summary>
        <label class="field">{{t('ui.tipo_de_alimentacion')}}
          <select :value="metadata.power" @change="update('power',$event.target.value)">
            <option v-for="(title,kind) in powerOptions" :key="kind" :value="kind">{{title}}</option>
          </select>
        </label>
        <label class="field">{{t('ui.fecha_de_compra_de_la_bateria')}}<input type="date" :value="metadata.purchased ?? ''" :max="localToday" min="1970-01-01" @change="update('purchased',$event.target.value)"/></label>
        <label class="field">{{t('ui.fecha_de_instalacion')}}<input type="date" :value="metadata.installed ?? ''" :max="localToday" min="1970-01-01" @change="update('installed',$event.target.value)"/></label>
        <label v-if="!internal" class="field">{{t('ui.fecha_del_ultimo_cambio_de_pilas')}}<input type="date" :value="metadata.cells_changed ?? ''" :max="localToday" min="1970-01-01" @change="update('cells_changed',$event.target.value)"/></label>
      </details>
    </div>
  </details>
</template>

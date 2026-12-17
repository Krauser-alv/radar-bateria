<script setup>
import {computed,ref} from 'vue'
import {ChevronDown,Laptop} from 'lucide-vue-next'
import DeviceIcon from './DeviceIcon.vue'
import {levelText} from './model.js'

const props=defineProps({
  entry:Object,name:String,internal:Boolean,initiallyOpen:Boolean,editable:Boolean,options:Object,
})
const emit=defineEmits(['metadata'])
const opened=ref(props.initiallyOpen)
const metadata=computed(()=>props.options ?? props.entry.metadata)
const trends=computed(()=>props.entry.trends)
const ordinalBand=computed(()=>trends.value?.ordinal_band?.map(tier=>levelText({tier}).toLowerCase()).join(' a '))
const chart=computed(()=>{
  const values=trends.value?.chart
  if(!values || values.length<2) return ''
  const max=Math.max(...values)
  return values.map((value,index)=>[3+194*index/(values.length-1),31-27*value/max].join(',')).join(' ')
})
const number=new Intl.NumberFormat('es-MX',{maximumFractionDigits:1})
const date=new Intl.DateTimeFormat('es-MX',{dateStyle:'medium'})
const today=new Date()
const localToday=[today.getFullYear(),String(today.getMonth()+1).padStart(2,'0'),String(today.getDate()).padStart(2,'0')].join('-')
const percent=value=>value==null?'Sin lectura':number.format(value)+' %'
const energy=value=>value==null?'Sin lectura':number.format(value)+' mWh'
const day=value=>value?date.format(value*1000):'Sin registro'
function age(value){
  const [year,month,day]=value.split('-').map(Number)
  const months=Math.max(0,(today.getFullYear()-year)*12+today.getMonth()+1-month-Number(today.getDate()<day))
  const years=Math.floor(months/12), remainder=months%12
  if(!months) return 'Menos de un mes'
  return [years && (years===1?'1 año':years+' años'),remainder && (remainder===1?'1 mes':remainder+' meses')].filter(Boolean).join(' ')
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
const condition={good:'Bueno',moderate:'Desgaste moderado',reduced:'Capacidad reducida'}
const states={charging:'Cargando',discharging:'En descarga',full:'Carga completa',connected:'Conectada a la corriente'}
const confidence={none:'Sin datos',collecting:'Analizando',low:'Baja',medium:'Media',high:'Alta'}
const direction={stable:'Estable',down:'Decreciente',up:'Creciente',unknown:'Por determinar'}
const messages={
  stale:'Comprueba la conexión. La lectura está desactualizada o el dispositivo no está disponible.',
  manufacturer:'La capacidad es inferior al 80 % de la de diseño. Consulta las recomendaciones del fabricante.',
  more_data:'Se necesitan más sesiones comparables para evaluar la autonomía.',
  manual:'La lectura manual sirve para consultar la carga registrada.',
  drain:'La última descarga fue más corta que las recientes. Revisa el volumen, la iluminación o cambios de uso.',
  decline:'La autonomía observada ha disminuido respecto a los primeros registros comparables. El uso y los ajustes del dispositivo pueden influir.',
  try_cells:'La pérdida de autonomía es sostenida. Considera probar otro juego de pilas alcalinas.',
  stable:'La autonomía se ha mantenido estable en las sesiones comparables.',
}
const powerOptions={
  unknown:'Desconocido',integrated:'Batería integrada',alkaline:'Pilas alcalinas',
  rechargeable_cells:'Pilas recargables',removable:'Batería recargable extraíble',
}
</script>

<template>
  <details class="card health-card" :open="opened" @toggle="opened=$event.target.open">
    <summary>
      <span class="health-card-title">
        <span class="minor-icon"><Laptop v-if="internal" :size="18" aria-hidden="true"/><DeviceIcon v-else :row="entry" :size="18"/></span>
        <strong>{{name}}</strong>
        <ChevronDown class="health-chevron" :size="16" aria-hidden="true"/>
      </span>
      <template v-if="internal">
        <span class="health-metric"><span>Salud estimada</span><strong>{{percent(entry.health)}}</strong></span>
        <span v-if="entry.health!=null" class="charge-track health-track" :data-condition="entry.condition" aria-hidden="true"><span :style="{width:Math.min(entry.health,100)+'%'}"></span></span>
        <span class="health-caption">{{entry.stale?'Lectura antigua':condition[entry.condition] || 'Capacidad sin verificar'}}</span>
      </template>
      <template v-else>
        <span class="health-metric">
          <span>{{trends.estimated_total_minutes!=null?'Autonomía total estimada':ordinalBand?'Duración del tramo observado':'Duración del tramo de referencia'}}</span>
          <strong>{{duration(trends.estimated_total_minutes ?? trends.ordinal_minutes ?? trends.observed_segment_minutes)}}</strong>
        </span>
        <span class="health-caption" v-if="trends.estimated_total_minutes!=null">Extrapolación de 100 % a 0 %</span>
        <span class="health-caption" v-else-if="ordinalBand">Tramo de nivel {{ordinalBand}}</span>
        <span class="health-caption" v-else-if="trends.observed_segment_minutes!=null">{{trends.tier?'Tramo de nivel medio a crítico':'Tramo de 80 % a 60 %'}}</span>
        <span class="health-caption" v-else>{{confidence[trends.confidence]}}</span>
        <span v-if="trends.change_percent!=null" class="health-caption"
          :data-direction="trends.direction">{{direction[trends.direction]}} · {{trends.change_percent>0?'+':''}}{{number.format(trends.change_percent)}} %</span>
      </template>
    </summary>
    <div v-if="opened" class="health-details">
      <dl v-if="internal" class="health-rows">
        <div><dt>Carga actual</dt><dd>{{percent(entry.charge)}}</dd></div>
        <div v-if="states[entry.state]"><dt>Estado de carga</dt><dd>{{states[entry.state]}}</dd></div>
        <div><dt>Capacidad de diseño</dt><dd>{{energy(entry.design_mwh)}}</dd></div>
        <div><dt>Capacidad máxima actual</dt><dd>{{energy(entry.full_mwh)}}</dd></div>
        <div v-if="entry.wear!=null"><dt>Desgaste estimado</dt><dd>{{percent(entry.wear)}}</dd></div>
        <div v-if="entry.cycles!=null"><dt>Ciclos de carga</dt><dd>{{number.format(entry.cycles)}}</dd></div>
        <div v-if="entry.runtime_minutes!=null"><dt>Autonomía al ritmo actual</dt><dd>{{duration(entry.runtime_minutes)}}</dd></div>
      </dl>
      <template v-else>
        <dl class="health-rows">
          <div><dt>{{entry.manual?'Carga registrada':'Carga actual'}}</dt><dd>{{entry.charge==='unknown'?'Sin lectura':levelText(entry.charge)}}{{entry.charging?' · Cargando':''}}</dd></div>
          <div v-if="trends.estimated_total_minutes!=null && trends.observed_segment_minutes!=null"><dt>Tramo observado de 80 % a 60 %</dt><dd>{{duration(trends.observed_segment_minutes)}}</dd></div>
          <div v-if="trends.baseline_minutes!=null"><dt>{{trends.rate_band?'Estimación total inicial':'Tramo inicial'}}</dt><dd>{{duration(trends.baseline_minutes)}}</dd></div>
          <div v-if="trends.recent_minutes!=null"><dt>{{trends.rate_band?'Estimación total reciente':'Tramo reciente'}}</dt><dd>{{duration(trends.recent_minutes)}}</dd></div>
          <div v-if="trends.rate_per_hour!=null"><dt>Tasa de descarga observada</dt><dd>{{number.format(trends.rate_per_hour)}} puntos porcentuales/h</dd></div>
          <div><dt>Descarga observada acumulada</dt><dd>{{duration(Math.round(trends.observed_seconds/60))}}</dd></div>
          <div><dt>Sesiones comparables</dt><dd>{{number.format(trends.valid_sessions)}}</dd></div>
          <div><dt>Confianza</dt><dd>{{confidence[trends.confidence]}}</dd></div>
          <div v-if="trends.last_full"><dt>Última carga completa detectada</dt><dd>{{day(trends.last_full)}}</dd></div>
        </dl>
        <figure v-if="chart" class="health-chart">
          <figcaption>{{trends.rate_band?'Tendencia de autonomía total estimada':'Tendencia del tramo observado'}}</figcaption>
          <svg viewBox="0 0 200 34" preserveAspectRatio="none" role="img" :aria-label="'Resultados por sesión en minutos: '+trends.chart.join(', ')">
            <polyline :points="chart"/>
          </svg>
        </figure>
        <p v-if="trends.rate_band" class="health-caption">Estimación a partir de descensos observados entre {{trends.rate_band[0]}} % y {{trends.rate_band[1]}} %.</p>
        <p v-if="trends.valid_sessions" class="health-caption">El acumulado suma los intervalos aceptados de descarga. El periférico puede estar en reposo mientras sigue informando lecturas.</p>
      </template>
      <dl v-if="metadata.installed || metadata.cells_changed || metadata.cells_changed_at || trends?.first_seen" class="health-rows">
        <div v-if="metadata.installed"><dt>Antigüedad desde la instalación</dt><dd>{{age(metadata.installed)}}</dd></div>
        <div v-else-if="trends?.first_seen"><dt>En seguimiento desde el primer registro conservado</dt><dd>{{day(trends.first_seen)}}</dd></div>
        <div v-if="metadata.cells_changed || metadata.cells_changed_at"><dt>Último cambio de pilas</dt><dd>{{metadata.cells_changed || day(metadata.cells_changed_at)}}</dd></div>
      </dl>
      <div v-if="entry.recommendation || entry.recommendations?.length" class="health-advice">
        <h3>Recomendaciones</h3>
        <p v-for="key in (internal?[entry.recommendation]:entry.recommendations)" :key="key">{{messages[key]}}</p>
      </div>
      <details v-if="editable" class="advanced health-settings">
        <summary>Datos de la batería <ChevronDown :size="14" aria-hidden="true"/></summary>
        <label class="field">Tipo de alimentación
          <select :value="metadata.power" @change="update('power',$event.target.value)">
            <option v-for="(title,kind) in powerOptions" :key="kind" :value="kind">{{title}}</option>
          </select>
        </label>
        <label class="field">Fecha de compra de la batería<input type="date" :value="metadata.purchased ?? ''" :max="localToday" min="1970-01-01" @change="update('purchased',$event.target.value)"/></label>
        <label class="field">Fecha de instalación<input type="date" :value="metadata.installed ?? ''" :max="localToday" min="1970-01-01" @change="update('installed',$event.target.value)"/></label>
        <label v-if="!internal" class="field">Fecha del último cambio de pilas<input type="date" :value="metadata.cells_changed ?? ''" :max="localToday" min="1970-01-01" @change="update('cells_changed',$event.target.value)"/></label>
      </details>
    </div>
  </details>
</template>

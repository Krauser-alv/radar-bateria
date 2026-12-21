<script setup>
import {t} from './i18n.js'
import {onBeforeUnmount,ref} from 'vue'
import {invoke} from '@tauri-apps/api/core'

const props=defineProps({device:Object,native:Boolean,history:Boolean})
const emit=defineEmits(['save','history'])
const running=ref(false), cancelled=ref(false), message=ref(''), reports=ref([]), seconds=ref(30)
const chosen=ref(null), direct=ref(true), known=ref(100), manual=ref('')
let countdown

async function scan(){
  running.value=true;cancelled.value=false;reports.value=[];chosen.value=null;message.value='';seconds.value=30
  const start=Date.now()
  countdown=setInterval(()=>seconds.value=Math.max(0,Math.ceil(30-(Date.now()-start)/1000)),150)
  try {
    const frames=await invoke('capture_hid',{id:props.device.id})
    if(cancelled.value){message.value=t('ui.escaneo_cancelado');return}
    reports.value=frames
    if(!frames.length) message.value=t('ui.no_se_recibieron_informes_comprueba_la_conexion_y_vuelve_a_escanear')
  }catch(e){message.value=String(e?.message||e)}
  finally{clearInterval(countdown);running.value=false}
}
function cancel(){
  if(!running.value) return
  cancelled.value=true
  void invoke('action',{kind:'cancel_capture',value:null}).catch(()=>{})
}
function saveReport(){
  const {report,offset}=chosen.value
  const value=report.bytes[offset]
  const maximum=direct.value?100:Math.max(1,Math.round(value*100/known.value))
  emit('save',{usage_page:report.usage_page,usage:report.usage,report_id:report.report_id,offset,maximum})
}
onBeforeUnmount(()=>{cancel();clearInterval(countdown)})
</script>

<template>
  <section v-if="device.calibration" class="card setup-card">
    <h2>{{t('ui.1_escanear_el_dispositivo')}}</h2>
    <p>{{t('ui.durante_los_30_segundos_de_escaneo_apaga_y_enciende_el_dispositivo_para_que_vuelva_a_e')}}</p>
    <div class="actions">
      <button class="primary" :disabled="running || !native" @click="scan">{{running?t('ui.escaneando'):t('ui.iniciar_escaneo')}}</button>
      <button v-if="running" :disabled="cancelled" @click="cancel">{{t('ui.cancelar')}}</button>
    </div>
    <div v-if="running" class="scan-progress"><progress :value="30-seconds" max="30"/> <span>{{seconds}} s</span></div>
    <p v-if="message" role="status">{{message}}</p>
  </section>
  <section v-if="reports.length" class="card setup-card">
    <h2>{{t('ui.2_elegir_el_valor_de_bateria')}}</h2>
    <p>{{t('ui.selecciona_el_valor_que_corresponde_a_la_bateria_indicada_por_el_dispositivo')}}</p>
    <div v-for="(report,index) in reports" :key="index" class="report-row">
      <small>{{t('ui.canal')}} {{report.usage_page.toString(16)}} {{t('ui.informe')}} {{report.report_id}} · {{report.count}} {{t('ui.veces')}}</small>
      <div class="actions byte-grid">
        <button v-for="(byte,offset) in report.bytes" :key="offset" :disabled="offset===0" :aria-pressed="chosen?.report===report && chosen?.offset===offset" @click="chosen={report,offset}">{{byte}}</button>
      </div>
    </div>
  </section>
  <form v-if="chosen" class="card setup-card" @submit.prevent="saveReport">
    <h2>{{t('ui.3_confirmar')}}</h2>
    <label class="check-line"><input v-model="direct" type="checkbox"/> {{t('ui.el_valor_seleccionado_es_el_porcentaje_de_bateria')}}</label>
    <label v-if="!direct" class="field">{{t('ui.porcentaje_que_muestra_la_app_del_dispositivo')}}<input v-model.number="known" type="number" min="1" max="100" required/></label>
    <button type="submit" class="primary" :disabled="!direct && !chosen.report.bytes[chosen.offset]">{{t('ui.guardar_y_anadir')}}</button>
  </form>
  <section v-else-if="!device.calibration" class="card setup-card">
    <p>{{t('discover.manual_hint')}}</p>
    <div class="actions">
      <button v-if="!device.tracked" type="button" @click="emit('save',null)">{{t('discover.track')}}</button>
      <button v-if="history" type="button" @click="emit('history')">{{t('ui.abrir_historial')}}</button>
    </div>
  </section>
  <details class="card setup-card" v-if="!running">
    <summary>{{t('ui.anadir_una_lectura_manual')}}</summary>
    <form @submit.prevent="emit('save',Number(manual))">
      <label class="field">{{t('ui.nivel_de_bateria')}}<input v-model="manual" type="number" min="0" max="100" required/></label>
      <button type="submit" class="primary">{{t('ui.anadir')}}</button>
    </form>
  </details>
</template>

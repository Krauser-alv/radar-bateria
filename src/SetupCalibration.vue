<script setup>
import {onBeforeUnmount,ref} from 'vue'
import {invoke} from '@tauri-apps/api/core'

const props=defineProps({device:Object,native:Boolean})
const emit=defineEmits(['save'])
const running=ref(false), cancelled=ref(false), message=ref(''), reports=ref([]), seconds=ref(30)
const chosen=ref(null), direct=ref(true), known=ref(100), manual=ref('')
let countdown

async function scan(){
  running.value=true;cancelled.value=false;reports.value=[];chosen.value=null;message.value='';seconds.value=30
  const start=Date.now()
  countdown=setInterval(()=>seconds.value=Math.max(0,Math.ceil(30-(Date.now()-start)/1000)),150)
  try {
    const frames=await invoke('capture_hid',{id:props.device.id})
    if(cancelled.value){message.value='Escaneo cancelado.';return}
    reports.value=frames
    if(!frames.length) message.value='No se recibieron informes. Comprueba la conexión y vuelve a escanear.'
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
  <section class="card setup-card">
    <h2>1. Escanear el dispositivo</h2>
    <p>Durante los 30 segundos de escaneo, apaga y enciende el dispositivo para que vuelva a enviar su batería.</p>
    <div class="actions">
      <button class="primary" :disabled="running || !native" @click="scan">{{running?'Escaneando…':'Iniciar escaneo'}}</button>
      <button v-if="running" :disabled="cancelled" @click="cancel">Cancelar</button>
    </div>
    <div v-if="running" class="scan-progress"><progress :value="30-seconds" max="30"/> <span>{{seconds}} s</span></div>
    <p v-if="message" role="status">{{message}}</p>
  </section>
  <section v-if="reports.length" class="card setup-card">
    <h2>2. Elegir el valor de batería</h2>
    <p>Selecciona el valor que corresponde a la batería indicada por el dispositivo.</p>
    <div v-for="(report,index) in reports" :key="index" class="report-row">
      <small>Canal {{report.usage_page.toString(16)}} · Informe {{report.report_id}} · {{report.count}} veces</small>
      <div class="actions byte-grid">
        <button v-for="(byte,offset) in report.bytes" :key="offset" :disabled="offset===0" :aria-pressed="chosen?.report===report && chosen?.offset===offset" @click="chosen={report,offset}">{{byte}}</button>
      </div>
    </div>
  </section>
  <form v-if="chosen" class="card setup-card" @submit.prevent="saveReport">
    <h2>3. Confirmar</h2>
    <label class="check-line"><input v-model="direct" type="checkbox"/> El valor seleccionado es el porcentaje de batería</label>
    <label v-if="!direct" class="field">Porcentaje que muestra la app del dispositivo<input v-model.number="known" type="number" min="1" max="100" required/></label>
    <button type="submit" class="primary" :disabled="!direct && !chosen.report.bytes[chosen.offset]">Guardar y añadir</button>
  </form>
  <details class="card setup-card" v-if="!running">
    <summary>Añadir una lectura manual</summary>
    <form @submit.prevent="emit('save',Number(manual))">
      <label class="field">Nivel de batería (%)<input v-model="manual" type="number" min="0" max="100" required/></label>
      <button type="submit" class="primary">Añadir</button>
    </form>
  </details>
</template>

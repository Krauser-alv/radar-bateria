<script setup>
import {computed} from 'vue'
import {version} from '../package.json'
import {ChevronDown,Monitor,Move} from 'lucide-vue-next'
import Indicator from './Indicator.vue'
import Segmented from './Segmented.vue'
import SettingRow from './SettingRow.vue'
import SwitchControl from './SwitchControl.vue'
import {appName,clone,labels,levelText,samples,selected} from './model.js'

const props=defineProps({settings:Object,profile:Object,snapshot:Object,selectableDevices:Array,
  ready:Boolean,native:Boolean,searching:Boolean,diagnostic:Boolean,prefs:Function,action:Function})
const emit=defineEmits(['check-device','open-history','notice'])
const linux=computed(()=>props.snapshot.diagnostic?.platform==='linux')
const placementKey=defineModel('placementKey',{type:String,required:true})
const shortcutDraft=defineModel('shortcutDraft',{type:String,required:true})
const name=device=>props.prefs(device.id).alias || device.name
const previewRows=computed(()=>props.snapshot.demo?samples(2):props.snapshot.rows)
const previewOpacity=computed(()=>props.profile.smart && previewRows.value.some(d=>d.low)?100:props.profile.opacity)

const defaultPlace={monitor:'',x:{far:16},y:{near:16}}
const position=computed(()=>props.profile.positions[placementKey.value] ?? props.profile.positions.group ?? defaultPlace)
const corners=[['near','near','Superior izquierda'],['far','near','Superior derecha'],['near','far','Inferior izquierda'],['far','far','Inferior derecha']]
const sizeOptions=[80,100,125,150].map(n=>[n,n+' %'])


function moveWidget(id,on){
  props.profile.detached=selected(props.profile.detached,id,on)
  if(!on && placementKey.value===id) placementKey.value='group'
}
function chooseCorner(x,y){props.profile.positions[placementKey.value]={monitor:position.value.monitor,x:{[x]:16},y:{[y]:16}}}
function setMonitor(monitor){props.profile.positions[placementKey.value]={...clone(position.value),monitor}}
function resetPosition(){delete props.profile.positions[placementKey.value];emit('notice','Posición restablecida.')}
function setNumber(object,key,event,min,max){
  object[key]=Math.min(max,Math.max(min,Math.round(Number(event.target.value)||min)))
  event.target.value=object[key]
}
</script>

<template>
  <header class="view-heading"><h1>Ajustes</h1></header>
  <div class="settings-layout">
    <div class="settings-column">

      <h2 class="group-label">Apariencia</h2>
      <section class="card settings-card">
        <SettingRow title="Tema" hint="Igual que el sistema o un modo fijo.">
          <Segmented v-model="profile.theme.mode" label="Tema" :options="[['system','Sistema'],['light','Claro'],['dark','Oscuro']]"/>
        </SettingRow>
        <SettingRow title="Idioma" hint="Idioma de la interfaz."><span class="locale-value" lang="es">Español</span></SettingRow>
        <SettingRow title="Tamaño de las tarjetas" hint="Tarjetas detalladas o una cuadrícula compacta.">
          <Segmented v-model="settings.compact_cards" label="Tamaño de las tarjetas" :options="[[false,'Detalladas'],[true,'Compactas']]"/>
        </SettingRow>
        <SettingRow title="Orden de los dispositivos" hint="Primero los más urgentes, o arrastra las tarjetas a tu orden.">
          <Segmented v-model="settings.manual_order" label="Orden de los dispositivos" :options="[[false,'Más urgentes'],[true,'Mi orden']]"/>
        </SettingRow>
        <SettingRow title="Reducir animaciones" hint="Desactiva las transiciones y el resaltado al pasar el ratón.">
          <SwitchControl v-model="settings.reduce_motion" label="Reducir animaciones"/>
        </SettingRow>
      </section>

      <template v-if="!linux">
      <h2 class="group-label">Indicador flotante</h2>
      <section class="card settings-card indicator-section">
        <div class="section-heading settings-row">
          <span class="minor-icon"><Monitor :size="18"/></span>
          <div class="settings-label"><strong>Mostrar dispositivos conectados</strong><small>{{snapshot.demo?'Datos de ejemplo':'Usa el modo sin bordes al jugar. ≈ indica un nivel estimado.'}}</small></div>
          <SwitchControl v-model="settings.enabled" label="Mostrar dispositivos conectados"/>
        </div>
        <div class="settings-row quick-actions">
          <button @click="action('demo',snapshot.demo?'0':'2')">{{snapshot.demo?'Cerrar prueba':'Probar indicador'}}</button>
          <button @click="action(snapshot.editing?'stop_edit':'edit')"><Move :size="15"/> {{snapshot.editing?'Terminar edición':'Mover'}}</button>
        </div>
        <SettingRow title="Estilo">
          <Segmented v-model="profile.style" label="Estilo del indicador" :options="[[0,'Compacto'],[1,'Detallado'],[2,'Minimalista']]"/>
        </SettingRow>
        <SettingRow title="Orientación">
          <Segmented v-model="profile.horizontal" label="Orientación" :options="[[false,'Vertical'],[true,'Horizontal']]"/>
        </SettingRow>
        <SettingRow title="Tamaño">
          <Segmented v-model="profile.size" label="Tamaño" :options="sizeOptions"/>
        </SettingRow>
        <SettingRow title="Solo mandos"><SwitchControl v-model="profile.controllers" label="Solo mandos"/></SettingRow>
        <SettingRow title="Opacidad">
          <span class="stepper"><input aria-label="Opacidad" type="number" min="10" max="100" :value="profile.opacity" @change="setNumber(profile,'opacity',$event,10,100)"/> %</span>
        </SettingRow>
        <SettingRow title="Opacidad inteligente" hint="Sube la opacidad al 100 % cuando la batería esté baja.">
          <SwitchControl v-model="profile.smart" label="Opacidad inteligente"/>
        </SettingRow>
        <SettingRow title="Modo de juego automático" hint="Muestra el indicador cuando la ventana activa ocupa toda la pantalla.">
          <SwitchControl v-model="settings.overlay_game" label="Modo de juego automático"/>
        </SettingRow>
        <SettingRow :title="'Mostrar u ocultar con '+(settings.shortcut || 'el atajo configurado')">
          <SwitchControl v-model="settings.shortcut_enabled" label="Activar el atajo del indicador"/>
        </SettingRow>
        <div class="settings-row overlay-choices">
          <strong>Dispositivos del indicador</strong>
          <small>Tu selección se conserva al desconectar un dispositivo.</small>
          <small v-if="settings.enabled && settings.overlay_game && !snapshot.fullscreen">El modo de juego oculta el indicador hasta que una ventana ocupe la pantalla.</small>
          <p v-if="!selectableDevices.length">No hay dispositivos añadidos y conectados.</p>
          <div v-else class="device-choices">
            <label v-for="device in selectableDevices" :key="device.id">
              <input type="checkbox" :checked="!profile.excluded.includes(device.id)" @change="profile.excluded=selected(profile.excluded,device.id,!$event.target.checked)"/>
              {{name(device)}}
              <small v-if="!snapshot.overlay_readable.includes(device.id)">{{levelText(device.level)}}</small>
              <small v-else-if="profile.controllers && device.category!=='controller'">Filtrado por Solo mandos</small>
            </label>
          </div>
        </div>
        <details class="settings-details">
          <summary>Posición y visibilidad <ChevronDown :size="14"/></summary>
          <div class="settings-detail-body">
            <label class="field">Atajo del indicador<span class="inline"><input v-model.trim="shortcutDraft" maxlength="40" placeholder="Ctrl+Alt+B" @keyup.enter="settings.shortcut=shortcutDraft"/><button @click="settings.shortcut=shortcutDraft">Aplicar</button></span></label>
            <div class="field-grid">
              <label>Elemento<select v-model="placementKey"><option value="group">Grupo</option><option v-for="id in profile.detached" :key="id" :value="id">{{prefs(id).alias || snapshot.devices.find(d=>d.id===id)?.name || id}}</option></select></label>
              <label>Pantalla<select :value="position.monitor" @change="setMonitor($event.target.value)">
                <option value="">Pantalla principal</option>
                <option v-if="position.monitor && !snapshot.screens.some(s=>s.id===position.monitor)" :value="position.monitor">Pantalla guardada · desconectada</option>
                <option v-for="screen in snapshot.screens" :key="screen.id" :value="screen.id">{{screen.name}}</option>
              </select></label>
            </div>
            <div class="actions">
              <button v-for="[x,y,title] in corners" :key="title" :aria-pressed="x in position.x && y in position.y" @click="chooseCorner(x,y)">{{title}}</button>
              <button @click="resetPosition">Restablecer posición</button>
            </div>
            <div v-for="device in selectableDevices" :key="device.id" class="widget-row">
              <span>{{name(device)}}</span><button @click="moveWidget(device.id,!profile.detached.includes(device.id))">{{profile.detached.includes(device.id)?'Agrupar':'Separar widget'}}</button>
            </div>
            <div class="preview" v-if="previewRows.length"><Indicator :rows="previewRows" :profile="profile" :opacity="previewOpacity"/></div>
          </div>
        </details>
      </section>
      </template>

    </div>
    <div class="settings-column">
      <h2 class="group-label">Notificaciones</h2>
      <section class="card settings-card">
        <SettingRow title="Avisos de batería baja" hint="Avisa cuando un dispositivo baja del umbral.">
          <SwitchControl v-model="profile.alerts" label="Avisos de batería baja"/>
        </SettingRow>
        <SettingRow title="Umbral de aviso" hint="Avisa a este nivel o por debajo." :disabled="!profile.alerts">
          <span class="stepper"><input aria-label="Umbral de aviso" type="number" min="0" max="100" :disabled="!profile.alerts" :value="profile.threshold" @change="setNumber(profile,'threshold',$event,0,100)"/> %</span>
        </SettingRow>
        <SettingRow title="Prueba de batería baja">
          <button :disabled="!ready" @click="action('preview_low_battery')">Probar notificación</button>
        </SettingRow>
        <SettingRow title="Aviso de carga" hint="Avisa cuando un dispositivo empieza a cargar."><SwitchControl v-model="settings.notify_charging" label="Aviso de carga"/></SettingRow>
        <SettingRow title="Aviso de carga completa" hint="Avisa cuando un dispositivo termina de cargar."><SwitchControl v-model="settings.notify_charged" label="Aviso de carga completa"/></SettingRow>
        <SettingRow title="Aviso de lectura antigua" hint="Avisa si se pasa mucho tiempo sin una lectura. Usa el historial local." :disabled="!settings.history">
          <SwitchControl v-model="settings.notify_stale" label="Aviso de lectura antigua" :disabled="!settings.history"/>
        </SettingRow>
        <SettingRow title="Avisar después de" :disabled="!settings.history || !settings.notify_stale">
          <span class="stepper"><input aria-label="Días hasta el aviso" type="number" min="1" max="14" :disabled="!settings.history || !settings.notify_stale" :value="settings.stale_days" @change="setNumber(settings,'stale_days',$event,1,14)"/> días</span>
        </SettingRow>
        <div v-if="snapshot.notices.length" class="settings-row recent-notices">
          <div><strong>Avisos recientes</strong><small v-for="(item,i) in snapshot.notices.slice(-3).reverse()" :key="i">{{item}}</small></div>
        </div>
      </section>

      <h2 class="group-label">Inicio</h2>
      <section class="card settings-card">
        <SettingRow v-if="!linux" title="Abrir al iniciar sesión" hint="Abre la aplicación al iniciar Windows."><SwitchControl v-model="settings.startup" label="Abrir al iniciar sesión"/></SettingRow>
        <SettingRow v-if="!linux" title="Iniciar minimizado" hint="Empieza en la bandeja, sin ventana." :disabled="!settings.startup"><SwitchControl v-model="settings.startup_minimized" label="Iniciar minimizado" :disabled="!settings.startup"/></SettingRow>
        <SettingRow title="Seguir al cerrar la ventana" :hint="linux?'Mantiene las lecturas activas en segundo plano.':'Mantiene el indicador y las lecturas activos en segundo plano.'"><SwitchControl v-model="settings.tray_close" label="Seguir al cerrar la ventana"/></SettingRow>
      </section>

      <h2 class="group-label">Vigilancia de dispositivos</h2>
      <section class="card settings-card">
        <SettingRow title="Intervalo de actualización" hint="Frecuencia de lectura para Bluetooth, USB y otros periféricos.">
          <span class="stepper"><input aria-label="Intervalo de actualización de dispositivos" type="number" min="10" max="60" :value="settings.poll_devices_secs" @change="setNumber(settings,'poll_devices_secs',$event,10,60)"/> s</span>
        </SettingRow>
        <SettingRow title="Lecturas Bluetooth"><SwitchControl v-model="settings.bluetooth" label="Lecturas Bluetooth"/></SettingRow>
        <SettingRow v-if="native" title="Batería interna en Dispositivos" hint="La batería del equipo siempre está disponible en Salud de batería.">
          <SwitchControl :model-value="settings.show_internal_batteries ?? snapshot.internal_devices_shown ?? false"
            label="Batería interna en Dispositivos" @update:model-value="settings.show_internal_batteries=$event"/>
        </SettingRow>
      </section>

      <template v-if="!linux">
      <h2 class="group-label">Vigilancia de XInput</h2>
      <section class="card settings-card">
        <SettingRow title="Intervalo de XInput" hint="Frecuencia de lectura para mandos Xbox compatibles con XInput.">
          <span class="stepper"><input aria-label="Intervalo de XInput" type="number" min="2" max="60" :value="settings.poll_secs" @change="setNumber(settings,'poll_secs',$event,2,60)"/> s</span>
        </SettingRow>
        <SettingRow title="Umbral de batería baja" hint="XInput informa por niveles de carga.">
          <select v-model.number="profile.tier_threshold" aria-label="Umbral de batería baja de XInput"><option v-for="(title,i) in labels" :key="title" :value="i">{{title}}</option></select>
        </SettingRow>
      </section>

      </template>
      <h2 class="group-label">Ayuda</h2>
      <section class="card settings-card">
        <SettingRow title="Buscar problemas" hint="Repite la detección y comprueba las lecturas de tus dispositivos.">
          <button :disabled="searching" @click="$emit('check-device')">{{searching?'Comprobando…':'Comprobar'}}</button>
        </SettingRow>
        <div v-if="diagnostic" class="settings-row recent-notices">
          <div><strong>{{selectableDevices.length}} dispositivos disponibles para el indicador</strong><small>{{snapshot.diagnostic?.sqlite?'Historial local disponible':'Historial local no disponible'}}</small><small class="path">{{snapshot.diagnostic?.data_path}}</small></div>
        </div>
        <details class="settings-details">
          <summary>Historial <ChevronDown :size="14"/></summary>
          <div class="settings-detail-body">
            <label class="check-line"><input type="checkbox" v-model="settings.history"/> Guardar lecturas de batería</label>
            <label class="field">Retención (días)<input type="number" min="7" max="365" :value="settings.retention" @change="setNumber(settings,'retention',$event,7,365)"/></label>
            <button @click="$emit('open-history')">Abrir historial</button>
          </div>
        </details>
      </section>

    </div>
  </div>
  <footer class="settings-footer">
    <div>
      <h2>Acerca de</h2>
      <p>{{appName}} · Versión {{snapshot.diagnostic?.version || version}}</p>
    </div>
    <button v-if="native" @click="action('quit')">Salir de {{appName}}</button>
  </footer>
</template>

<script setup>
import {t,systemLanguage} from './i18n.js'
import {computed,ref} from 'vue'
import {invoke} from '@tauri-apps/api/core'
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
const caps=computed(()=>props.snapshot.hud_capabilities ?? {floating:!linux.value,transparency:!linux.value,click_through:!linux.value,positioning:!linux.value,multi_monitor:!linux.value,global_shortcut:!linux.value,fullscreen_detection:!linux.value,drag:!linux.value,compact:linux.value})
const placementKey=defineModel('placementKey',{type:String,required:true})
const shortcutDraft=defineModel('shortcutDraft',{type:String,required:true})
const name=device=>props.prefs(device.id).alias || device.name
const previewRows=computed(()=>props.snapshot.demo?samples(2):props.snapshot.rows)
const previewOpacity=computed(()=>props.profile.smart && previewRows.value.some(d=>d.low)?100:props.profile.opacity)

const defaultPlace={monitor:'',x:{far:16},y:{near:16}}
const position=computed(()=>props.profile.positions[placementKey.value] ?? props.profile.positions.group ?? defaultPlace)
const corners=computed(()=>[['near','near',t('ui.superior_izquierda')],['far','near',t('ui.superior_derecha')],['near','far',t('ui.inferior_izquierda')],['far','far',t('ui.inferior_derecha')]])
const sizeOptions=[80,100,125,150].map(n=>[n,n+' %'])
const backupBusy=ref(false),backupDialog=ref(null),backupStatus=ref('')
async function manageBackup(restore){
  backupBusy.value=true
  backupStatus.value=''
  try { if(await invoke('history_backup',{restore})) backupStatus.value=t(restore?'history.restored':'history.backup_saved') }
  catch(error){backupStatus.value=String(error)}
  finally{backupBusy.value=false}
}


function moveWidget(id,on){
  props.profile.detached=selected(props.profile.detached,id,on)
  if(!on && placementKey.value===id) placementKey.value='group'
}
function chooseCorner(x,y){props.profile.positions[placementKey.value]={monitor:position.value.monitor,x:{[x]:16},y:{[y]:16}}}
function setMonitor(monitor){props.profile.positions[placementKey.value]={...clone(position.value),monitor}}
function resetPosition(){delete props.profile.positions[placementKey.value];emit('notice',t('ui.posicion_restablecida'))}
function setNumber(object,key,event,min,max){
  object[key]=Math.min(max,Math.max(min,Math.round(Number(event.target.value)||min)))
  event.target.value=object[key]
}
</script>

<template>
  <header class="view-heading"><h1>{{t('ui.ajustes')}}</h1></header>
  <div class="settings-layout">
    <div class="settings-column">

      <h2 class="group-label">{{t('ui.apariencia')}}</h2>
      <section class="card settings-card">
        <SettingRow :title="t('ui.tema')" :hint="t('ui.igual_que_el_sistema_o_un_modo_fijo')">
          <Segmented v-model="profile.theme.mode" :label="t('ui.tema')" :options="[['system',t('ui.sistema')],['light',t('ui.claro')],['dark',t('ui.oscuro')]]"/>
        </SettingRow>
        <SettingRow :title="t('ui.idioma')" :hint="t('ui.idioma_de_la_interfaz')"><select v-model="settings.language" :aria-label="t('ui.idioma')" class="locale-select"><option value="system">{{t('language.system',{language:t(systemLanguage==='en'?'language.english':'language.spanish')})}}</option><option value="es" lang="es">Español</option><option value="en" lang="en">English</option></select></SettingRow>
        <SettingRow :title="t('ui.tamano_de_las_tarjetas')" :hint="t('ui.tarjetas_detalladas_o_una_cuadricula_compacta')">
          <Segmented v-model="settings.compact_cards" :label="t('ui.tamano_de_las_tarjetas')" :options="[[false,t('ui.detalladas')],[true,t('ui.compactas')]]"/>
        </SettingRow>
        <SettingRow :title="t('ui.orden_de_los_dispositivos')" :hint="t('ui.primero_los_mas_urgentes_o_arrastra_las_tarjetas_a_tu_orden')">
          <Segmented v-model="settings.manual_order" :label="t('ui.orden_de_los_dispositivos')" :options="[[false,t('ui.mas_urgentes')],[true,t('ui.mi_orden')]]"/>
        </SettingRow>
        <SettingRow :title="t('ui.reducir_animaciones')" :hint="t('ui.desactiva_las_transiciones_y_el_resaltado_al_pasar_el_raton')">
          <SwitchControl v-model="settings.reduce_motion" :label="t('ui.reducir_animaciones')"/>
        </SettingRow>
      </section>

      <h2 class="group-label">{{t('ui.indicador_flotante')}}</h2>
      <template v-if="caps.floating">
      <section class="card settings-card indicator-section">
        <p v-if="linux" class="platform-note">{{caps.session === 'x11' ? 'X11' : 'Wayland'}} · {{t('hud.linux_no_shortcut')}}</p>
        <p v-if="linux && !caps.transparency" class="platform-note">{{t('hud.transparency_unavailable')}}</p>
        <p v-if="linux && !caps.click_through" class="platform-note">{{t('hud.click_through_unavailable')}}</p>
        <div class="section-heading settings-row">
          <span class="minor-icon"><Monitor :size="18"/></span>
          <div class="settings-label"><strong>{{t('ui.mostrar_dispositivos_conectados')}}</strong><small>{{snapshot.demo?t('ui.datos_de_ejemplo'):t('ui.usa_el_modo_sin_bordes_al_jugar_indica_un_nivel_estimado')}}</small></div>
          <SwitchControl v-model="settings.enabled" :label="t('ui.mostrar_dispositivos_conectados')"/>
        </div>
        <div class="settings-row quick-actions">
          <button @click="action('demo',snapshot.demo?'0':'2')">{{snapshot.demo?t('ui.cerrar_prueba'):t('ui.probar_indicador')}}</button>
          <button v-if="caps.drag" @click="action(snapshot.editing?'stop_edit':'edit')"><Move :size="15"/> {{snapshot.editing?t('ui.terminar_edicion'):t('ui.mover')}}</button>
        </div>
        <SettingRow :title="t('ui.estilo')">
          <Segmented v-model="profile.style" :label="t('ui.estilo_del_indicador')" :options="[[0,t('ui.compacto')],[1,t('ui.detallado')],[2,t('ui.minimalista')]]"/>
        </SettingRow>
        <SettingRow :title="t('ui.orientacion')">
          <Segmented v-model="profile.horizontal" :label="t('ui.orientacion')" :options="[[false,t('ui.vertical')],[true,t('ui.horizontal')]]"/>
        </SettingRow>
        <SettingRow :title="t('ui.tamano')">
          <Segmented v-model="profile.size" :label="t('ui.tamano')" :options="sizeOptions"/>
        </SettingRow>
        <SettingRow :title="t('ui.solo_mandos')"><SwitchControl v-model="profile.controllers" :label="t('ui.solo_mandos')"/></SettingRow>
        <SettingRow :title="t('ui.opacidad')" :disabled="!caps.transparency">
          <span class="stepper"><input :aria-label="t('ui.opacidad')" type="number" min="10" max="100" :disabled="!caps.transparency" :value="profile.opacity" @change="setNumber(profile,'opacity',$event,10,100)"/> %</span>
        </SettingRow>
        <SettingRow :title="t('ui.opacidad_inteligente')" :hint="t('ui.sube_la_opacidad_al_100_cuando_la_bateria_este_baja')" :disabled="!caps.transparency">
          <SwitchControl v-model="profile.smart" :disabled="!caps.transparency" :label="t('ui.opacidad_inteligente')"/>
        </SettingRow>
        <SettingRow v-if="caps.fullscreen_detection" :title="t('ui.modo_de_juego_automatico')" :hint="t('ui.muestra_el_indicador_cuando_la_ventana_activa_ocupa_toda_la_pantalla')">
          <SwitchControl v-model="settings.overlay_game" :label="t('ui.modo_de_juego_automatico')"/>
        </SettingRow>
        <SettingRow v-if="caps.global_shortcut" :title="t('ui.mostrar_u_ocultar_con')+(settings.shortcut || t('ui.el_atajo_configurado'))">
          <SwitchControl v-model="settings.shortcut_enabled" :label="t('ui.activar_el_atajo_del_indicador')"/>
        </SettingRow>
        <div class="settings-row overlay-choices">
          <strong>{{t('ui.dispositivos_del_indicador')}}</strong>
          <small>{{t('ui.tu_seleccion_se_conserva_al_desconectar_un_dispositivo')}}</small>
          <small v-if="caps.fullscreen_detection && settings.enabled && settings.overlay_game && !snapshot.fullscreen">{{t('ui.el_modo_de_juego_oculta_el_indicador_hasta_que_una_ventana_ocupe_la_pantalla')}}</small>
          <p v-if="!selectableDevices.length">{{t('ui.no_hay_dispositivos_anadidos_y_conectados')}}</p>
          <div v-else class="device-choices">
            <label v-for="device in selectableDevices" :key="device.id">
              <input type="checkbox" :checked="!profile.excluded.includes(device.id)" @change="profile.excluded=selected(profile.excluded,device.id,!$event.target.checked)"/>
              {{name(device)}}
              <small v-if="!snapshot.overlay_readable.includes(device.id)">{{levelText(device.level)}}</small>
              <small v-else-if="profile.controllers && device.category!=='controller'">{{t('ui.filtrado_por_solo_mandos')}}</small>
            </label>
          </div>
        </div>
        <details v-if="caps.positioning" class="settings-details">
          <summary>{{t('ui.posicion_y_visibilidad')}} <ChevronDown :size="14"/></summary>
          <div class="settings-detail-body">
            <label v-if="caps.global_shortcut" class="field">{{t('ui.atajo_del_indicador')}}<span class="inline"><input v-model.trim="shortcutDraft" maxlength="40" placeholder="Ctrl+Alt+B" @keyup.enter="settings.shortcut=shortcutDraft"/><button @click="settings.shortcut=shortcutDraft">{{t('ui.aplicar')}}</button></span></label>
            <div class="field-grid">
              <label>{{t('ui.elemento')}}<select v-model="placementKey"><option value="group">{{t('ui.grupo')}}</option><option v-for="id in profile.detached" :key="id" :value="id">{{prefs(id).alias || snapshot.devices.find(d=>d.id===id)?.name || id}}</option></select></label>
              <label>{{t('ui.pantalla')}}<select :value="position.monitor" @change="setMonitor($event.target.value)">
                <option value="">{{t('ui.pantalla_principal')}}</option>
                <option v-if="position.monitor && !snapshot.screens.some(s=>s.id===position.monitor)" :value="position.monitor">{{t('ui.pantalla_guardada_desconectada')}}</option>
                <option v-for="screen in snapshot.screens" :key="screen.id" :value="screen.id">{{screen.name}}</option>
              </select></label>
            </div>
            <div class="actions">
              <button v-for="[x,y,title] in corners" :key="title" :aria-pressed="x in position.x && y in position.y" @click="chooseCorner(x,y)">{{title}}</button>
              <button @click="resetPosition">{{t('ui.restablecer_posicion')}}</button>
            </div>
            <div v-for="device in selectableDevices" :key="device.id" class="widget-row">
              <span>{{name(device)}}</span><button @click="moveWidget(device.id,!profile.detached.includes(device.id))">{{profile.detached.includes(device.id)?t('ui.agrupar'):t('ui.separar_widget')}}</button>
            </div>
            <div class="preview" v-if="previewRows.length"><Indicator :rows="previewRows" :profile="profile" :opacity="previewOpacity"/></div>
          </div>
        </details>
      </section>
      </template>
      <section v-else class="card settings-card indicator-section">
        <SettingRow :title="t('hud.linux_limited')" :hint="t('hud.compact_explanation')">
          <button :disabled="!ready" @click="action('compact_indicator')">{{t(snapshot.compact_open?'hud.close_compact':'hud.compact')}}</button>
        </SettingRow>
      </section>

    </div>
    <div class="settings-column">
      <h2 class="group-label">{{t('ui.notificaciones')}}</h2>
      <section class="card settings-card">
        <SettingRow :title="t('ui.avisos_de_bateria_baja')" :hint="t('ui.avisa_cuando_un_dispositivo_baja_del_umbral')">
          <SwitchControl v-model="profile.alerts" :label="t('ui.avisos_de_bateria_baja')"/>
        </SettingRow>
        <SettingRow :title="t('ui.umbral_de_aviso')" :hint="t('ui.avisa_a_este_nivel_o_por_debajo')" :disabled="!profile.alerts">
          <span class="stepper"><input :aria-label="t('ui.umbral_de_aviso')" type="number" min="0" max="100" :disabled="!profile.alerts" :value="profile.threshold" @change="setNumber(profile,'threshold',$event,0,100)"/> %</span>
        </SettingRow>
        <SettingRow :title="t('ui.prueba_de_bateria_baja')">
          <button :disabled="!ready" @click="action('preview_low_battery')">{{t('ui.probar_notificacion')}}</button>
        </SettingRow>
        <SettingRow :title="t('ui.aviso_de_carga')" :hint="t('ui.avisa_cuando_un_dispositivo_empieza_a_cargar')"><SwitchControl v-model="settings.notify_charging" :label="t('ui.aviso_de_carga')"/></SettingRow>
        <SettingRow :title="t('ui.aviso_de_carga_completa')" :hint="t('ui.avisa_cuando_un_dispositivo_termina_de_cargar')"><SwitchControl v-model="settings.notify_charged" :label="t('ui.aviso_de_carga_completa')"/></SettingRow>
        <SettingRow :title="t('ui.aviso_de_lectura_antigua')" :hint="t('ui.avisa_si_se_pasa_mucho_tiempo_sin_una_lectura_usa_el_historial_local')" :disabled="!settings.history">
          <SwitchControl v-model="settings.notify_stale" :label="t('ui.aviso_de_lectura_antigua')" :disabled="!settings.history"/>
        </SettingRow>
        <SettingRow :title="t('ui.avisar_despues_de')" :disabled="!settings.history || !settings.notify_stale">
          <span class="stepper"><input :aria-label="t('ui.dias_hasta_el_aviso')" type="number" min="1" max="14" :disabled="!settings.history || !settings.notify_stale" :value="settings.stale_days" @change="setNumber(settings,'stale_days',$event,1,14)"/> {{t('ui.dias')}}</span>
        </SettingRow>
        <div v-if="snapshot.notices.length" class="settings-row recent-notices">
          <div><strong>{{t('ui.avisos_recientes')}}</strong><small v-for="(item,i) in snapshot.notices.slice(-3).reverse()" :key="i">{{item}}</small></div>
        </div>
      </section>

      <h2 class="group-label">{{t('ui.inicio')}}</h2>
      <section class="card settings-card">
        <SettingRow v-if="!linux" :title="t('ui.abrir_al_iniciar_sesion')" :hint="t('ui.abre_la_aplicacion_al_iniciar_windows')"><SwitchControl v-model="settings.startup" :label="t('ui.abrir_al_iniciar_sesion')"/></SettingRow>
        <SettingRow v-if="!linux" :title="t('ui.iniciar_minimizado')" :hint="t('ui.empieza_en_la_bandeja_sin_ventana')" :disabled="!settings.startup"><SwitchControl v-model="settings.startup_minimized" :label="t('ui.iniciar_minimizado')" :disabled="!settings.startup"/></SettingRow>
        <SettingRow :title="t('ui.seguir_al_cerrar_la_ventana')" :hint="linux?t('ui.mantiene_las_lecturas_activas_en_segundo_plano'):t('ui.mantiene_el_indicador_y_las_lecturas_activos_en_segundo_plano')"><SwitchControl v-model="settings.tray_close" :label="t('ui.seguir_al_cerrar_la_ventana')"/></SettingRow>
      </section>

      <h2 class="group-label">{{t('ui.vigilancia_de_dispositivos')}}</h2>
      <section class="card settings-card">
        <SettingRow :title="t('ui.intervalo_de_actualizacion')" :hint="t('ui.frecuencia_de_lectura_para_bluetooth_usb_y_otros_perifericos')">
          <span class="stepper"><input :aria-label="t('ui.intervalo_de_actualizacion_de_dispositivos')" type="number" min="10" max="60" :value="settings.poll_devices_secs" @change="setNumber(settings,'poll_devices_secs',$event,10,60)"/> s</span>
        </SettingRow>
        <SettingRow :title="t('ui.lecturas_bluetooth')"><SwitchControl v-model="settings.bluetooth" :label="t('ui.lecturas_bluetooth')"/></SettingRow>
        <SettingRow v-if="native" :title="t('ui.bateria_interna_en_dispositivos')" :hint="t('ui.la_bateria_del_equipo_siempre_esta_disponible_en_salud_de_bateria')">
          <SwitchControl :model-value="settings.show_internal_batteries ?? snapshot.internal_devices_shown ?? false"
            :label="t('ui.bateria_interna_en_dispositivos')" @update:model-value="settings.show_internal_batteries=$event"/>
        </SettingRow>
      </section>

      <template v-if="!linux">
      <h2 class="group-label">{{t('ui.vigilancia_de_xinput')}}</h2>
      <section class="card settings-card">
        <SettingRow :title="t('ui.intervalo_de_xinput')" :hint="t('ui.frecuencia_de_lectura_para_mandos_xbox_compatibles_con_xinput')">
          <span class="stepper"><input :aria-label="t('ui.intervalo_de_xinput')" type="number" min="2" max="60" :value="settings.poll_secs" @change="setNumber(settings,'poll_secs',$event,2,60)"/> s</span>
        </SettingRow>
        <SettingRow :title="t('ui.umbral_de_bateria_baja')" :hint="t('ui.xinput_informa_por_niveles_de_carga')">
          <select v-model.number="profile.tier_threshold" :aria-label="t('ui.umbral_de_bateria_baja_de_xinput')"><option v-for="(title,i) in labels" :key="title" :value="i">{{title}}</option></select>
        </SettingRow>
      </section>

      </template>
      <h2 class="group-label">{{t('ui.ayuda')}}</h2>
      <section class="card settings-card">
        <SettingRow v-if="native" :title="t('updates.auto')" :hint="t('updates.auto_hint')"><SwitchControl v-model="settings.check_updates" :label="t('updates.auto')"/></SettingRow>
        <SettingRow v-if="native" :title="t('updates.check')">
          <button :disabled="snapshot.updates?.checking" @click="action('check_updates')">{{t(snapshot.updates?.checking?'ui.comprobando':'updates.check')}}</button>
        </SettingRow>
        <div v-if="snapshot.updates?.available || snapshot.updates?.checked || snapshot.updates?.failed" class="settings-row">
          <span role="status">{{snapshot.updates?.available?t('updates.available',{version:snapshot.updates.available}):snapshot.updates?.failed?t('updates.failed'):t('updates.current')}}</span>
          <button v-if="snapshot.updates?.available" @click="action('open_releases')">{{t('updates.releases')}}</button>
        </div>
        <SettingRow :title="t('ui.buscar_problemas')" :hint="t('ui.repite_la_deteccion_y_comprueba_las_lecturas_de_tus_dispositivos')">
          <button :disabled="searching" @click="$emit('check-device')">{{searching?t('ui.comprobando'):t('ui.comprobar')}}</button>
        </SettingRow>
        <div v-if="diagnostic" class="settings-row recent-notices">
          <div><strong>{{selectableDevices.length}} {{t('ui.dispositivos_disponibles_para_el_indicador')}}</strong><small>{{snapshot.diagnostic?.sqlite?t('ui.historial_local_disponible'):t('ui.historial_local_no_disponible')}}</small><small class="path">{{snapshot.diagnostic?.data_path}}</small></div>
        </div>
        <details class="settings-details">
          <summary>{{t('ui.historial')}} <ChevronDown :size="14"/></summary>
          <div class="settings-detail-body">
            <label class="check-line"><input type="checkbox" v-model="settings.history"/> {{t('ui.guardar_lecturas_de_bateria')}}</label>
            <label class="check-line"><input type="checkbox" :checked="settings.retention===0" @change="settings.retention=$event.target.checked?0:90"/> {{t('history.keep_forever')}}</label>
            <label v-if="settings.retention!==0" class="field">{{t('ui.retencion_dias')}}<input type="number" min="7" max="365" :value="settings.retention" @change="setNumber(settings,'retention',$event,7,365)"/></label>
            <button @click="$emit('open-history')">{{t('ui.abrir_historial')}}</button>
            <p v-if="native" class="muted">{{t('history.backup_hint')}}</p>
            <div v-if="native" class="actions">
              <button :disabled="backupBusy || !snapshot.diagnostic?.sqlite" @click="manageBackup(false)">{{t('history.backup')}}</button>
              <button :disabled="backupBusy || !snapshot.diagnostic?.sqlite" @click="backupDialog.showModal()">{{t('history.restore')}}</button>
            </div>
            <p v-if="backupStatus" role="status">{{backupStatus}}</p>
          </div>
        </details>
      </section>

    </div>
  </div>
  <dialog ref="backupDialog" class="history-confirmation" aria-labelledby="backup-title">
    <h2 id="backup-title">{{t('history.restore')}}</h2>
    <p>{{t('history.restore_hint')}}</p>
    <div class="actions"><button autofocus @click="backupDialog.close()">{{t('ui.cancelar')}}</button><button class="confirm-delete" @click="backupDialog.close();manageBackup(true)">{{t('history.restore_confirm')}}</button></div>
  </dialog>
  <footer class="settings-footer">
    <div>
      <h2>{{t('ui.acerca_de')}}</h2>
      <p>{{appName}} {{t('ui.version')}} {{snapshot.diagnostic?.version || version}}</p>
    </div>
    <button v-if="native" @click="action('quit')">{{t('ui.salir_de')}} {{appName}}</button>
  </footer>
</template>

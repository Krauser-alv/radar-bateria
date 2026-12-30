<script setup lang="ts">
import { computed } from 'vue'
import { Check, Minus, CircleHelp, ChevronDown, ArrowUpRight } from 'lucide-vue-next'
import { repository, type Language } from './content'
import { localPreview, platformNames, stable } from './model'

const props=defineProps<{language:Language}>()
type Availability = 'yes'|'depends'|'no'
const entries: [string,string,Availability,Availability][]=[
  ['Monitorización de batería','Battery monitoring','depends','depends'],
  ['Salud de batería','Battery health','depends','depends'],
  ['Historial','History','yes','yes'],
  ['Exportación CSV','CSV export','yes','yes'],
  ['Temas','Themes','yes','yes'],
  ['Navegación con dock o riel','Dock or rail navigation','yes','yes'],
  ['Indicador flotante','Floating overlay','yes','depends'],
  ['Opacidad por dispositivo','Per-device opacity','yes','depends'],
  ['Estado del micrófono en el indicador','Microphone status in the overlay','yes','depends'],
  ['Atajo global','Global shortcut','yes','no'],
  ['XInput','XInput','yes','no'],
  ['UPower','UPower','no','yes'],
  ['Lectura y calibración HID directas','Direct HID reading and calibration','depends','no'],
  ['Inicio automático','Autostart','yes','no'],
  ['Bandeja del sistema','System tray','yes','depends'],
]
const labels=computed(()=>props.language==='es'?{
  title:'Comparar Windows y Linux', introduction:'Linux es una edición experimental. La disponibilidad de lecturas depende de lo que informe el hardware, el controlador o UPower.',
  feature:'Función', yes:'Disponible', no:'No disponible', depends:'Según el equipo',
  detail:'El indicador admite X11 y Wayland con Layer Shell. Otros entornos ofrecen una vista compacta. La opacidad por dispositivo y el estado del micrófono en el indicador están disponibles en Windows y dependen del modelo o del escritorio. En Linux se consultan las baterías que expone UPower y la bandeja depende del escritorio. En Windows, la lectura HID directa requiere un dispositivo y un informe de batería compatibles.',
  documentation:'Compatibilidad detallada',
}:{
  title:'Compare Windows and Linux', introduction:'Linux is an experimental edition. Readings depend on the information provided by the hardware, driver or UPower.',
  feature:'Feature', yes:'Available', no:'Unavailable', depends:'Device dependent',
  detail:'The overlay supports X11 and Wayland with Layer Shell. Other desktops offer a compact view. Per-device opacity and microphone status in the overlay are available on Windows and depend on the model or desktop. Linux reads batteries exposed by UPower, and the tray depends on the desktop environment. Windows direct HID reading requires a compatible device and battery report.',
  documentation:'Detailed compatibility',
})
const icons={yes:Check,no:Minus,depends:CircleHelp}
</script>

<template>
  <section class="wrap comparison-section" aria-labelledby="comparison-title">
    <details class="accordion comparison">
      <summary id="comparison-title">{{ labels.title }} <ChevronDown :size="18" aria-hidden="true" /></summary>
      <p class="comparison-intro">{{ labels.introduction }}</p>
      <table class="comparison-table">
        <thead><tr><th scope="col">{{ labels.feature }}</th><th scope="col">{{ platformNames.windows }}</th><th scope="col">{{ platformNames.linux }}</th></tr></thead>
        <tbody>
          <tr v-for="([es,en,windows,linux]) in entries" :key="es">
            <th scope="row">{{ language==='es'?es:en }}</th>
            <td v-for="(value,index) in [windows,linux]" :key="index">
              <span class="availability" :data-availability="value"><component :is="icons[value]" :size="15" aria-hidden="true" />{{ labels[value] }}</span>
            </td>
          </tr>
        </tbody>
      </table>
      <p class="fine-print">{{ labels.detail }}</p>
      <a class="text-link" :href="repository+'/blob/'+(localPreview ? 'main' : 'v'+stable.version)+'/docs/COMPATIBILIDAD.md'">{{ labels.documentation }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
    </details>
  </section>
</template>

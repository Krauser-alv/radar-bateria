import {t} from './i18n.js'

const transport={
  bluetooth:'bluetooth',usb:'usb',usb_receiver:'usb_receiver',wired:'wired',wireless:'wireless',
}
const source={
  xinput:'xinput',ble:'ble',bluetooth_windows:'system',upower:'upower',windows_hid:'hid',
  hid:'hid',linux_hid:'hid',calibrated_hid:'calibrated',logitech_g733:'logitech',manual:'manual',
}
export function readingSource(device){
  const api=source[device.source]
  return api?t('discover.method.'+api):''
}

export function method(device){
  const hardware=transport[device.connection]
  return [hardware && !(hardware==='bluetooth' && device.source==='ble')?t('discover.method.'+hardware):'',
    readingSource(device)].filter(Boolean).join(' · ')
}

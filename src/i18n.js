import {computed,ref} from 'vue'
import es from './locales/es.json' with {type:'json'}
import en from './locales/en.json' with {type:'json'}

import reviewEs from './locales/es.review.json' with {type:'json'}
import reviewEn from './locales/en.review.json' with {type:'json'}

const catalogs=import.meta.env && import.meta.env.DEV
  ? {es:{...es,...reviewEs},en:{...en,...reviewEn}}
  : {es,en}
export const language=ref('es')
export const systemLanguage=ref('es')
export const regionalLocale=computed(()=>language.value==='en'?'en-US':'es-MX')
const numbers=computed(()=>new Intl.NumberFormat(regionalLocale.value))
const plurals=computed(()=>new Intl.PluralRules(regionalLocale.value))

export function supportedLanguage(tag){
  return typeof tag==='string' && /^en(?:[-_]|$)/i.test(tag)?'en':'es'
}

export function setLanguage(preference,systemTag){
  systemLanguage.value=supportedLanguage(systemTag)
  language.value=preference==='en'||preference==='es'?preference:systemLanguage.value
  if(typeof document!=='undefined')document.documentElement.lang=language.value
}

export function t(key,params){
  const message=catalogs[language.value]?.[key]??catalogs.es[key]??key
  return params?message.replace(/\{(\w+)\}/g,(token,name)=>Object.hasOwn(params,name)?String(params[name]):token):message
}

export function plural(key,count,params={}){
  const rule=plurals.value.select(count)
  return t(key+'.'+rule,{...params,count:formatNumber(count)})
}

export function formatNumber(value,options){
  return (options?new Intl.NumberFormat(regionalLocale.value,options):numbers.value).format(value)
}

export function localizedTarget(target){
  // History continues to expose the original stable target representation.
  return target==='Crítica'?t('ui.critica'):target
}

import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync,readdirSync} from 'node:fs'
import es from '../src/locales/es.json' with {type:'json'}
import en from '../src/locales/en.json' with {type:'json'}
import reviewEs from '../src/locales/es.review.json' with {type:'json'}
import reviewEn from '../src/locales/en.review.json' with {type:'json'}
import {language,regionalLocale,setLanguage,supportedLanguage,t,plural} from '../src/i18n.js'
import {csv,defaults,levelText} from '../src/model.js'

test('catalogs have matching keys, non-empty translations and identical parameters',()=>{
  for(const [spanish,english] of [[es,en],[reviewEs,reviewEn]]){
    assert.deepEqual(Object.keys(spanish).sort(),Object.keys(english).sort())
    for(const key of Object.keys(spanish)){
      assert.ok(spanish[key].trim(),key)
      assert.ok(english[key].trim(),key)
      const parameters=value=>[...value.matchAll(/\{(\w+)\}/g)].map(m=>m[1]).sort()
      assert.deepEqual(parameters(spanish[key]),parameters(english[key]),key)
    }
  }
  for(const key of Object.keys(reviewEs)) assert.ok(!Object.hasOwn(es,key),key)
  for(const entry of readdirSync(new URL('../src/',import.meta.url))){
    if(!/\.(vue|js)$/.test(entry))continue
    const content=readFileSync(new URL('../src/'+entry,import.meta.url),'utf8')
    for(const match of content.matchAll(/\bt\('([^']+)'\)/g)){
      assert.ok(Object.hasOwn(es,match[1]) || Object.hasOwn(reviewEs,match[1]),entry+': '+match[1])
    }
  }
})

test('selecting system or manual languages updates translations and locale immediately',()=>{
  try{
    assert.equal(supportedLanguage('en-GB'),'en')
    assert.equal(supportedLanguage('fr-CA'),'es')
    setLanguage('system','en-US')
    assert.equal(language.value,'en')
    assert.equal(regionalLocale.value,'en-US')
    assert.equal(levelText({tier:0}),'Critical')
    setLanguage('es','en-GB')
    assert.equal(levelText({tier:0}),'Crítica')
    assert.equal(regionalLocale.value,'es-MX')
    setLanguage('en','es-MX')
    assert.equal(t('ui.sin_lectura'),'No reading')
  }finally{setLanguage('es','es')}
})

test('parameters, singular/plural, fallback and external names are preserved',()=>{
  try{
    setLanguage('en','es')
    assert.equal(plural('device.monitored',1),'1 monitored device')
    assert.equal(plural('device.monitored',2),'2 monitored devices')
    assert.equal(t('device.icon_for',{name:'L’équipe + Ω'}),'Change icon for L’équipe + Ω')
    assert.equal(t('missing.key'),'missing.key')
    setLanguage('es','en')
    assert.equal(plural('device.monitored',1),'1 dispositivo en seguimiento')
    assert.equal(plural('device.monitored',2),'2 dispositivos en seguimiento')
    assert.equal(defaults().language,'system')
    const record={device:'device:1',name:'L’équipe + Ω',source:'ble',session:5,at:100,until:130,kind:'tier',level:1,charging:false}
    const original=csv([record])
    setLanguage('en','es')
    assert.equal(csv([record]),original)
  }finally{setLanguage('es','es')}
})

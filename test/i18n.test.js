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

test('pending device counts use the correct form in the shortcut and sidebar',()=>{
  try{
    setLanguage('es','es')
    assert.equal(plural('redesign.pending',1),'1 dispositivo por añadir')
    assert.equal(plural('redesign.pending',2),'2 dispositivos por añadir')
    setLanguage('en','en')
    assert.equal(plural('redesign.pending',1),'1 device to add')
    assert.equal(plural('redesign.pending',2),'2 devices to add')
  }finally{setLanguage('es','es')}
})

test('static t and plural calls resolve in both catalogs with parameters',()=>{
  const has=key=>(Object.hasOwn(es,key) || Object.hasOwn(reviewEs,key)) && (Object.hasOwn(en,key) || Object.hasOwn(reviewEn,key));
  for(const entry of readdirSync(new URL('../src/',import.meta.url))){
    if(!/\.(vue|js)$/.test(entry))continue;
    const content=readFileSync(new URL('../src/'+entry,import.meta.url),'utf8');
    const keys=[];
    for(const match of content.matchAll(/\bt\(\s*'([^']+)'\s*(?=[,)])/g)) keys.push([match[1],'t']);
    for(const match of content.matchAll(/\bplural\(\s*'([^']+)'\s*[,)]/g)) for(const suffix of ['.one','.other']) keys.push([match[1]+suffix,'plural']);
    for(const match of content.matchAll(/\bt\(\s*[^()]*?\?\s*'([^']+)'\s*:\s*'([^']+)'\s*(?:,[^()]*)?\)/g)){keys.push([match[1],'t']);keys.push([match[2],'t']);}
    for(const [key] of keys) assert.ok(has(key),entry+': '+key);
  }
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

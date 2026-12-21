import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import assert from 'node:assert/strict'

const directory=resolve(process.env.RADAR_AUDIT_MODULES ?? '.')
const require=createRequire(join(directory,'package.json'))
const browsers=require('playwright-core')
const axe=await readFile(require.resolve('axe-core/axe.min.js'),'utf8')
const engines=(process.env.RADAR_ENGINES??'chromium,firefox,webkit').split(',')
const base=process.env.RADAR_AUDIT_URL??'http://127.0.0.1:4180/radar-bateria/'
const output=resolve(process.env.RADAR_AUDIT_OUTPUT??'audit-results')
await mkdir(output,{recursive:true})
const checks=[]

async function changeSystem(context,platform,ua,touch=0){
  await context.addInitScript(({platform,ua,touch})=>{
    Object.defineProperty(navigator,'platform',{value:platform,configurable:true})
    Object.defineProperty(navigator,'userAgent',{value:ua,configurable:true})
    Object.defineProperty(navigator,'userAgentData',{value:{platform},configurable:true})
    Object.defineProperty(navigator,'maxTouchPoints',{value:touch,configurable:true})
  },{platform,ua,touch})
}
const hero=page=>page.locator('.hero-actions .button-primary')
const download=page=>page.locator('.download-action')
const platformSelect=page=>page.locator('.download-fields select').first()
const packageSelect=page=>page.locator('.download-fields select').nth(1)
async function assertSame(page,suffix){
  const url=await download(page).getAttribute('href')
  assert.ok(url.endsWith(suffix),url)
  assert.equal(await hero(page).getAttribute('href'),url)
}
async function assertChoose(page){
  assert.equal(await download(page).count(),0)
  assert.equal(await hero(page).getAttribute('href'),'#descargas')
}

try {
  for(const engine of engines){
    const browser=await browsers[engine].launch({
      ...(engine==='chromium'&&process.env.RADAR_BROWSER_EXECUTABLE?{executablePath:process.env.RADAR_BROWSER_EXECUTABLE}:{}),
      ...(engine==='chromium'?{args:['--disable-gpu','--no-first-run']}:{}),
    })
    try {
      for(const language of ['es','en'])for(const colorScheme of ['light','dark']){
        const context=await browser.newContext({locale:language,colorScheme,reducedMotion:'reduce',viewport:{width:1366,height:900}})
        await changeSystem(context,'Windows','Windows NT 10.0')
        const page=await context.newPage()
        page.on('pageerror',error=>checks.push({type:'pageerror',engine,language,colorScheme,message:error.message}))
        await page.goto(base+language+'/',{waitUntil:'networkidle'})
        await page.locator('.hero h1').waitFor()
        await assertSame(page,'Setup.exe')
        for(const width of [320,375,430,768,1024,1366,1920,2560]){
          await page.setViewportSize({width,height:812})
          const state=await page.evaluate(()=>({
            overflow:document.documentElement.scrollWidth>innerWidth,
            productTop:Math.round(document.querySelector('.hero-window').getBoundingClientRect().top),
          }))
          if(state.overflow){
            const outside=await page.evaluate(()=>[...document.querySelectorAll('body *')].filter(el=>{
              const rect=el.getBoundingClientRect()
              return rect.width>0 && rect.right>innerWidth+1 && !el.closest('.hero,.showcase')
            }).map(el=>({tag:el.tagName,class:el.getAttribute('class'),right:Math.round(el.getBoundingClientRect().right)})).slice(0,20))
            await page.screenshot({path:join(output,engine+'-'+language+'-'+colorScheme+'-'+width+'-overflow.png')})
            assert.fail(JSON.stringify({engine,language,colorScheme,width,state,outside}))
          }
          checks.push({type:'responsive',engine,language,colorScheme,width,...state})
        }
        await page.setViewportSize({width:1366,height:900})
        await page.screenshot({path:join(output,engine+'-'+language+'-'+colorScheme+'-desktop.png')})
        await page.setViewportSize({width:375,height:812})
        await page.screenshot({path:join(output,engine+'-'+language+'-'+colorScheme+'-mobile.png')})
        await page.locator('.mobile-menu').click()
        assert.equal(await page.locator('#main-navigation').isVisible(),true)
        await page.keyboard.press('Escape')
        assert.equal(await page.locator('#main-navigation').isVisible(),false)
        await page.locator('#preview-devices').click()
        await page.locator('#preview-devices').press('ArrowRight')
        assert.equal(await page.locator('#preview-health').getAttribute('aria-selected'),'true')
        await page.locator('.screens-platform button').filter({hasText:'Linux'}).click()
        assert.match(await page.locator('.showcase-image img').getAttribute('src'),/linux-health-/)
        await page.locator('.showcase-caption button').click()
        await page.locator('dialog[open] img').waitFor()
        await page.keyboard.press('Escape')
        await page.locator('dialog[open]').waitFor({state:'hidden'})
        await platformSelect(page).selectOption('linux')
        await assertChoose(page)
        assert.equal(await page.locator('.format-options button').count(),3)
        const deb=await packageSelect(page).locator('option').evaluateAll(options=>options.find(o=>o.value.endsWith('.deb'))?.value)
        assert.ok(deb)
        await packageSelect(page).selectOption(deb)
        await assertSame(page,'.deb')
        await page.locator('.download-detail summary').first().click()
        assert.match(await page.locator('.download-detail code').textContent(),/^[0-9a-f]{64}$/)
        await platformSelect(page).selectOption('windows')
        await assertSame(page,'Setup.exe')
        const portable=await packageSelect(page).locator('option').evaluateAll(options=>options.find(o=>o.value.endsWith('Portable.zip'))?.value)
        await packageSelect(page).selectOption(portable)
        await assertSame(page,'Portable.zip')
        const initial=await page.evaluate(()=>[performance.timeOrigin,history.length])
        await page.locator('.language-switch a[aria-current="page"]').click()
        assert.deepEqual(await page.evaluate(()=>[performance.timeOrigin,history.length]),initial)
        await page.locator('.language-switch a').filter({hasText:language==='es'?'EN':'ES'}).click()
        await page.waitForURL('**/'+(language==='es'?'en':'es')+'/**',{waitUntil:'networkidle'})
        await assertSame(page,'Portable.zip')
        await page.locator('.language-switch a').filter({hasText:language.toUpperCase()}).click()
        await page.waitForURL('**/'+language+'/**',{waitUntil:'networkidle'})
        await assertSame(page,'Portable.zip')
        assert.equal(await page.evaluate(()=>performance.timeOrigin),initial[0])
        await platformSelect(page).selectOption('macos')
        await assertChoose(page)
        assert.equal(await page.locator('#faq details').count(),6)
        assert.equal(await page.locator('#faq details[open]').count(),0)
        await page.locator('#faq summary').first().press('Enter')
        assert.equal(await page.locator('#faq details[open]').count(),1)
        await page.locator('#versiones summary').first().press('Enter')
        assert.equal(await page.locator('#versiones details[open]').count(),1)
        const theme=page.locator('.header-actions .theme-toggle')
        for(const mode of ['dark','light','system']){
          await theme.click()
          assert.equal(await page.locator('html').getAttribute('data-theme'),mode)
          assert.equal(await page.locator('.footer-theme .theme-toggle').getAttribute('data-mode'),mode)
        }
        await theme.press('Enter')
        await page.reload({waitUntil:'networkidle'})
        assert.equal(await page.locator('html').getAttribute('data-theme'),'dark')
        await page.locator('.footer-theme .theme-toggle').click()
        assert.equal(await page.locator('html').getAttribute('data-theme'),'light')
        await theme.press('Space')
        assert.equal(await page.locator('html').getAttribute('data-theme'),'system')
        await page.setViewportSize({width:1366,height:900})
        await page.evaluate(()=>{document.documentElement.style.zoom='2'})
        const fit=await page.evaluate(()=>document.body.getBoundingClientRect().right<=innerWidth+1)
        assert.equal(fit,true,'Desbordamiento con ampliación de interfaz al 200 %')
        await page.evaluate(()=>{document.documentElement.style.zoom=''})
        await page.evaluate(axe)
        const violations=await page.evaluate(async()=>{
          const result=await globalThis.axe.run(document,{runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}})
          return result.violations.map(v=>({id:v.id,impact:v.impact,nodes:v.nodes.map(n=>n.target.join(' '))}))
        })
        checks.push({type:'accessibility',engine,language,colorScheme,violations,zoom200:fit})
        await context.close()
      }
      for(const [name,ua,platform,touch,expected] of [
        ['linux','X11; Linux x86_64','Linux',0,'linux'],
        ['android','Linux; Android 16','Linux',5,''],
        ['ios','iPhone; CPU iPhone OS','iPhone',5,''],
        ['macos','Macintosh; Intel Mac OS X','MacIntel',0,'macos'],
        ['unknown','Custom browser','',0,''],
      ]){
        const context=await browser.newContext({viewport:{width:375,height:812},colorScheme:'dark'})
        await changeSystem(context,platform,ua,touch)
        const page=await context.newPage()
        const images=[]
        page.on('request',request=>{if(/\/images\/hero-/.test(request.url()))images.push(new URL(request.url()).pathname)})
        await page.goto(base+'es/',{waitUntil:'networkidle'})
        assert.equal(await platformSelect(page).inputValue(),expected)
        await assertChoose(page)
        if(name==='linux'){
          const rpm=await packageSelect(page).locator('option').evaluateAll(options=>options.find(o=>o.value.endsWith('.rpm'))?.value)
          assert.ok(rpm)
          await packageSelect(page).selectOption(rpm)
          await assertSame(page,'.rpm')
          await platformSelect(page).selectOption('windows')
          await assertSame(page,'Setup.exe')
        }else if(name!=='macos'){
          await platformSelect(page).selectOption('linux')
          await assertChoose(page)
        }
        checks.push({type:'system',engine,name,expected,images:[...new Set(images)]})
        await context.close()
      }
    }catch(error){
      checks.push({type:'failure',engine,message:error.message})
      throw error
    }finally{
      await browser.close()
    }
  }
}finally{
  await writeFile(join(output,'browser-audit.json'),JSON.stringify(checks,null,2))
}
console.log(JSON.stringify({responsive:checks.filter(c=>c.type==='responsive').length,accessibility:checks.filter(c=>c.type==='accessibility'),systems:checks.filter(c=>c.type==='system'),errors:checks.filter(c=>c.type==='pageerror')},null,2))
assert.equal(checks.filter(c=>c.type==='pageerror').length,0)
assert.equal(checks.flatMap(c=>c.violations??[]).length,0)

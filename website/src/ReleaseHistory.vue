<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChevronDown, ArrowUpRight } from 'lucide-vue-next'
import { copy, type Language } from './content'
import { versions, stable, localPreview, formatDate, type Release } from './model'
import translations from './release-translations.json'

const props=defineProps<{language:Language}>()
const t=computed(()=>copy[props.language])
const limit=ref(5)
const reviewed=translations as Record<string,{sourceTitle:string;title:string;source:string[];notes:string[]}>

function reviewedTranslation(release:Release){
  const entry=reviewed[release.version]
  if(!entry||
     entry.source.length!==release.notes.length||entry.notes.length!==release.notes.length||
     entry.sourceTitle!==release.title||
     release.notes.some((note,i)=>note.text!==entry.source[i]))return null
  return entry
}
const historyVersions = versions.filter(release => !localPreview || release.version !== stable.version)
const displayed=computed(()=>historyVersions.slice(0,limit.value).map(release=>{
  const english=props.language==='en'
  const embeddedEnglish=english&&release.notesEn?.length?release.notesEn:null
  const entry=english&&!embeddedEnglish?reviewedTranslation(release):null
  const translated=Boolean(embeddedEnglish||entry)
  return { ...release, displayedTitle:entry?.title??release.title,
    displayedNotes:embeddedEnglish??release.notes.map((note,index)=>({...note,text:entry?.notes[index]??note.text})),
    translated, notesLang:english&&translated?'en':'es' }
}))
</script>

<template>
  <section id="versiones" class="section version-section" aria-labelledby="versions-title">
    <div class="wrap narrow">
      <div class="section-heading"><h2 id="versions-title">{{ t.versionTitle }}</h2><p>{{ t.versionText }}</p></div>
      <details v-for="release in displayed" :key="release.version" class="accordion release-item">
        <summary>
          <strong>{{ release.version }}</strong>
          <span>{{ release.displayedTitle }}</span>
          <span v-if="release.version===stable.version" class="status-label">{{ t.current }}</span>
          <time :datetime="release.date">{{ formatDate(release.date,language) }}</time>
          <ChevronDown :size="18" aria-hidden="true" />
        </summary>
        <div class="accordion-body">
          <p v-if="language==='en'&&!release.translated" class="fine-print">{{ t.original }}</p>
          <div :lang="release.notesLang" class="release-notes">
            <template v-for="(note,index) in release.displayedNotes" :key="index">
              <h3 v-if="note.kind==='heading'">{{ note.text }}</h3>
              <p v-else :class="{'release-bullet':note.kind==='bullet'}">{{ note.text }}</p>
            </template>
          </div>
          <a class="text-link" :href="release.url">{{ t.official }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
        </div>
      </details>
      <button v-if="historyVersions.length>limit" class="button button-quiet more-releases" type="button" @click="limit+=5">{{ t.more }}</button>
    </div>
  </section>
</template>

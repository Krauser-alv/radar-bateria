import {onScopeDispose,ref,watch} from 'vue'
import {clone} from './model.js'
import {mergePreferenceEdits} from './preferences.js'

export function usePreferences({settings,ready,native,invoke,onAssigned,afterSave}){
  const saveIssue=ref('')
  let acceptedSettings=clone(settings.value)
  let acceptedSnapshotRevision
  let revision=0,editVersion=0,savedVersion=0,hydrating=false,timer,saveRequest

  function assign(value){
    hydrating=true
    settings.value=value
    onAssigned(value)
    hydrating=false
  }

  function acceptSnapshot(result){
    if(saveRequest || editVersion!==savedVersion || result.revision<revision || result.revision===acceptedSnapshotRevision) return
    acceptedSnapshotRevision=result.revision
    revision=result.revision
    acceptedSettings=clone(result.settings)
    if(JSON.stringify(result.settings)!==JSON.stringify(settings.value)) assign(result.settings)
  }

  function save(){
    clearTimeout(timer)
    if(!native || editVersion===savedVersion) return Promise.resolve(true)
    if(saveRequest) return saveRequest
    saveRequest=(async()=>{
      try{
        if(saveIssue.value){
          const latest=await invoke('snapshot')
          const draft=mergePreferenceEdits(acceptedSettings,clone(settings.value),latest.settings)
          revision=latest.revision
          acceptedSettings=clone(latest.settings)
          assign(draft)
        }
        while(editVersion!==savedVersion){
          const version=editVersion
          const draft=clone(settings.value)
          revision=await invoke('preferences',{settings:draft,revision})
          acceptedSettings=draft
          savedVersion=version
        }
        saveIssue.value=''
        return true
      }catch(error){
        clearTimeout(timer)
        saveIssue.value=String(error?.message || error)
        return false
      }
    })().finally(()=>{
      saveRequest=null
      afterSave()
    })
    return saveRequest
  }

  watch(settings,()=>{
    if(!ready.value || hydrating) return
    if(!native){
      localStorage.setItem('volt.browserPreview.v2',JSON.stringify(settings.value))
      return
    }
    editVersion++
    clearTimeout(timer)
    timer=setTimeout(save,180)
  },{deep:true,flush:'sync'})
  onScopeDispose(()=>clearTimeout(timer))

  return {assign,acceptSnapshot,save,saveIssue}
}

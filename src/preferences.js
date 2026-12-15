const equal=(a,b)=>JSON.stringify(a)===JSON.stringify(b)
const object=value=>value!==null && typeof value==='object' && !Array.isArray(value)

// Reapply the panel's edits to the latest native settings after a rejected save.
export function mergePreferenceEdits(base,draft,latest){
  if(equal(base,draft)) return latest
  if(base===undefined && object(draft) && object(latest)) base={}
  if(!object(base) || !object(draft) || !object(latest)) return draft

  const merged={...latest}
  const keys=new Set([...Object.keys(base),...Object.keys(draft)])
  for(const key of keys){
    const original=Object.hasOwn(base,key)?base[key]:undefined
    if(equal(original,draft[key])) continue
    if(!Object.hasOwn(draft,key)){
      delete merged[key]
      continue
    }
    const changed=draft[key], current=Object.hasOwn(latest,key)?latest[key]:undefined
    const sameProfiles=key==='profiles' && Array.isArray(original) && Array.isArray(changed) &&
      Array.isArray(current) && original.length===changed.length && current.length===original.length &&
      original.every((profile,index)=>profile.id===changed[index].id && profile.id===current[index].id)
    const value=sameProfiles
      ? original.map((profile,index)=>mergePreferenceEdits(profile,changed[index],current[index]))
      : mergePreferenceEdits(original,changed,current)
    Object.defineProperty(merged,key,{value,enumerable:true,writable:true,configurable:true})
  }
  return merged
}


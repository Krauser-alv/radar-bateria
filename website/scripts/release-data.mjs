import { mkdir, writeFile } from 'node:fs/promises'
import { join } from 'node:path'

export function publicReleaseData(catalog) {
  const stable=catalog.versions?.find(v=>v.version===catalog.stable&&!v.preview)
  if(!stable||!Array.isArray(stable.assets)||!stable.assets.length) {
    throw Error('No hay una publicación estable válida para generar los metadatos.')
  }
  const versioned={schemaVersion:1,stable:catalog.stable}
  return {
    latest:{...versioned,release:stable},
    releases:{...versioned,versions:catalog.versions},
  }
}

export async function writeReleaseData(catalog, output) {
  const files=publicReleaseData(catalog)
  await mkdir(output,{recursive:true})
  for(const [name,document] of Object.entries(files)){
    await writeFile(join(output,name+'.json'),JSON.stringify(document,null,2)+'\n')
  }
}

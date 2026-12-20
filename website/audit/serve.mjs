import http from 'node:http'
import { readFile } from 'node:fs/promises'
import { resolve, sep, extname } from 'node:path'
import { fileURLToPath } from 'node:url'
import { gzipSync } from 'node:zlib'

const root=resolve(fileURLToPath(new URL('../dist/',import.meta.url)))
const base='/radar-bateria/'
const types={'.html':'text/html; charset=utf-8','.css':'text/css; charset=utf-8','.js':'text/javascript; charset=utf-8','.json':'application/json; charset=utf-8','.xml':'application/xml; charset=utf-8','.txt':'text/plain; charset=utf-8','.png':'image/png','.webp':'image/webp','.ico':'image/x-icon'}
http.createServer(async(req,res)=>{
  try {
    const pathname=new URL(req.url,'http://localhost').pathname
    if(!pathname.startsWith(base))throw Error()
    const relative=decodeURIComponent(pathname.slice(base.length))+(pathname.endsWith('/')?'index.html':'')
    const file=resolve(root,relative)
    if(!file.startsWith(root+sep))throw Error()
    const contentType=types[extname(file)]
    if(!contentType)throw Error()
    let content=await readFile(file)
    res.setHeader('Content-Type',contentType)
    res.setHeader('Cache-Control',relative.startsWith('assets/')?'public, max-age=31536000, immutable':'no-cache')
    res.setHeader('Vary','Accept-Encoding')
    if(/^(text\/|application\/(json|xml))/.test(contentType)&&/\bgzip\b/.test(req.headers['accept-encoding']??'')){
      content=gzipSync(content)
      res.setHeader('Content-Encoding','gzip')
    }
    res.setHeader('Content-Length',content.length)
    res.end(content)
  }catch{
    res.statusCode=404;res.end('Not found')
  }
}).listen(4180,'127.0.0.1',()=>console.log('http://127.0.0.1:4180/radar-bateria/'))

const release = '@RELEASE@'
const optionalFiles = '@OPTIONAL@'
const checksums = '@CHECKSUMS@'
let rust
const pending = new Set()
function discard(error) {
  rust = null
  for (const fail of pending) fail(error)
  pending.clear()
}
function fault(error) {
  if (error instanceof WebAssembly.RuntimeError) discard(error)
}
addEventListener('error', e => fault(e.error))
addEventListener('unhandledrejection', e => fault(e.reason))
function invoke(fn, ms) {
  const controller = new AbortController()
  let fail, timer
  const stop = new Promise((_, reject) => {
    fail = e => { reject(e); controller.abort() }
    pending.add(fail)
    if (ms) timer = setTimeout(fail, ms)
  })
  const clear = () => { pending.delete(fail); clearTimeout(timer) }
  try {
    const task = fn(controller.signal)
    if (task) return Promise.race([task, stop]).catch(e => { fault(e); throw e }).finally(clear)
  } catch (e) { clear(); stop.catch(() => {}); fault(e); throw e }
  clear()
}
try {
  /*@GLUE@*/
  wasm_bindgen.initSync({module: Uint8Array.from('@RULES@', x => x.charCodeAt(0))})
  wasm_bindgen.setup(release, optionalFiles, checksums, discard)
  rust = wasm_bindgen
} catch {}
addEventListener('install', e => e.waitUntil((async () => invoke(s => rust.install(s)))()))
addEventListener('activate', e => e.waitUntil((async () => invoke(s => rust.activate(s),10000))().catch(() => {})))
addEventListener('message', e => {
  try { const p = invoke(s => rust?.message(e,s),10000); if (p) e.waitUntil(p.catch(() => {})) } catch {}
})
addEventListener('fetch', e => {
  if (!rust) return
  try {
    const p = invoke(s => rust?.route(e.request,s),10000)
    if (p) e.respondWith(p.catch(() => fetch(e.request)))
  } catch {}
})

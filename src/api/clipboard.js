const CHUNK_SIZE = 40000

function isTauri() {
  return typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__)
}

function arrayBufferToBase64(buf) {
  const bytes = new Uint8Array(buf)
  let binary = ''
  const step = 0x8000
  for (let i = 0; i < bytes.length; i += step) {
    binary += String.fromCharCode.apply(null, bytes.subarray(i, i + step))
  }
  return btoa(binary)
}

export async function readLocalClipboardItem(opts = {}) {
  if (isTauri()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core')
      const item = await invoke('clipboard_read_item', {
        onlyText: Boolean(opts?.onlyText),
      })
      if (item && typeof item === 'object') return item
    } catch {
      /* fallback */
    }
  }
  try {
    const text = (await navigator.clipboard.readText()) || ''
    return {
      seq: text ? 1 : 0,
      kind: text ? 'text' : 'empty',
      text,
      dibB64: '',
      files: [],
      summary: text ? `Teks (${text.length} karakter)` : '',
    }
  } catch {
    return {
      seq: 0,
      kind: 'empty',
      text: '',
      dibB64: '',
      files: [],
      summary: '',
    }
  }
}

export async function writeLocalClipboardItem(item) {
  if (!item) return 0
  if (isTauri()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core')
      const normalized = {
        seq: Number(item.seq) || 0,
        kind: String(item.kind || (item.text ? 'text' : 'empty')),
        text: String(item.text || ''),
        dibB64: String(item.dibB64 || ''),
        files: Array.isArray(item.files) ? item.files : [],
        summary: String(item.summary || ''),
      }
      const seq = await invoke('clipboard_write_item', { item: normalized })
      return Number(seq) || 0
    } catch {
      /* fallback */
    }
  }
  if (item.text) {
    try {
      await navigator.clipboard.writeText(String(item.text))
    } catch {
      /* ignore */
    }
  }
  return 0
}

export async function filesToClipboardItem(fileList) {
  const arr = Array.from(fileList || [])
  if (!arr.length) return null
  const entries = []
  const names = []
  for (const file of arr) {
    const buf = await file.arrayBuffer()
    const relPath = file.webkitRelativePath || file.name
    names.push(file.name)
    entries.push({
      relPath,
      isDir: false,
      dataB64: arrayBufferToBase64(buf),
    })
  }
  return {
    seq: (Date.now() & 0x7fffffff) >>> 0,
    kind: 'files',
    text: '',
    dibB64: '',
    files: entries,
    summary: names.length === 1 ? names[0] : `${names.length} file (${names.join(', ')})`,
  }
}

export function sendChunkedJson(sendFn, obj) {
  if (typeof sendFn !== 'function' || !obj) return
  const raw = JSON.stringify(obj)
  if (raw.length <= CHUNK_SIZE) {
    sendFn(obj)
    return
  }
  const id = `cb_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`
  const total = Math.ceil(raw.length / CHUNK_SIZE)
  for (let idx = 0; idx < total; idx += 1) {
    const data = raw.slice(idx * CHUNK_SIZE, (idx + 1) * CHUNK_SIZE)
    sendFn({
      type: 'clipboard.chunk',
      id,
      idx,
      total,
      data,
    })
  }
}

export function createChunkAssembler(onComplete) {
  const map = new Map()
  return function handleChunk(msg) {
    if (!msg || msg.type !== 'clipboard.chunk') return false
    const id = String(msg.id || '')
    const idx = Number(msg.idx)
    const total = Number(msg.total)
    const data = String(msg.data || '')
    if (!id || !Number.isFinite(idx) || !Number.isFinite(total) || total <= 0 || idx < 0 || idx >= total || total > 600) {
      return true
    }
    if (map.size > 8 && !map.has(id)) {
      map.clear()
    }
    let state = map.get(id)
    if (!state || state.parts.length !== total) {
      state = { count: 0, parts: new Array(total).fill('') }
      map.set(id, state)
    }
    if (!state.parts[idx]) {
      state.parts[idx] = data
      state.count += 1
    }
    if (state.count === total) {
      map.delete(id)
      try {
        const full = JSON.parse(state.parts.join(''))
        onComplete?.(full)
      } catch {
        /* ignore malformed reassembly */
      }
    }
    return true
  }
}

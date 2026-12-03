<script setup>
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { createSession, endSession } from '../api/client'
import {
  createChunkAssembler,
  filesToClipboardItem,
  readLocalClipboardItem,
  sendChunkedJson,
  writeLocalClipboardItem,
} from '../api/clipboard'
import { listConsoleIpv4 } from '../api/localVnc'
import { connectRelay, sameIpv4Subnet } from '../api/relay'
import OsIcon from '../components/OsIcon.vue'
import { refreshLive, startLive, useLive } from '../stores/live'
import { useUiZoom } from '../composables/useUiZoom'
import { cityOf, formatMac, statusLabel } from '../utils/format'
import {
  cleanPartnerId,
  deviceAccessPassword,
  devicePartnerId,
  devicePartnerIdDisplay,
  formatPartnerId,
} from '../utils/partnerId'

const route = useRoute()
const { zoom } = useUiZoom()
const { devices } = useLive()
const selectedId = ref(route.params.deviceId || '')
const partnerIdInput = ref('')
const passwordInput = ref('')
const consoleIp = ref('')
const consoleIps = ref([])
const allowSelfControl = ref(false)
const ptr = ref({ x: 0, y: 0, on: false })
const quality = ref('high')
const connecting = ref(false)
const session = ref(null)
const error = ref('')
const hint = ref('')
const isFullscreen = ref(false)
const viewerEl = ref(null)
const stageEl = ref(null)
const canvasEl = ref(null)
const frameEl = ref(null)
const ptrEl = ref(null)
const fileInput = ref(null)
const streamStatus = ref('')
const streamPath = ref('')
const gotFrame = ref(false)
const streamLatency = ref(null)
const inputHeard = ref(false)
const monitorHint = ref('')
let relay = null
let objectUrl = ''
let paintBusy = false
let pendingFrame = null
let canvasCtx = null
let cachedBox = null
let cachedBoxAt = 0
let moveRaf = 0
let moveQueued = null
let pingTimer = 0
let clickWatch = 0
const connectWait = ref(0)
let waitTimer = 0
let sessionAbort = null
let lastSyncedLocalSeq = 0
let lastRemoteWrittenSeq = 0

const access = ref({
  control: true,
  clipboard: true,
  files: true,
  audio: false,
  blankHost: false,
  blockInput: false,
})

const selected = computed(() => devices.value.find((d) => d.id === selectedId.value) || null)
const isThisPc = computed(() => {
  const ip = selected.value?.ipLocal
  if (!ip) return false
  if (consoleIp.value && ip === consoleIp.value) return true
  return consoleIps.value.includes(ip)
})
const live = computed(() => Boolean(session.value))
const pathLabel = computed(() => {
  if (!session.value) return 'menunggu session'
  const path = streamPath.value || 'relay'
  if (gotFrame.value) {
    const tag = path === 'lan' ? 'LAN langsung' : 'internet relay'
    if (streamLatency.value != null) return `${tag} · ${streamLatency.value} ms`
    return tag
  }
  if (streamStatus.value === 'live') return path === 'lan' ? 'LAN · menunggu frame' : 'relay · menunggu frame'
  return 'menghubungi...'
})

function hidePtr() {
  ptr.value = { ...ptr.value, on: false }
  if (ptrEl.value) ptrEl.value.style.display = 'none'
}

function closeRelay() {
  relay?.close()
  relay = null
  gotFrame.value = false
  streamStatus.value = ''
  streamPath.value = ''
  streamLatency.value = null
  hidePtr()
  cachedBox = null
  cachedBoxAt = 0
  canvasCtx = null
  inputHeard.value = false
  monitorHint.value = ''
  pendingFrame = null
  window.clearInterval(pingTimer)
  pingTimer = 0
  window.clearTimeout(clickWatch)
  clickWatch = 0
  if (moveRaf) {
    cancelAnimationFrame(moveRaf)
    moveRaf = 0
  }
  if (objectUrl) {
    URL.revokeObjectURL(objectUrl)
    objectUrl = ''
  }
}

async function flushPaint() {
  if (paintBusy) return
  paintBusy = true
  while (pendingFrame) {
    const job = pendingFrame
    pendingFrame = null
    try {
      const blob = new Blob([job.bytes], { type: 'image/jpeg' })
      const bmp = await createImageBitmap(blob)
      const canvas = canvasEl.value
      if (canvas) {
        let sizeChanged = false
        if (canvas.width !== bmp.width) {
          canvas.width = bmp.width
          sizeChanged = true
        }
        if (canvas.height !== bmp.height) {
          canvas.height = bmp.height
          sizeChanged = true
        }
        if (!canvasCtx || sizeChanged) {
          canvasCtx =
            canvas.getContext('2d', { alpha: false, desynchronized: true }) ||
            canvas.getContext('2d')
        }
        canvasCtx.drawImage(bmp, 0, 0)
        if (!gotFrame.value) {
          gotFrame.value = true
          nextTick(() => syncFrame())
        }
        syncFrame()
      }
      bmp.close()
      if (job.capturedAt > 0 && relay && session.value) {
        relay.send({ type: 'frame.ack', sessionId: session.value.id, t: job.capturedAt })
      }
    } catch {
      /* drop frame */
    }
  }
  paintBusy = false
}

function paintJpeg(bytes, capturedAt = 0) {
  pendingFrame = { bytes, capturedAt }
  flushPaint()
}

function handleIncomingClipboardMsg(msg) {
  if (msg?.type === 'clipboard.item' && msg.item) {
    if (msg.item.kind === 'empty') return true
    writeLocalClipboardItem(msg.item).then((newSeq) => {
      if (newSeq) {
        lastRemoteWrittenSeq = newSeq
        lastSyncedLocalSeq = newSeq
      }
      const label = msg.item.summary || msg.item.kind
      hint.value = `Disalin dari remote ke PC ini (${label}). Tekan Ctrl+V di PC kamu untuk tempel.`
    })
    return true
  }
  if (msg?.type === 'clipboard.text') {
    const text = String(msg.text || '')
    if (!text) return true
    writeLocalClipboardItem({ kind: 'text', text }).then((newSeq) => {
      if (newSeq) {
        lastRemoteWrittenSeq = newSeq
        lastSyncedLocalSeq = newSeq
      }
      hint.value = 'Teks dari remote sudah di clipboard PC ini. Ctrl+V di sini untuk tempel.'
    })
    return true
  }
  if (msg?.type === 'clipboard.ack') {
    hint.value = `Ditempel ke remote: ${msg.summary || 'berhasil'}.`
    return true
  }
  return false
}

function openRelay(ses) {
  closeRelay()
  readLocalClipboardItem().then((it) => {
    lastSyncedLocalSeq = it.seq || 0
  })
  const assembleChunk = createChunkAssembler((fullMsg) => {
    handleIncomingClipboardMsg(fullMsg)
  })
  relay = connectRelay(
    ses,
    {
      onPath(p) {
        streamPath.value = p
        if (p === 'lan') {
          hint.value = 'Jalur LAN langsung (seperti VNC). Klik dan ketik harus instan.'
        } else {
          hint.value =
            'Jalur internet lewat server. Lebih lambat dari VNC/AnyDesk P2P. BE harus drop JPEG lama + forward JSON input (BACKEND.md bagian 7).'
        }
      },
      onStatus(s) {
        streamStatus.value = s
        if (s === 'live') {
          window.clearInterval(pingTimer)
          pingTimer = window.setInterval(() => {
            relay?.send({ type: 'ping', t: Date.now() })
          }, 1000)
        }
        if (s === 'closed' && session.value) {
          hint.value = 'Koneksi putus. Coba Hubungkan lagi.'
        }
      },
      onJpeg: paintJpeg,
      onJson(msg) {
        if (assembleChunk(msg)) return
        if (handleIncomingClipboardMsg(msg)) return
        if (msg?.type === 'pong') {
          const sent = Number(msg.t)
          if (!Number.isFinite(sent) || sent < 1e12) return
          const rtt = Math.round(Date.now() - sent)
          if (rtt >= 0 && rtt < 5000) streamLatency.value = rtt
        }
        if (msg?.type === 'input.ack') {
          inputHeard.value = true
          if (hint.value.includes('klik tidak sampai')) hint.value = ''
        }
        if (msg?.type === 'agent.hello') {
          const n = Number(msg.monitors) || 0
          if (n > 1) {
            monitorHint.value = `${n} monitor · kursor 0–1 = semua layar`
          } else {
            monitorHint.value = ''
          }
        }
      },
      onError(msg) {
        hint.value = msg
      },
    },
    { lanIp: selected.value?.ipLocal, lanPort: selected.value?.lanPort, consoleIp: consoleIp.value },
  )
}

function syncFrame() {
  cachedBox = null
  cachedBoxAt = 0
  const stage = stageEl.value
  const frame = frameEl.value
  const canvas = canvasEl.value
  if (!stage || !frame || !canvas || !canvas.width || !canvas.height) return
  const sw = stage.clientWidth
  const sh = stage.clientHeight
  if (sw < 8 || sh < 8) return
  const fit = Math.min(sw / canvas.width, sh / canvas.height)
  const scale = Math.max(0.15, fit * Number(zoom.value || 1))
  const w = Math.max(2, Math.round(canvas.width * scale))
  const h = Math.max(2, Math.round(canvas.height * scale))
  if (frame.dataset.fw === String(w) && frame.dataset.fh === String(h)) return
  frame.dataset.fw = String(w)
  frame.dataset.fh = String(h)
  frame.style.width = `${w}px`
  frame.style.height = `${h}px`
}

function imageBox() {
  const frame = frameEl.value
  const canvas = canvasEl.value
  if (!frame || !canvas || !canvas.width || !canvas.height) return null
  const box = frame.getBoundingClientRect()
  if (!box.width || !box.height) return null
  return {
    box,
    left: box.left,
    top: box.top,
    w: box.width,
    h: box.height,
  }
}

function normPos(event) {
  const img = imageBox()
  if (!img || img.w < 1 || img.h < 1) return { x: 0, y: 0, inside: false }
  const inside =
    event.clientX >= img.left &&
    event.clientX <= img.left + img.w &&
    event.clientY >= img.top &&
    event.clientY <= img.top + img.h
  return {
    x: Math.min(1, Math.max(0, (event.clientX - img.left) / img.w)),
    y: Math.min(1, Math.max(0, (event.clientY - img.top) / img.h)),
    inside,
  }
}

function updatePtr(event) {
  const img = imageBox()
  if (!img || !gotFrame.value) {
    hidePtr()
    return
  }
  const inside =
    event.clientX >= img.left &&
    event.clientX <= img.left + img.w &&
    event.clientY >= img.top &&
    event.clientY <= img.top + img.h
  if (!inside) {
    hidePtr()
    return
  }
  const x = Math.min(img.w - 1, Math.max(0, event.clientX - img.left))
  const y = Math.min(img.h - 1, Math.max(0, event.clientY - img.top))
  ptr.value = { x, y, on: true }
  const el = ptrEl.value
  if (el) {
    if (el.style.display !== 'block') el.style.display = 'block'
    el.style.transform = `translate3d(${x}px, ${y}px, 0)`
  }
}

function onStageLeave(event) {
  const stage = stageEl.value
  const next = event.relatedTarget
  if (stage && next && typeof next === 'object' && 'nodeType' in next && stage.contains(next)) {
    return
  }
  hidePtr()
}

function sendInput(payload) {
  if (!relay) return
  if (String(payload.type || '').startsWith('input.') && !access.value.control) return
  relay.send(payload)
}

function isDeviceThisPc(d) {
  const ip = d?.ipLocal
  if (!ip) return false
  if (consoleIp.value && ip === consoleIp.value) return true
  return consoleIps.value.includes(ip)
}

function deviceLabel(d) {
  const pid = devicePartnerIdDisplay(d)
  const ip = d?.ipLocal ? ` · ${d.ipLocal}` : ''
  const self = isDeviceThisPc(d) ? ' · PC ini' : ''
  return `${d.name} (${pid})${ip} · ${statusLabel(d.status)}${self}`
}

function syncCredentialsFromSelected(fillPassword = false) {
  const dev = selected.value
  if (!dev) return
  partnerIdInput.value = devicePartnerIdDisplay(dev)
  if (fillPassword) {
    passwordInput.value = deviceAccessPassword(dev)
  }
}

function onPartnerIdInput(e) {
  error.value = ''
  const digits = cleanPartnerId(e.target.value)
  partnerIdInput.value = digits ? formatPartnerId(digits) : ''
  if (digits.length === 9) {
    const match = devices.value.find((d) => devicePartnerId(d) === digits)
    if (match && match.id !== selectedId.value) {
      selectedId.value = match.id
    }
  }
}

function fillSelectedPassword() {
  if (!selected.value) return
  passwordInput.value = deviceAccessPassword(selected.value)
  error.value = ''
}

function pickRemoteTarget(list) {
  const online = list.filter((d) => d.status && d.status !== 'offline')
  const pool = online.length ? online : list
  if (!pool.length) return ''
  const notSelf = pool.find((d) => !isDeviceThisPc(d))
  return (notSelf || pool[0]).id
}

async function loadConsoleIp() {
  try {
    const all = await listConsoleIpv4()
    if (Array.isArray(all) && all.length) {
      consoleIps.value = all
      consoleIp.value = all[0]
    }
    if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
      const { invoke } = await import('@tauri-apps/api/core')
      const ip = await invoke('local_ipv4')
      if (ip) {
        consoleIp.value = ip
        if (!consoleIps.value.includes(ip)) consoleIps.value.push(ip)
      }
    }
  } catch {
    /* browser / invoke belum siap */
  }
}

let unlistenOs = null
let osGrabOn = false

async function startOsGrab() {
  if (osGrabOn) return
  osGrabOn = true
  try {
    if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) {
      osGrabOn = false
      return
    }
    const { invoke } = await import('@tauri-apps/api/core')
    const { listen } = await import('@tauri-apps/api/event')
    await invoke('grab_os_keys')
    unlistenOs = await listen('os-key', (ev) => {
      const p = ev.payload || {}
      if (!session.value || !access.value.control) return
      sendInput({
        type: 'input.key',
        key: p.key || 'Meta',
        code: p.code || 'MetaLeft',
        down: Boolean(p.down),
        sessionId: session.value.id,
      })
    })
  } catch {
    osGrabOn = false
  }
}

async function stopOsGrab() {
  osGrabOn = false
  try {
    if (unlistenOs) {
      unlistenOs()
      unlistenOs = null
    }
    if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
      const { invoke } = await import('@tauri-apps/api/core')
      await invoke('ungrab_os_keys')
    }
  } catch {
    /* ignore */
  }
}

onMounted(async () => {
  startLive()
  await loadConsoleIp()
  if (!selectedId.value) {
    const first = pickRemoteTarget(devices.value, consoleIp.value)
    if (first) selectedId.value = first
  }
  document.addEventListener('fullscreenchange', onFsChange)
  window.addEventListener('resize', syncFrame)
  window.addEventListener('focus', onWinFocus)
  window.addEventListener('blur', onWinBlur)
})

onUnmounted(() => {
  document.removeEventListener('fullscreenchange', onFsChange)
  document.removeEventListener('keydown', onKey, true)
  document.removeEventListener('keyup', onKey, true)
  window.removeEventListener('resize', syncFrame)
  window.removeEventListener('focus', onWinFocus)
  window.removeEventListener('blur', onWinBlur)
  stopOsGrab()
  closeRelay()
})

watch(session, (s) => {
  document.removeEventListener('keydown', onKey, true)
  document.removeEventListener('keyup', onKey, true)
  if (s) {
    document.addEventListener('keydown', onKey, true)
    document.addEventListener('keyup', onKey, true)
    startOsGrab()
  } else {
    stopOsGrab()
  }
})

function onWinFocus() {
  if (session.value) startOsGrab()
}

function onWinBlur() {
  stopOsGrab()
}

watch(
  () => route.params.deviceId,
  (id) => {
    if (id) {
      selectedId.value = id
      syncCredentialsFromSelected(false)
    }
  },
)

watch(selectedId, () => {
  syncCredentialsFromSelected(false)
})

watch(devices, (list) => {
  if (!selectedId.value) {
    const first = pickRemoteTarget(list, consoleIp.value)
    if (first) selectedId.value = first
  }
  if (selected.value && !partnerIdInput.value) {
    syncCredentialsFromSelected(false)
  }
})

watch(zoom, () => {
  syncFrame()
})

function onFsChange() {
  isFullscreen.value = document.fullscreenElement === viewerEl.value
}

function sendKey(e, down) {
  sendInput({
    type: 'input.key',
    key: e.key,
    code: e.code,
    down,
    repeat: e.repeat,
    ctrlKey: e.ctrlKey || e.metaKey,
    altKey: e.altKey,
    shiftKey: e.shiftKey,
    metaKey: e.metaKey,
    sessionId: session.value.id,
  })
}

function onKey(e) {
  if (e.key === 'F11') {
    e.preventDefault()
    if (e.type === 'keydown') toggleFullscreen()
    return
  }
  if (!session.value || !access.value.control) return
  const tag = e.target && e.target.tagName
  if (tag && ['INPUT', 'TEXTAREA', 'SELECT'].includes(tag)) return
  if (e.isComposing) return
  if (e.key === 'Meta' || e.key === 'OS') {
    e.preventDefault()
    sendKey(e, e.type === 'keydown')
    return
  }
  const chord = (e.ctrlKey || e.metaKey) && !e.altKey
  if (chord && ['+', '=', '-', '_', '0'].includes(e.key)) return
  if (access.value.clipboard && chord && e.code === 'KeyC') {
    e.preventDefault()
    sendKey(e, e.type === 'keydown')
    if (e.type === 'keydown' && !e.repeat) copyFromRemote()
    return
  }
  if (access.value.clipboard && chord && e.code === 'KeyV') {
    e.preventDefault()
    if (e.type === 'keydown' && !e.repeat) {
      handleCtrlVPaste(e)
    }
    return
  }
  e.preventDefault()
  sendKey(e, e.type === 'keydown')
}

function resetLink() {
  sessionAbort = null
  connecting.value = false
  error.value = ''
  hint.value = ''
  session.value = null
  closeRelay()
}

async function connect() {
  error.value = ''
  hint.value = ''
  const digits = cleanPartnerId(partnerIdInput.value)
  if (digits.length === 9) {
    const match = devices.value.find((d) => devicePartnerId(d) === digits)
    if (!match) {
      error.value = `Partner ID ${formatPartnerId(digits)} tidak ditemukan.`
      return
    }
    selectedId.value = match.id
  }
  if (!selected.value) {
    error.value = 'Masukkan Partner ID atau pilih device terlebih dahulu.'
    return
  }
  const expectedId = devicePartnerId(selected.value)
  if (digits && digits !== expectedId) {
    error.value = `Partner ID tidak cocok dengan device ${selected.value.name}.`
    return
  }
  const enteredPw = String(passwordInput.value || '').trim()
  const expectedPw = deviceAccessPassword(selected.value)
  if (!enteredPw) {
    error.value = `Masukkan Password Partner untuk ID ${devicePartnerIdDisplay(selected.value)}.`
    return
  }
  if (enteredPw !== expectedPw) {
    error.value = 'Password Partner salah. Cek Password di jendela ZeroDesk Agent PC target (atau menu 02 Clients).'
    return
  }
  connecting.value = true
  connectWait.value = 0
  window.clearInterval(waitTimer)
  waitTimer = window.setInterval(() => {
    connectWait.value += 1
  }, 1000)
  session.value = null
  closeRelay()
  sessionAbort = new AbortController()
  try {
    session.value = await createSession(selected.value.id, {
      quality: quality.value,
      access: { ...access.value },
      partnerId: expectedId,
      password: enteredPw,
      signal: sessionAbort.signal,
    })
    await nextTick()
    openRelay(session.value)
    const targetIp = selected.value?.ipLocal
    if (isThisPc.value) {
      hint.value = 'Ini PC console (Fikri). Boleh di-remote — kamu akan lihat layar sendiri. Untuk mesin kantor pilih DESKTOP di dropdown.'
    } else if (targetIp && consoleIp.value && !sameIpv4Subnet(targetIp, consoleIp.value)) {
      hint.value = `Beda jaringan lokal (console ${consoleIp.value} → client ${targetIp}). Langsung internet relay, skip LAN.`
    } else if (targetIp) {
      hint.value = `Mencoba LAN ${targetIp}:${selected.value.lanPort || 17443} dulu, lalu internet kalau tidak nyambung.`
    } else {
      hint.value = 'Session hidup lewat internet relay.'
    }
    await refreshLive().catch(() => {})
  } catch (err) {
    if (err.code === 'ABORTED') return
    error.value = err.message || 'Gagal memulai session.'
  } finally {
    window.clearInterval(waitTimer)
    waitTimer = 0
    connecting.value = false
    sessionAbort = null
  }
}

function cancelConnect() {
  connecting.value = false
  window.clearInterval(waitTimer)
  waitTimer = 0
  hint.value = 'Dibatalkan.'
  sessionAbort = null
}

async function disconnect() {
  const id = session.value?.id
  if (id) {
    await endSession(id).catch(() => {})
  }
  if (document.fullscreenElement) {
    await document.exitFullscreen().catch(() => {})
  }
  resetLink()
}

async function toggleFullscreen() {
  const el = viewerEl.value
  if (!el) return
  try {
    if (document.fullscreenElement) await document.exitFullscreen()
    else await el.requestFullscreen()
  } catch (err) {
    hint.value = err.message || 'Fullscreen ditolak sistem.'
  }
}

function needLive() {
  if (!live.value) {
    hint.value = 'Hubungkan dulu. Fitur ini jalan setelah layar agent masuk.'
    return false
  }
  return true
}

function sendCad() {
  if (!needLive() || !access.value.control) return
  sendInput({ type: 'input.cad', sessionId: session.value?.id })
  hint.value = 'Ctrl+Alt+Del dikirim ke agent.'
}

function sendWin() {
  if (!needLive() || !access.value.control) return
  sendInput({ type: 'input.win', sessionId: session.value?.id })
  hint.value = 'Tombol Windows dikirim ke PC remote.'
}

function pickFile() {
  if (!needLive() || !access.value.files) return
  fileInput.value?.click()
}

async function onFilePicked(e) {
  const files = e.target.files
  if (!files || !files.length || !relay || !session.value) {
    e.target.value = ''
    return
  }
  hint.value = 'Mengirim file ke clipboard PC remote…'
  try {
    const item = await filesToClipboardItem(files)
    e.target.value = ''
    if (!item) return
    sendChunkedJson((pkt) => relay?.send(pkt), {
      type: 'clipboard.sync',
      sessionId: session.value.id,
      item,
      autoPaste: true,
    })
    hint.value = `File (${item.summary}) dikirim ke PC remote & ditempel.`
  } catch (err) {
    e.target.value = ''
    hint.value = err?.message || 'Gagal mengirim file.'
  }
}

function onPointer(event, down) {
  if (!session.value) return
  updatePtr(event)
  const { x, y, inside } = normPos(event)
  if (!inside) return
  event.preventDefault()
  stageEl.value?.focus()
  if (isThisPc.value && !allowSelfControl.value) return
  sendInput({
    type: 'input.mouse',
    x,
    y,
    button: event.button,
    down,
    sessionId: session.value.id,
  })
  if (down && !inputHeard.value) {
    window.clearTimeout(clickWatch)
    clickWatch = window.setTimeout(() => {
      if (!inputHeard.value && session.value) {
        hint.value =
          'Layar hidup tapi klik tidak sampai agent. BE harus forward JSON console→agent (input.mouse / input.key). Lihat BACKEND.md bagian 7.'
      }
    }, 1600)
  }
}

function onMove(event) {
  if (!session.value) return
  updatePtr(event)
  if (isThisPc.value && !allowSelfControl.value) return
  moveQueued = event
  if (!moveRaf) {
    moveRaf = requestAnimationFrame(() => {
      moveRaf = 0
      const ev = moveQueued
      moveQueued = null
      if (!ev) return
      const { x, y, inside } = normPos(ev)
      if (!inside) return
      sendInput({ type: 'input.move', x, y, sessionId: session.value.id })
    })
  }
}

function onWheel(event) {
  if (event.ctrlKey || event.metaKey) return
  if (!session.value) return
  event.preventDefault()
  const { x, y } = normPos(event)
  sendInput({ type: 'input.wheel', x, y, deltaY: event.deltaY, sessionId: session.value.id })
}

function copyFromRemote() {
  window.setTimeout(() => {
    relay?.send({ type: 'clipboard.get', sessionId: session.value?.id })
  }, 180)
  hint.value = 'Menyalin dari remote (teks / gambar / file)…'
}

async function handleCtrlVPaste(keyEvent) {
  if (!relay || !session.value) return
  const item = await readLocalClipboardItem()
  const localChanged =
    item &&
    item.kind !== 'empty' &&
    item.seq &&
    item.seq !== lastSyncedLocalSeq &&
    item.seq !== lastRemoteWrittenSeq

  if (localChanged) {
    lastSyncedLocalSeq = item.seq
    hint.value = `Menempel ${item.summary || item.kind} dari PC ini ke remote…`
    sendChunkedJson((pkt) => relay?.send(pkt), {
      type: 'clipboard.sync',
      sessionId: session.value.id,
      item,
      autoPaste: true,
    })
  } else {
    sendKey(keyEvent, true)
    sendKey(keyEvent, false)
  }
}

async function pasteToRemote() {
  if (!relay || !session.value) return
  const item = await readLocalClipboardItem()
  if (!item || item.kind === 'empty') {
    hint.value = 'Clipboard PC ini kosong.'
    return
  }
  lastSyncedLocalSeq = item.seq || lastSyncedLocalSeq
  hint.value = `Menempel ${item.summary || item.kind} ke remote…`
  sendChunkedJson((pkt) => relay?.send(pkt), {
    type: 'clipboard.sync',
    sessionId: session.value.id,
    item,
    autoPaste: true,
  })
}

async function copyClipboard() {
  if (!needLive() || !access.value.clipboard) return
  await pasteToRemote()
}
</script>

<template>
  <div class="remote-page">
    <div class="workspace-header" :style="{ zoom: zoom }">
      <h2 class="workspace-title">Remote Session</h2>
      <p class="workspace-desc">
        Klik layar remote dulu. Ctrl+C / Ctrl+V copy-paste. Ctrl+E dan shortcut lain ikut ke remote.
        Tombol Windows fisik ditahan di PC ini selama session (atau klik WIN di bar). Ctrl + / − zoom layar. Dual monitor tampil semua layar.
      </p>
    </div>

    <div class="remote-grid">
      <aside class="panel" :style="{ zoom: zoom }">
        <h3>Control a Remote PC</h3>
        <div class="field" style="margin-bottom: 10px">
          <label>Partner ID</label>
          <input
            :value="partnerIdInput"
            class="modern-input mono"
            placeholder="119 905 635"
            maxlength="11"
            :disabled="connecting || !!session"
            @input="onPartnerIdInput"
            @keydown.enter.prevent="connect"
          />
        </div>
        <div class="field" style="margin-bottom: 12px">
          <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 4px">
            <label style="margin: 0">Password</label>
            <button
              v-if="selected && !session"
              type="button"
              class="text-link"
              style="background: none; border: 0; padding: 0; font-size: 0.72rem; cursor: pointer"
              title="Isi password paten client ini"
              @click="fillSelectedPassword"
            >
              Isi otomatis
            </button>
          </div>
          <input
            v-model="passwordInput"
            class="modern-input mono"
            type="text"
            placeholder="Masukkan password partner"
            :disabled="connecting || !!session"
            @keydown.enter.prevent="connect"
          />
        </div>

        <div class="field" style="margin-bottom: 12px">
          <label>Atau pilih Device</label>
          <select v-model="selectedId" class="modern-select" :disabled="connecting || session" @change="resetLink">
            <option v-if="!devices.length" value="">Belum ada agent</option>
            <option v-for="d in devices" :key="d.id" :value="d.id">
              {{ deviceLabel(d) }}
            </option>
          </select>
        </div>

        <div v-if="selected" class="detail-grid" style="margin-bottom: 16px">
          <div class="kv"><b>Partner ID</b><span class="mono">{{ devicePartnerIdDisplay(selected) }}</span></div>
          <div class="kv"><b>OS</b><OsIcon :os="selected.os" :size="20" /></div>
          <div class="kv"><b>User</b>{{ selected.userName }}</div>
          <div class="kv"><b>MAC</b><span class="mono">{{ formatMac(selected.macAddress) }}</span></div>
          <div class="kv"><b>IP lokal</b><span class="mono">{{ selected.ipLocal || '—' }}{{ isThisPc ? ' · PC ini' : '' }}</span></div>
          <div class="kv"><b>Latency</b>{{ streamLatency != null ? streamLatency + ' ms' : '—' }}</div>
        </div>

        <p class="access-label">Quality</p>
        <div class="mode-stack" style="margin-bottom: 16px">
          <button
            v-for="q in ['auto', 'high', 'medium', 'low']"
            :key="q"
            type="button"
            class="mode-card"
            :class="{ active: quality === q }"
            :disabled="!!session"
            @click="quality = q"
          >
            <span class="mode-name">Quality {{ q }}</span>
          </button>
        </div>

        <p class="access-label">Full access</p>
        <div class="access-list">
          <label class="switch-row">
            <span>Mouse & keyboard</span>
            <span class="switch"><input v-model="access.control" type="checkbox" /><i class="slider"></i></span>
          </label>
          <label class="switch-row">
            <span>Clipboard copy-paste</span>
            <span class="switch"><input v-model="access.clipboard" type="checkbox" /><i class="slider"></i></span>
          </label>
          <label class="switch-row">
            <span>Transfer file</span>
            <span class="switch"><input v-model="access.files" type="checkbox" /><i class="slider"></i></span>
          </label>
          <label class="switch-row">
            <span>Audio remote</span>
            <span class="switch"><input v-model="access.audio" type="checkbox" /><i class="slider"></i></span>
          </label>
          <label class="switch-row">
            <span>Blank layar host</span>
            <span class="switch"><input v-model="access.blankHost" type="checkbox" /><i class="slider"></i></span>
          </label>
          <label class="switch-row">
            <span>Kunci input host</span>
            <span class="switch"><input v-model="access.blockInput" type="checkbox" /><i class="slider"></i></span>
          </label>
        </div>

        <p v-if="error" class="form-error" style="margin-bottom: 12px">{{ error }}</p>
        <p v-if="hint" class="muted" style="margin-bottom: 12px">{{ hint }}</p>

        <button
          v-if="connecting"
          class="btn btn--pink btn-block"
          type="button"
          @click="cancelConnect"
        >
          Batal ({{ connectWait }}s)
        </button>
        <button
          v-else-if="!session"
          class="btn btn--pink btn-block"
          type="button"
          :disabled="!selected || selected.status === 'offline'"
          @click="connect"
        >
          Hubungkan →
        </button>
        <button v-else class="btn btn--pink btn-block" type="button" @click="disconnect">Tutup session</button>
      </aside>

      <div ref="viewerEl" class="viewer" :class="{ 'is-fs': isFullscreen }">
        <div class="viewer__bar">
          <span>{{ selected?.name || 'Tidak ada target' }} — {{ session ? 'SESSION' : 'STANDBY' }}{{ monitorHint ? ` · ${monitorHint}` : '' }}</span>
          <div class="viewer__tools">
            <span class="viewer__path">{{ pathLabel }}</span>
            <button type="button" title="Ctrl+Alt+Del" :disabled="!live || !access.control" @click="sendCad">CAD</button>
            <button type="button" title="Kirim tombol Windows ke remote" :disabled="!live || !access.control" @click="sendWin">WIN</button>
            <button type="button" title="Kirim file ke PC" :disabled="!live || !access.files" @click="pickFile">File</button>
            <button type="button" title="Tempel clipboard PC ini ke remote (Ctrl+V)" :disabled="!live || !access.clipboard" @click="copyClipboard">Paste</button>
            <button type="button" :title="isFullscreen ? 'Keluar fullscreen (Esc / F11)' : 'Fullscreen layar (F11)'" @click="toggleFullscreen">
              {{ isFullscreen ? 'Keluar' : 'Full' }}
            </button>
          </div>
        </div>
        <input ref="fileInput" class="sr-only" type="file" multiple @change="onFilePicked" />
        <span v-if="session" class="live-tag">SESSION</span>
        <div
          ref="stageEl"
          class="fake-desktop"
          :class="{ 'is-live': gotFrame }"
          tabindex="0"
          @mouseleave="onStageLeave"
          @mousedown="onPointer($event, true)"
          @mouseup="onPointer($event, false)"
          @mousemove="onMove"
          @wheel="onWheel"
          @contextmenu.prevent
        >
          <div
            v-show="gotFrame"
            ref="frameEl"
            class="viewer__frame"
          >
            <canvas
              ref="canvasEl"
              class="viewer__canvas"
            ></canvas>
            <div class="viewer__hit" aria-hidden="true"></div>
            <div
              v-show="gotFrame && ptr.on"
              ref="ptrEl"
              class="viewer__ptr"
              :style="{ transform: `translate3d(${ptr.x}px, ${ptr.y}px, 0)` }"
            >
              <svg viewBox="0 0 24 32" aria-hidden="true">
                <path fill="#B9F73E" stroke="#111" stroke-width="1.6" d="M1.2 1.2 L1.2 26.5 L7.2 21.2 L12.6 31 L16.4 29.2 L11 19.4 L21.8 19.4 Z" />
              </svg>
            </div>
          </div>
          <div v-if="session && !gotFrame" class="fake-window">
            <header>{{ session.id }}</header>
            <p>
              Session tercatat. Menunggu frame dari agent v0.3 lewat
              <code>wss://…/relay</code>.
              BE harus: (1) sisipkan session aktif di response heartbeat,
              (2) forward binary JPEG agent → console. Lihat BACKEND.md bagian 7.
            </p>
            <p v-if="session.relayUrl" class="muted">Relay: {{ session.relayUrl }}</p>
          </div>
        </div>
        <div v-if="!gotFrame" class="scanlines"></div>
        <div v-if="!session" class="connect-overlay" :style="{ zoom: zoom }">
          <div style="width: min(420px, 92%)">
            <h3>{{ connecting ? 'Membuat session' : 'Menunggu operator' }}</h3>
            <p>
              {{
                connecting
                  ? `POST /sessions… ${connectWait}s. Server harus 201 + id + relayUrl di bawah 1 detik.`
                  : selected?.status === 'offline'
                    ? 'Device offline. Di Task Manager harus ada 2 proses ZerologicAgent: SYSTEM (service) + user login (--desktop). UAC Not allowed/Disabled itu normal.'
                    : 'Pilih device online di kiri (bukan yang bertanda PC ini), lalu Hubungkan.'
              }}
            </p>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

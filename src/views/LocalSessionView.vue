<script setup>
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import { invoke } from '@tauri-apps/api/core'
import { WebviewWindow } from '@tauri-apps/api/webviewWindow'
import { readLocalClipboardItem, writeLocalClipboardItem } from '../api/clipboard'
import { isLocalVncApp, startLocalVnc, stopLocalVnc } from '../api/localVnc'
import { useAuth } from '../stores/auth'
import { useLocalAudit } from '../stores/localAudit'
import { useLocalSites } from '../stores/localSites'

const route = useRoute()
const { companies } = useLocalSites()
const { user } = useAuth()
const { addEvent, startSession, endSession } = useLocalAudit()
const error = ref('')
const status = ref('Menghubungi TightVNC…')
const isFullscreen = ref(false)
const screenEl = ref(null)
const viewerEl = ref(null)
let rfb = null
let proxyId = null
let closed = false
let sessionId = null
let lastSyncedSeq = 0
let lastRemoteWrittenSeq = 0

function makeFallbackArrowCursor() {
  const rows = [
    'X...............',
    'XX..............',
    'XOX.............',
    'XOOX............',
    'XOOOX...........',
    'XOOOOX..........',
    'XOOOOOX.........',
    'XOOOOOOX........',
    'XOOOOOOOX.......',
    'XOOOOOOOOX......',
    'XOOOOOOOOOX.....',
    'XOOOOOOOOOOX....',
    'XOOOOOOXXXXX....',
    'XOOOXOOX........',
    'XOOX.XOOX.......',
    'XOX..XOOX.......',
    'XX....XOOX......',
    'X.....XOOX......',
    '.......XX.......',
  ]
  const h = rows.length
  const w = rows[0].length
  const rgba = new Uint8Array(w * h * 4)
  for (let y = 0; y < h; y += 1) {
    const row = rows[y]
    for (let x = 0; x < w; x += 1) {
      const ch = row[x]
      const i = (y * w + x) * 4
      if (ch === 'X') {
        rgba[i] = 15
        rgba[i + 1] = 15
        rgba[i + 2] = 15
        rgba[i + 3] = 255
      } else if (ch === 'O') {
        rgba[i] = 185
        rgba[i + 1] = 247
        rgba[i + 2] = 62
        rgba[i + 3] = 255
      }
    }
  }
  return { rgbaPixels: rgba, w, h, hotx: 0, hoty: 0 }
}

const pcId = computed(() => decodeURIComponent(String(route.params.pcId || '')))
const found = computed(() => {
  for (const company of companies.value) {
    const pc = company.pcs.find((p) => p.id === pcId.value)
    if (pc) return { company, pc }
  }
  return null
})

async function grabKeys(on) {
  if (!isLocalVncApp()) return
  try {
    await invoke(on ? 'grab_os_keys' : 'ungrab_os_keys')
  } catch {
    /* ignore */
  }
}

async function teardown() {
  if (closed) return
  closed = true
  if (sessionId) {
    endSession(sessionId)
    sessionId = null
  }
  try {
    rfb?.disconnect()
  } catch {
    /* ignore */
  }
  rfb = null
  await stopLocalVnc(proxyId)
  proxyId = null
  await grabKeys(false)
}

async function connect() {
  error.value = ''
  const row = found.value
  if (!row) {
    error.value = 'PC tidak ada di daftar local console ini.'
    return
  }
  if (!isLocalVncApp()) {
    error.value = 'Buka dari aplikasi desktop Zerologic.'
    return
  }
  status.value = `Menghubungi ${row.pc.ip}:${row.pc.port}…`
  try {
    const started = await startLocalVnc(row.pc.ip, row.pc.port)
    if (closed) {
      await stopLocalVnc(started.id)
      return
    }
    proxyId = started.id
    await nextTick()
    const { default: RFB } = await import('@novnc/novnc')
    const arrow = makeFallbackArrowCursor()
    if (RFB.cursors) {
      RFB.cursors.dot = arrow
      RFB.cursors.none = arrow
    }
    const target = screenEl.value
    if (!target) throw new Error('Layar viewer belum siap.')
    target.innerHTML = ''
    const initClip = await readLocalClipboardItem({ onlyText: true })
    lastSyncedSeq = initClip.seq || 0
    rfb = new RFB(target, started.wsUrl, {
      credentials: row.pc.password ? { password: row.pc.password } : undefined,
      shared: true,
    })
    rfb._shouldShowDotCursor = function () {
      const img = this._cursorImage
      if (!img || !img.rgbaPixels || !img.w || !img.h) return true
      let opaque = 0
      for (let i = 3; i < img.rgbaPixels.length; i += 4) {
        if (img.rgbaPixels[i] > 32) {
          opaque += 1
          if (opaque >= 16) return false
        }
      }
      return true
    }
    rfb.showDotCursor = true
    rfb.scaleViewport = true
    rfb.resizeSession = false
    rfb.addEventListener('credentialsrequired', () => {
      rfb?.sendCredentials({ password: row.pc.password || '' })
    })
    rfb.addEventListener('connect', () => {
      status.value = `LAN ${row.pc.ip}:${row.pc.port} · Ctrl+C/V clipboard`
      grabKeys(true)
      if (!sessionId) {
        sessionId = startSession({
          pcId: row.pc.id,
          pcName: row.pc.name,
          companyName: row.company.name,
          operator: user.value?.name || user.value?.username || 'Superadmin',
          ip: `${row.pc.ip}:${row.pc.port}`,
        })
      }
    })
    rfb.addEventListener('clipboard', (ev) => {
      const text = ev?.detail?.text
      if (typeof text === 'string' && text) {
        writeLocalClipboard(text)
      }
    })
    rfb.addEventListener('disconnect', (ev) => {
      if (closed || ev?.detail?.clean) return
      error.value = 'TightVNC terputus.'
    })
  } catch (err) {
    error.value = err.message || 'Gagal konek TightVNC.'
    addEvent({
      type: 'connect_fail',
      text: `Gagal konek TightVNC ${row?.pc?.name || pcId.value}: ${error.value}`,
      pcName: row?.pc?.name || '',
      companyName: row?.company?.name || '',
      operator: user.value?.name || user.value?.username || 'Superadmin',
    })
  }
}

async function toggleFullscreen() {
  const el = viewerEl.value
  if (!el) return
  try {
    if (document.fullscreenElement) await document.exitFullscreen()
    else await el.requestFullscreen()
  } catch (err) {
    error.value = err.message || 'Fullscreen ditolak.'
  }
}

async function writeLocalClipboard(text) {
  const newSeq = await writeLocalClipboardItem({ kind: 'text', text: text || '' })
  if (newSeq) {
    lastRemoteWrittenSeq = newSeq
    lastSyncedSeq = newSeq
  }
}

function sendCtrlV() {
  if (!rfb) return
  rfb.sendKey(0xffe3, 'ControlLeft', true)
  rfb.sendKey(0x0076, 'KeyV', true)
  rfb.sendKey(0x0076, 'KeyV', false)
  rfb.sendKey(0xffe3, 'ControlLeft', false)
}

async function pasteLocalToRemote() {
  if (!rfb) return
  const item = await readLocalClipboardItem({ onlyText: true })
  if (item.kind === 'text' && item.text) {
    lastSyncedSeq = item.seq || lastSyncedSeq
    rfb.clipboardPasteFrom(item.text)
    window.setTimeout(sendCtrlV, 60)
  } else {
    sendCtrlV()
  }
}

async function syncLocalClipOnFocus() {
  if (closed || !rfb) return
  const item = await readLocalClipboardItem({ onlyText: true })
  if (
    item.kind === 'text' &&
    item.text &&
    item.seq &&
    item.seq !== lastSyncedSeq &&
    item.seq !== lastRemoteWrittenSeq
  ) {
    lastSyncedSeq = item.seq
    rfb.clipboardPasteFrom(item.text)
  }
}

function onClipKey(e) {
  if (closed || !rfb) return
  const chord = (e.ctrlKey || e.metaKey) && !e.altKey
  if (!chord || e.code !== 'KeyV' || e.type !== 'keydown' || e.repeat) return
  syncLocalClipOnFocus()
}

function onFs() {
  isFullscreen.value = Boolean(document.fullscreenElement)
}

async function closeWindow() {
  await teardown()
  try {
    await WebviewWindow.getCurrent().close()
  } catch {
    window.close()
  }
}

onMounted(() => {
  document.addEventListener('fullscreenchange', onFs)
  window.addEventListener('keydown', onClipKey, true)
  window.addEventListener('focus', syncLocalClipOnFocus)
  document.title = found.value
    ? `${found.value.company.name} · ${found.value.pc.name}`
    : 'Local TightVNC'
  connect()
})

onUnmounted(() => {
  document.removeEventListener('fullscreenchange', onFs)
  window.removeEventListener('keydown', onClipKey, true)
  window.removeEventListener('focus', syncLocalClipOnFocus)
  teardown()
})
</script>

<template>
  <div class="local-pop">
    <header class="local-pop__bar">
      <strong>{{ found ? `${found.company.name} · ${found.pc.name}` : 'Local' }}</strong>
      <span class="muted">{{ status }}</span>
      <span class="local-pop__grow"></span>
      <button class="btn btn--sm" type="button" @click="pasteLocalToRemote">Paste</button>
      <button class="btn btn--sm" type="button" @click="toggleFullscreen">
        {{ isFullscreen ? 'Keluar layar penuh' : 'Layar penuh' }}
      </button>
      <button class="btn btn--sm btn--pink" type="button" @click="closeWindow">Tutup</button>
    </header>
    <p v-if="error" class="form-error">{{ error }}</p>
    <div ref="viewerEl" class="local-viewer local-pop__view">
      <div ref="screenEl" class="local-screen" tabindex="0"></div>
    </div>
  </div>
</template>

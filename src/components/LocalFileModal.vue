<script setup>
import { computed, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const props = defineProps({
  pc: { type: Object, required: true },
  companyName: { type: String, default: '' },
})

const emit = defineEmits(['close', 'update-creds', 'audit'])

const loading = ref(false)
const busy = ref(false)
const error = ref('')
const notice = ref('')
const mode = ref('')
const needAuth = ref(false)
const needVncAuth = ref(false)
const winUser = ref(props.pc?.winUser || '')
const winPassword = ref(props.pc?.winPassword || '')
const vncPassword = ref(props.pc?.password || '')

const disks = ref([])
const currentPath = ref('')
const pathInput = ref('')
const parentPath = ref('')
const entries = ref([])
const filterQ = ref('')

const showMkdir = ref(false)
const newDirName = ref('')

const renamingPath = ref('')
const renameValue = ref('')

const editorOpen = ref(false)
const editorPath = ref('')
const editorText = ref('')
const editorIsNew = ref(false)
const newFileName = ref('')

const confirmDeleteItem = ref(null)
const uploadInput = ref(null)

const filteredEntries = computed(() => {
  const q = filterQ.value.trim().toLowerCase()
  if (!q) return entries.value
  return entries.value.filter((e) => String(e.name || '').toLowerCase().includes(q))
})

function joinRemotePath(base, name) {
  const b = String(base || '').trim()
  const n = String(name || '').trim().replace(/^[/\\]+/, '')
  if (!b) return n
  const sep = b.startsWith('/') ? '/' : '\\'
  return b.endsWith(sep) ? `${b}${n}` : `${b}${sep}${n}`
}

function formatSize(bytes) {
  const n = Number(bytes)
  if (!Number.isFinite(n) || n <= 0) return '—'
  if (n < 1024) return `${n} B`
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`
  if (n < 1024 * 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`
  return `${(n / (1024 * 1024 * 1024)).toFixed(1)} GB`
}

function formatDate(ms) {
  const n = Number(ms)
  if (!n || n <= 0) return '—'
  try {
    return new Date(n).toLocaleString('id-ID', {
      day: '2-digit',
      month: 'short',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    })
  } catch {
    return '—'
  }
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

function base64ToUint8Array(b64) {
  const bin = atob(b64)
  const out = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i += 1) {
    out[i] = bin.charCodeAt(i)
  }
  return out
}

async function callFs(req) {
  return invoke('local_fs_op', {
    host: String(props.pc.ip),
    user: winUser.value ? String(winUser.value) : null,
    password: winPassword.value ? String(winPassword.value) : null,
    vncPort: Number(props.pc?.port) || 5900,
    vncPassword: vncPassword.value ? String(vncPassword.value) : null,
    req,
  })
}

async function loadDisksAndRoot() {
  loading.value = true
  error.value = ''
  notice.value = ''
  needAuth.value = false
  needVncAuth.value = false
  try {
    const res = await callFs({ action: 'disks' })
    if (res?.mode) mode.value = res.mode
    if (!res?.ok) {
      needAuth.value = Boolean(res?.needAuth)
      needVncAuth.value = Boolean(res?.needVncAuth)
      error.value = res?.error || 'Gagal memuat daftar disk.'
      disks.value = []
      entries.value = []
      return
    }
    disks.value = Array.isArray(res.disks) ? res.disks : []
    if (disks.value.length) {
      await openDir(disks.value[0].path)
    } else {
      await openDir('C:\\')
    }
  } catch (err) {
    error.value = err?.message || String(err)
  } finally {
    loading.value = false
  }
}

async function openDir(targetPath) {
  loading.value = true
  error.value = ''
  notice.value = ''
  renamingPath.value = ''
  try {
    const res = await callFs({ action: 'list', path: String(targetPath || '') })
    if (res?.mode) mode.value = res.mode
    if (!res?.ok) {
      if (res?.needAuth) needAuth.value = true
      if (res?.needVncAuth) needVncAuth.value = true
      error.value = res?.error || `Gagal membuka ${targetPath}`
      return
    }
    needAuth.value = false
    needVncAuth.value = false
    currentPath.value = res.path || targetPath
    pathInput.value = currentPath.value
    parentPath.value = res.parent || ''
    entries.value = Array.isArray(res.entries) ? res.entries : []
  } catch (err) {
    error.value = err?.message || String(err)
  } finally {
    loading.value = false
  }
}

async function submitCreds() {
  emit('update-creds', {
    winUser: winUser.value.trim(),
    winPassword: winPassword.value,
    password: vncPassword.value,
  })
  await loadDisksAndRoot()
}

function goUp() {
  if (parentPath.value) {
    openDir(parentPath.value)
  }
}

function goPathInput() {
  if (pathInput.value.trim()) {
    openDir(pathInput.value.trim())
  }
}

async function createFolder() {
  const name = newDirName.value.trim()
  if (!name) return
  busy.value = true
  error.value = ''
  try {
    const full = joinRemotePath(currentPath.value, name)
    const res = await callFs({ action: 'mkdir', path: full })
    if (!res?.ok) {
      error.value = res?.error || 'Gagal membuat folder.'
      return
    }
    newDirName.value = ''
    showMkdir.value = false
    notice.value = `Folder "${name}" dibuat.`
    emit('audit', `Buat folder ${full} di ${props.pc.name}`)
    await openDir(currentPath.value)
  } catch (err) {
    error.value = err?.message || String(err)
  } finally {
    busy.value = false
  }
}

function startNewTextFile() {
  editorIsNew.value = true
  newFileName.value = 'catatan.txt'
  editorPath.value = ''
  editorText.value = ''
  editorOpen.value = true
  error.value = ''
}

async function openTextEditor(entry) {
  busy.value = true
  error.value = ''
  try {
    const res = await callFs({ action: 'read_text', path: entry.path })
    if (!res?.ok) {
      error.value = res?.error || 'Gagal membuka file teks.'
      return
    }
    editorIsNew.value = false
    editorPath.value = entry.path
    editorText.value = res.text || ''
    editorOpen.value = true
  } catch (err) {
    error.value = err?.message || String(err)
  } finally {
    busy.value = false
  }
}

async function saveTextEditor() {
  const target = editorIsNew.value
    ? joinRemotePath(currentPath.value, newFileName.value.trim() || 'file.txt')
    : editorPath.value
  if (!target) return
  busy.value = true
  error.value = ''
  try {
    const res = await callFs({
      action: 'write_text',
      path: target,
      text: editorText.value,
    })
    if (!res?.ok) {
      error.value = res?.error || 'Gagal menyimpan file.'
      return
    }
    editorOpen.value = false
    notice.value = `File disimpan: ${target}`
    emit('audit', `Simpan file ${target} di ${props.pc.name}`)
    await openDir(currentPath.value)
  } catch (err) {
    error.value = err?.message || String(err)
  } finally {
    busy.value = false
  }
}

function triggerUpload() {
  uploadInput.value?.click()
}

async function onUploadPicked(ev) {
  const files = Array.from(ev.target.files || [])
  ev.target.value = ''
  if (!files.length) return
  busy.value = true
  error.value = ''
  try {
    for (const file of files) {
      notice.value = `Mengunggah ${file.name}…`
      const buf = await file.arrayBuffer()
      const dataB64 = arrayBufferToBase64(buf)
      const dest = joinRemotePath(currentPath.value, file.name)
      const res = await callFs({
        action: 'upload',
        path: dest,
        dataB64,
      })
      if (!res?.ok) {
        throw new Error(res?.error || `Gagal upload ${file.name}`)
      }
      emit('audit', `Upload file ${dest} ke ${props.pc.name}`)
    }
    notice.value = `${files.length} file berhasil diunggah ke ${currentPath.value}`
    await openDir(currentPath.value)
  } catch (err) {
    error.value = err?.message || String(err)
  } finally {
    busy.value = false
  }
}

async function downloadEntry(entry) {
  if (entry.isDir) return
  busy.value = true
  error.value = ''
  notice.value = `Mengunduh ${entry.name}…`
  try {
    const res = await callFs({ action: 'download', path: entry.path })
    if (!res?.ok || !res.dataB64) {
      error.value = res?.error || 'Gagal mengunduh file.'
      notice.value = ''
      return
    }
    const bytes = Array.from(base64ToUint8Array(res.dataB64))
    const saved = await invoke('save_download', {
      defaultName: res.name || entry.name,
      data: bytes,
    })
    notice.value = `Tersimpan di PC ini: ${saved}`
    emit('audit', `Unduh file ${entry.path} dari ${props.pc.name}`)
  } catch (err) {
    const msg = String(err?.message || err || '')
    if (!msg.includes('Dibatalkan')) {
      error.value = msg
    } else {
      notice.value = ''
    }
  } finally {
    busy.value = false
  }
}

function startRename(entry) {
  renamingPath.value = entry.path
  renameValue.value = entry.name
  error.value = ''
}

function cancelRename() {
  renamingPath.value = ''
  renameValue.value = ''
}

async function saveRename(entry) {
  const nextName = renameValue.value.trim()
  if (!nextName || nextName === entry.name) {
    cancelRename()
    return
  }
  busy.value = true
  error.value = ''
  try {
    const newPath = joinRemotePath(currentPath.value, nextName)
    const res = await callFs({
      action: 'rename',
      path: entry.path,
      newPath,
    })
    if (!res?.ok) {
      error.value = res?.error || 'Gagal mengubah nama.'
      return
    }
    cancelRename()
    notice.value = `Diubah menjadi "${nextName}".`
    emit('audit', `Rename ${entry.name} → ${nextName} di ${props.pc.name}`)
    await openDir(currentPath.value)
  } catch (err) {
    error.value = err?.message || String(err)
  } finally {
    busy.value = false
  }
}

function askDelete(entry) {
  confirmDeleteItem.value = entry
  error.value = ''
}

async function confirmDelete() {
  const entry = confirmDeleteItem.value
  if (!entry) return
  busy.value = true
  error.value = ''
  try {
    const res = await callFs({ action: 'delete', path: entry.path })
    if (!res?.ok) {
      error.value = res?.error || 'Gagal menghapus.'
      return
    }
    confirmDeleteItem.value = null
    notice.value = `"${entry.name}" dihapus.`
    emit('audit', `Hapus ${entry.path} di ${props.pc.name}`)
    await openDir(currentPath.value)
  } catch (err) {
    error.value = err?.message || String(err)
  } finally {
    busy.value = false
  }
}

watch(
  () => props.pc?.id,
  () => {
    winUser.value = props.pc?.winUser || ''
    winPassword.value = props.pc?.winPassword || ''
    vncPassword.value = props.pc?.password || ''
    loadDisksAndRoot()
  },
)

onMounted(() => {
  loadDisksAndRoot()
})
</script>

<template>
  <Teleport to="body">
    <div class="confirm-overlay" role="dialog" aria-modal="true" @click.self="emit('close')">
      <div class="panel fs-modal">
        <div class="fs-modal__titlebar">
          <span class="mac-dots" aria-hidden="true">
            <span class="is-peach"></span>
            <span class="is-butter"></span>
          </span>
          <strong class="fs-modal__title">
            File &amp; Disk Manager — {{ pc.name }}
            <span class="mono" style="font-weight: 500; font-size: 0.78rem">({{ pc.ip }})</span>
          </strong>
          <button class="btn btn--sm btn--pink" type="button" @click="emit('close')">Tutup</button>
        </div>

        <div class="fs-modal__body">
        <div class="fs-modal__head">
          <p class="muted" style="font-size: 0.78rem">
            CRUD file &amp; folder langsung dari luar tanpa membuka layar remote.
            <span v-if="mode" class="badge" style="margin-left: 6px; background: var(--cyan)">
              Jalur:
              {{
                mode === 'agent'
                  ? 'Agent LAN :17443'
                  : mode === 'tightvnc'
                    ? 'TightVNC :' + (pc.port || 5900)
                    : mode === 'local'
                      ? 'Disk Lokal'
                      : 'Windows SMB'
              }}
            </span>
          </p>
        </div>

        <div v-if="needVncAuth" class="fs-auth-bar">
          <span class="mono" style="font-size: 0.76rem; font-weight: 700">Password TightVNC:</span>
          <input
            v-model="vncPassword"
            class="modern-input"
            type="password"
            style="max-width: 200px; padding: 5px 8px; font-size: 0.8rem"
            placeholder="Password VNC PC ini"
            @keydown.enter.prevent="submitCreds"
          />
          <button class="btn btn--sm btn--yellow" type="button" :disabled="loading" @click="submitCreds">
            Buka via TightVNC
          </button>
        </div>

        <div v-else-if="needAuth || mode === 'smb'" class="fs-auth-bar">
          <span class="mono" style="font-size: 0.76rem; font-weight: 700">Akun Windows SMB:</span>
          <input
            v-model="winUser"
            class="modern-input"
            style="max-width: 170px; padding: 5px 8px; font-size: 0.8rem"
            placeholder="User (mis. Administrator)"
          />
          <input
            v-model="winPassword"
            class="modern-input"
            type="password"
            style="max-width: 170px; padding: 5px 8px; font-size: 0.8rem"
            placeholder="Password Windows"
            @keydown.enter.prevent="submitCreds"
          />
          <button class="btn btn--sm btn--yellow" type="button" :disabled="loading" @click="submitCreds">
            Buka Disk
          </button>
        </div>

        <div v-if="disks.length" class="fs-disks">
          <button
            v-for="d in disks"
            :key="d.path"
            type="button"
            class="btn btn--sm"
            :class="{ 'btn--lime': currentPath.toUpperCase().startsWith(String(d.name).toUpperCase()) }"
            @click="openDir(d.path)"
          >
            <b>{{ d.name }}</b>
            <span v-if="d.freeBytes" style="font-size: 0.7rem; opacity: 0.8">
              ({{ formatSize(d.freeBytes) }} free)
            </span>
          </button>
        </div>

        <div class="fs-nav">
          <button class="btn btn--sm" type="button" :disabled="!parentPath || loading" @click="goUp">
            ↑ Naik
          </button>
          <input
            v-model="pathInput"
            class="modern-input mono"
            style="flex: 1; padding: 6px 10px; font-size: 0.84rem"
            placeholder="C:\ atau D:\Folder"
            @keydown.enter.prevent="goPathInput"
          />
          <button class="btn btn--sm" type="button" :disabled="loading" @click="goPathInput">Buka</button>
          <button class="btn btn--sm" type="button" :disabled="loading" @click="openDir(currentPath)">
            Refresh
          </button>
        </div>

        <div class="fs-toolbar">
          <button class="btn btn--sm btn--yellow" type="button" :disabled="busy || loading" @click="showMkdir = !showMkdir">
            + Folder Baru
          </button>
          <button class="btn btn--sm btn--yellow" type="button" :disabled="busy || loading" @click="startNewTextFile">
            + File Teks
          </button>
          <button class="btn btn--sm btn--lime" type="button" :disabled="busy || loading" @click="triggerUpload">
            ↑ Upload File ke Sini
          </button>
          <input ref="uploadInput" class="sr-only" type="file" multiple @change="onUploadPicked" />
          <input
            v-model="filterQ"
            class="modern-input"
            style="margin-left: auto; max-width: 220px; padding: 5px 10px; font-size: 0.82rem"
            placeholder="Filter nama file/folder…"
          />
        </div>

        <div v-if="showMkdir" class="fs-inline-box">
          <input
            v-model="newDirName"
            class="modern-input"
            style="max-width: 260px; padding: 6px 10px"
            placeholder="Nama folder baru…"
            @keydown.enter.prevent="createFolder"
          />
          <button class="btn btn--sm btn--lime" type="button" :disabled="busy" @click="createFolder">Buat</button>
          <button class="btn btn--sm" type="button" @click="showMkdir = false">Batal</button>
        </div>

        <p v-if="error" class="form-error" style="margin: 8px 0">{{ error }}</p>
        <p v-else-if="notice" class="muted" style="margin: 8px 0; color: #1a6600; font-weight: 700">{{ notice }}</p>

        <div v-if="editorOpen" class="fs-editor">
          <div class="fs-editor__head">
            <strong v-if="!editorIsNew" class="mono">Edit: {{ editorPath }}</strong>
            <div v-else style="display: flex; align-items: center; gap: 8px">
              <strong>File Baru di {{ currentPath }}:</strong>
              <input
                v-model="newFileName"
                class="modern-input mono"
                style="max-width: 220px; padding: 4px 8px"
                placeholder="nama-file.txt"
              />
            </div>
            <div style="display: flex; gap: 6px">
              <button class="btn btn--sm btn--lime" type="button" :disabled="busy" @click="saveTextEditor">
                Simpan
              </button>
              <button class="btn btn--sm" type="button" @click="editorOpen = false">Batal</button>
            </div>
          </div>
          <textarea v-model="editorText" class="modern-input mono fs-editor__area" rows="10"></textarea>
        </div>

        <div v-if="confirmDeleteItem" class="fs-inline-box" style="background: #ffeef2">
          <span>
            Hapus permanen <b>{{ confirmDeleteItem.name }}</b>
            ({{ confirmDeleteItem.isDir ? 'beserta seluruh isi foldernya' : 'file' }})?
          </span>
          <button class="btn btn--sm btn--pink" type="button" :disabled="busy" @click="confirmDelete">
            Ya, Hapus
          </button>
          <button class="btn btn--sm" type="button" @click="confirmDeleteItem = null">Batal</button>
        </div>

        <div class="table-wrap fs-table-wrap">
          <table>
            <thead>
              <tr>
                <th>Nama</th>
                <th>Tipe</th>
                <th>Ukuran</th>
                <th>Diubah</th>
                <th style="text-align: right">Aksi CRUD</th>
              </tr>
            </thead>
            <tbody>
              <tr v-if="loading">
                <td colspan="5" class="muted">Memuat isi disk…</td>
              </tr>
              <tr v-else-if="!filteredEntries.length">
                <td colspan="5" class="muted">Folder kosong atau tidak ada yang cocok filter.</td>
              </tr>
              <tr
                v-for="item in filteredEntries"
                :key="item.path"
                class="fs-row"
                @dblclick="item.isDir ? openDir(item.path) : openTextEditor(item)"
              >
                <td>
                  <div v-if="renamingPath === item.path" style="display: flex; gap: 6px; align-items: center">
                    <input
                      v-model="renameValue"
                      class="modern-input"
                      style="padding: 4px 8px; max-width: 220px"
                      @keydown.enter.prevent="saveRename(item)"
                      @keydown.esc.prevent="cancelRename"
                    />
                    <button class="btn btn--sm btn--lime" type="button" :disabled="busy" @click="saveRename(item)">
                      OK
                    </button>
                    <button class="btn btn--sm" type="button" @click="cancelRename">Batal</button>
                  </div>
                  <button
                    v-else
                    type="button"
                    class="fs-name-btn"
                    @click="item.isDir ? openDir(item.path) : openTextEditor(item)"
                  >
                    <span class="fs-icon" aria-hidden="true">
                      <svg v-if="item.isDir" viewBox="0 0 28 24" width="22" height="19">
                        <path
                          d="M2 6 L10 6 L12.5 8.5 L26 8.5 L26 21 L2 21 Z"
                          :fill="['#F4CFD4', '#C2E5EC', '#F4B89B', '#F6D992', '#C4ECD6'][item.name.length % 5]"
                          stroke="#2C2B28"
                          stroke-width="2"
                          stroke-linejoin="round"
                        />
                        <path d="M5 8.5 L8 4 L18 6 L16 8.5 Z" fill="#FFFDF7" stroke="#2C2B28" stroke-width="1.6" />
                      </svg>
                      <svg v-else viewBox="0 0 24 24" width="20" height="20">
                        <path d="M5 3 H14 L19 8 V21 H5 Z" fill="#FFFDF7" stroke="#2C2B28" stroke-width="2" stroke-linejoin="round" />
                        <path d="M14 3 V8 H19" fill="#F3ECDD" stroke="#2C2B28" stroke-width="2" stroke-linejoin="round" />
                        <line x1="8" y1="13" x2="16" y2="13" stroke="#2C2B28" stroke-width="1.8" stroke-linecap="round" />
                        <line x1="8" y1="17" x2="13" y2="17" stroke="#2C2B28" stroke-width="1.8" stroke-linecap="round" />
                      </svg>
                    </span>
                    <b>{{ item.name }}</b>
                  </button>
                </td>
                <td>
                  <span class="badge">{{ item.isDir ? 'FOLDER' : 'FILE' }}</span>
                </td>
                <td class="mono">{{ item.isDir ? '—' : formatSize(item.size) }}</td>
                <td class="mono" style="font-size: 0.75rem">{{ formatDate(item.modifiedMs) }}</td>
                <td style="text-align: right; white-space: nowrap">
                  <button
                    v-if="item.isDir"
                    class="btn btn--sm btn--yellow"
                    type="button"
                    style="margin-right: 4px"
                    @click="openDir(item.path)"
                  >
                    Buka
                  </button>
                  <template v-else>
                    <button
                      class="btn btn--sm"
                      type="button"
                      style="margin-right: 4px"
                      title="Lihat / edit teks"
                      @click="openTextEditor(item)"
                    >
                      Edit
                    </button>
                    <button
                      class="btn btn--sm btn--lime"
                      type="button"
                      style="margin-right: 4px"
                      :disabled="busy"
                      @click="downloadEntry(item)"
                    >
                      Unduh
                    </button>
                  </template>
                  <button
                    class="btn btn--sm"
                    type="button"
                    style="margin-right: 4px"
                    @click="startRename(item)"
                  >
                    Rename
                  </button>
                  <button
                    class="btn btn--sm btn--pink"
                    type="button"
                    @click="askDelete(item)"
                  >
                    Hapus
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.fs-modal {
  width: min(1040px, 95vw);
  max-height: 90vh;
  padding: 0;
  display: flex;
  flex-direction: column;
  background: var(--paper);
  border: 2px solid var(--ink);
  border-radius: 13px;
  box-shadow: var(--shadow-lg);
  overflow: hidden;
}
.fs-modal__titlebar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 9px 14px;
  background: var(--casing);
  border-bottom: 2px solid var(--ink);
  flex: none;
}
.fs-modal__title {
  font-size: 0.88rem;
  font-weight: 800;
  color: var(--ink);
}
.fs-modal__body {
  padding: 14px 16px 16px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-height: 0;
  overflow: auto;
}
.fs-modal__head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
}
.fs-auth-bar,
.fs-disks,
.fs-nav,
.fs-toolbar,
.fs-inline-box {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}
.fs-auth-bar,
.fs-inline-box {
  padding: 9px 12px;
  border: var(--border);
  border-radius: 9px;
  box-shadow: var(--shadow-sm);
  background: var(--paper-bright);
}
.fs-table-wrap {
  flex: 1;
  min-height: 260px;
  max-height: 52vh;
  overflow: auto;
  border-radius: 10px;
}
.fs-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
}
.fs-name-btn {
  background: none;
  border: 0;
  padding: 2px 0;
  font: inherit;
  color: inherit;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  text-align: left;
}
.fs-name-btn:hover b {
  text-decoration: underline;
}
.fs-editor {
  border: var(--border);
  border-radius: 10px;
  box-shadow: var(--shadow);
  background: var(--paper-bright);
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.fs-editor__head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.fs-editor__area {
  width: 100%;
  resize: vertical;
  font-size: 0.82rem;
}
</style>

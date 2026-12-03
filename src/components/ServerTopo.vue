<script setup>
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { API_BASE } from '../config'
import { listConsoleIpv4 } from '../api/localVnc'

const modes = [
  {
    id: 'remote',
    title: 'Welcome',
    heading: 'Welcome to ZeroDesk.',
    sub: 'Remote desktop 60 FPS & manajemen PC kantor yang ringan dan tenang.',
    host: 'WS-OFFICE-01',
    ip: '192.168.0.21:17443',
    partnerId: '710 359 554',
    passkey: '82941',
    latency: '2 ms · LAN Direct',
    accent: '#C4ECD6',
  },
  {
    id: 'finder',
    title: 'Infinity Office Disk',
    heading: 'Direct Disk C:/D: CRUD.',
    sub: 'Kelola folder, unggah, dan edit file PC kantor tanpa membuka layar remote.',
    host: 'DEV-STATION-02',
    ip: '192.168.0.22:5900',
    partnerId: '482 910 331',
    passkey: '51902',
    latency: '1 ms · TightVNC FT',
    accent: '#F6D992',
  },
  {
    id: 'mesh',
    title: 'Multi-OS Mesh',
    heading: 'Windows & Linux Ready.',
    sub: 'Satu ekosistem untuk Windows Service, TightVNC lokal, dan Linux X11.',
    host: 'LINUX-NODE-03',
    ip: '192.168.0.23:17443',
    partnerId: '412 889 104',
    passkey: '60428',
    latency: '3 ms · Agent v0.4.2',
    accent: '#C2E5EC',
  },
]

const activeIdx = ref(0)
const autoCycle = ref(true)
const cloudRtt = ref(null)
const cloudOnline = ref(true)
const checkingPing = ref(false)
const localIps = ref([])

let cycleTimer = 0
let pingTimer = 0

const current = computed(() => modes[activeIdx.value])
const primaryLanIp = computed(() => {
  const list = localIps.value || []
  const office = list.find((ip) => ip.startsWith('192.168.'))
  return office || list[0] || '192.168.0.11'
})

async function probeCloud() {
  checkingPing.value = true
  const t0 = performance.now()
  try {
    const ctrl = new AbortController()
    const id = window.setTimeout(() => ctrl.abort(), 3000)
    await fetch(`${API_BASE}/console/latest.json`, {
      method: 'HEAD',
      cache: 'no-store',
      signal: ctrl.signal,
    })
    window.clearTimeout(id)
    cloudRtt.value = Math.max(1, Math.round(performance.now() - t0))
    cloudOnline.value = true
  } catch {
    cloudOnline.value = false
  } finally {
    checkingPing.value = false
  }
}

function selectMode(idx) {
  activeIdx.value = idx % modes.length
  autoCycle.value = false
}

function nextMode() {
  selectMode((activeIdx.value + 1) % modes.length)
}

onMounted(async () => {
  probeCloud()
  pingTimer = window.setInterval(probeCloud, 12000)

  try {
    localIps.value = await listConsoleIpv4()
  } catch {
    localIps.value = []
  }

  cycleTimer = window.setInterval(() => {
    if (autoCycle.value) {
      activeIdx.value = (activeIdx.value + 1) % modes.length
    }
  }, 4500)
})

onUnmounted(() => {
  window.clearInterval(cycleTimer)
  window.clearInterval(pingTimer)
})
</script>

<template>
  <div class="mw-desktop">
    <!-- Left Column: Hand-Drawn Illustrated Desktop Icons (like Image 1) -->
    <div class="mw-icons-col">
      <button
        type="button"
        class="mw-desk-icon"
        :class="{ 'is-picked': activeIdx === 0 }"
        @click="selectMode(0)"
      >
        <svg viewBox="0 0 56 48" width="46" height="40" aria-hidden="true">
          <rect x="7" y="4" width="42" height="30" rx="4" fill="#FAF5E8" stroke="#2C2B28" stroke-width="2.2" />
          <rect x="12" y="9" width="32" height="20" rx="2" fill="#C2E5EC" stroke="#2C2B28" stroke-width="2" />
          <path d="M18 19 L23 19 M33 19 L38 19" stroke="#2C2B28" stroke-width="2.2" stroke-linecap="round" />
          <path d="M23 23 Q28 27 33 23" fill="none" stroke="#2C2B28" stroke-width="2" stroke-linecap="round" />
          <path d="M16 34 L12 43 L44 43 L40 34 Z" fill="#F2EAD9" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
        </svg>
        <span>Remote 60fps</span>
      </button>

      <button
        type="button"
        class="mw-desk-icon"
        :class="{ 'is-picked': activeIdx === 1 }"
        @click="selectMode(1)"
      >
        <svg viewBox="0 0 56 48" width="46" height="40" aria-hidden="true">
          <path d="M8 14 L22 14 L26 18 L48 18 L48 41 L8 41 Z" fill="#F6D992" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
          <path d="M13 18 L18 7 L38 12 L34 18 Z" fill="#FFFDF7" stroke="#2C2B28" stroke-width="2" stroke-linejoin="round" />
          <path d="M6 20 L44 20 L48 41 L10 41 Z" fill="#C4ECD6" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
        </svg>
        <span>Office Disk</span>
      </button>

      <button
        type="button"
        class="mw-desk-icon"
        :class="{ 'is-picked': activeIdx === 2 }"
        @click="selectMode(2)"
      >
        <svg viewBox="0 0 56 48" width="46" height="40" aria-hidden="true">
          <rect x="10" y="6" width="36" height="36" rx="7" fill="#F4B89B" stroke="#2C2B28" stroke-width="2.2" />
          <rect x="15" y="11" width="26" height="26" rx="4" fill="#2C2B28" />
          <text x="28" y="29" text-anchor="middle" fill="#FAF5E8" font-size="14" font-weight="800" font-family="sans-serif">ZD</text>
        </svg>
        <span>Multi-OS</span>
      </button>
    </div>

    <!-- Center Showcase Area: Main "Welcome" Window + Overlapping Mini Status Window -->
    <div class="mw-center">
      <div class="mw-win-wrap">
        <!-- Main Illustrated Macindows Window (exact layout of Image 1) -->
        <div class="mw-window">
          <div class="mw-titlebar">
            <span class="mac-dots" aria-hidden="true">
              <span class="is-peach"></span>
              <span class="is-butter"></span>
            </span>
            <span class="mw-titlebar__txt">{{ current.title }}</span>
            <span class="mw-titlebar__badge" :style="{ background: current.accent }">v0.4.2</span>
          </div>

          <div class="mw-win-body">
            <!-- Left Illustrated Sky Art Column (like Image 1 CRT + Desk art) -->
            <div class="mw-art-panel">
              <svg viewBox="0 0 150 230" class="mw-art-svg" aria-hidden="true">
                <!-- Isometric Retro Computer -->
                <g transform="translate(22, 16)">
                  <!-- Base CPU -->
                  <polygon points="10,74 58,92 104,70 56,52" fill="#F2EAD9" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
                  <polygon points="10,74 58,92 58,108 10,90" fill="#FAF5E8" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
                  <polygon points="58,92 104,70 104,86 58,108" fill="#DED7C8" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
                  <line x1="20" y1="84" x2="42" y2="92" stroke="#2C2B28" stroke-width="2" stroke-linecap="round" />
                  <circle cx="49" cy="95" r="2.2" fill="#73DF9E" stroke="#2C2B28" stroke-width="1.3" />
                  <!-- Monitor -->
                  <polygon points="20,24 68,42 102,24 54,8" fill="#FAF5E8" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
                  <polygon points="20,24 68,42 68,78 20,60" fill="#FFFDF7" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
                  <polygon points="68,42 102,24 102,58 68,78" fill="#E3DDD0" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
                  <!-- Screen Glass -->
                  <polygon points="26,31 62,44 62,69 26,56" fill="#C4ECD6" stroke="#2C2B28" stroke-width="2" stroke-linejoin="round" />
                  <line x1="32" y1="42" x2="54" y2="50" stroke="#2C2B28" stroke-width="2" stroke-linecap="round" />
                  <line x1="32" y1="49" x2="47" y2="55" stroke="#2C2B28" stroke-width="2" stroke-linecap="round" />
                </g>

                <!-- Floating Pastel Folders & Floppy Disk (Image 2 motif) -->
                <g transform="translate(18, 134)">
                  <!-- Pastel Peach Folder -->
                  <path d="M8 22 L28 22 L33 27 L60 27 L60 56 L8 56 Z" fill="#F4B89B" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
                  <path d="M14 27 L20 15 L44 21 L40 27 Z" fill="#FFFDF7" stroke="#2C2B28" stroke-width="1.8" stroke-linejoin="round" />
                  <!-- Pastel Butter Floppy -->
                  <rect x="68" y="14" width="38" height="38" rx="4" fill="#F6D992" stroke="#2C2B28" stroke-width="2.2" />
                  <rect x="76" y="14" width="20" height="14" fill="#FFFDF7" stroke="#2C2B28" stroke-width="1.8" />
                  <rect x="76" y="34" width="22" height="12" rx="1.5" fill="#FAF5E8" stroke="#2C2B28" stroke-width="1.6" />
                  <!-- Pastel Mint Pill Tag -->
                  <rect x="18" y="64" width="84" height="20" rx="6" fill="#C4ECD6" stroke="#2C2B28" stroke-width="2" />
                  <text x="60" y="78" text-anchor="middle" fill="#2C2B28" font-size="9.5" font-weight="800" font-family="monospace">LAN :17443</text>
                </g>
              </svg>
            </div>

            <!-- Right Feature List (exact Image 1 layout) -->
            <div class="mw-content">
              <h2>{{ current.heading }}</h2>
              <p class="mw-sub">{{ current.sub }}</p>

              <ul class="mw-features">
                <li>
                  <span class="mw-f-ico" style="background: #C4ECD6">
                    <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="#2C2B28" stroke-width="2.2">
                      <rect x="3" y="4" width="18" height="12" rx="2" />
                      <path d="M8 20h8M12 16v4" />
                    </svg>
                  </span>
                  <span>Layar 60 FPS mulus dengan <b>TCP_NODELAY</b> &amp; <code>frame.ack</code>.</span>
                </li>

                <li>
                  <span class="mw-f-ico" style="background: #F6D992">
                    <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="#2C2B28" stroke-width="2.2">
                      <path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
                    </svg>
                  </span>
                  <span>Akses <b>Disk C:/D: CRUD</b> langsung tanpa membuka layar remote.</span>
                </li>

                <li>
                  <span class="mw-f-ico" style="background: #C2E5EC">
                    <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="#2C2B28" stroke-width="2.2">
                      <path d="M21 12a8 8 0 0 1-11.7 7.1L4 20l1.1-4.8A8 8 0 1 1 21 12z" />
                    </svg>
                  </span>
                  <span><b>2-Way Rich Clipboard</b> untuk teks, screenshot, dan file.</span>
                </li>

                <li>
                  <span class="mw-f-ico" style="background: #F4CFD4">
                    <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="#2C2B28" stroke-width="2.2">
                      <circle cx="12" cy="12" r="9" />
                      <path d="M12 7v5l3 2" />
                    </svg>
                  </span>
                  <span>
                    <b>{{ cloudOnline ? 'Relay Online' : 'Relay Standby' }}</b>
                    <em v-if="cloudRtt"> ({{ cloudRtt }} ms)</em> · LAN <b>{{ primaryLanIp }}</b>
                  </span>
                </li>
              </ul>
            </div>
          </div>

          <!-- Classic Macindows Footer Action Bar (like "Meh" & "Whatever" in Image 1) -->
          <div class="mw-win-foot">
            <button type="button" class="btn btn--sm" @click="nextMode">
              Mode Berikutnya
            </button>
            <span class="mw-win-foot__host">{{ current.host }} · {{ current.latency }}</span>
            <button type="button" class="btn btn--sm btn--lime" :disabled="checkingPing" @click="probeCloud">
              {{ checkingPing ? 'Mengecek...' : 'Cek Relay' }}
            </button>
          </div>
        </div>

        <!-- Overlapping Mini Dialog Window (like "System warning" in Image 2!) -->
        <div class="mw-mini-win">
          <div class="mw-mini-win__bar">
            <span class="mac-dots" aria-hidden="true">
              <span class="is-butter"></span>
            </span>
            <span>Active Node</span>
            <span class="mw-mini-win__live">● Ready</span>
          </div>
          <div class="mw-mini-win__body">
            <div class="mw-mini-folders">
              <span class="mw-mini-folder" style="--f:#F4CFD4"><i></i>C:\</span>
              <span class="mw-mini-folder" style="--f:#C2E5EC"><i></i>D:\</span>
              <span class="mw-mini-folder" style="--f:#F6D992"><i></i>LAN</span>
            </div>
            <div class="mw-mini-id">
              <div>
                <small>Partner ID</small>
                <strong>{{ current.partnerId }}</strong>
              </div>
              <div>
                <small>Passkey</small>
                <b>{{ current.passkey }}</b>
              </div>
            </div>
          </div>
        </div>

        <!-- Iconic Pastel Beachball Accent (from Image 1 & 2) -->
        <span class="mw-beachball" aria-hidden="true"></span>
      </div>
    </div>

    <!-- Bottom Perspective Illustrated Dock (exact match to Image 1) -->
    <footer class="mw-dock-area">
      <div class="mw-dock-shelf">
        <button
          type="button"
          class="mw-dock-item"
          :class="{ 'is-active': activeIdx === 0 }"
          title="Remote 60fps"
          @click="selectMode(0)"
        >
          <svg viewBox="0 0 40 36" width="34" height="30">
            <rect x="3" y="3" width="34" height="24" rx="4" fill="#FAF5E8" stroke="#2C2B28" stroke-width="2.2" />
            <rect x="7" y="7" width="26" height="16" rx="2" fill="#C4ECD6" stroke="#2C2B28" stroke-width="1.8" />
            <path d="M13 27 L11 33 L29 33 L27 27 Z" fill="#F2EAD9" stroke="#2C2B28" stroke-width="2" />
          </svg>
        </button>

        <button
          type="button"
          class="mw-dock-item"
          :class="{ 'is-active': activeIdx === 1 }"
          title="Direct Disk CRUD"
          @click="selectMode(1)"
        >
          <svg viewBox="0 0 40 36" width="34" height="30">
            <path d="M4 10 L16 10 L19 13 L36 13 L36 31 L4 31 Z" fill="#F6D992" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
            <path d="M4 16 L36 16 L34 31 L6 31 Z" fill="#F4B89B" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
          </svg>
        </button>

        <button
          type="button"
          class="mw-dock-item"
          :class="{ 'is-active': activeIdx === 2 }"
          title="Multi-OS Mesh"
          @click="selectMode(2)"
        >
          <svg viewBox="0 0 40 36" width="34" height="30">
            <path d="M20 4 C30 4 36 10 36 18 C36 25 30 30 20 30 L11 34 L13 28 C7 26 4 22 4 18 C4 10 10 4 20 4 Z" fill="#C2E5EC" stroke="#2C2B28" stroke-width="2.2" stroke-linejoin="round" />
            <circle cx="14" cy="17" r="2.2" fill="#2C2B28" />
            <circle cx="20" cy="17" r="2.2" fill="#2C2B28" />
            <circle cx="26" cy="17" r="2.2" fill="#2C2B28" />
          </svg>
        </button>

        <button
          type="button"
          class="mw-dock-item"
          title="Cek Status Relay"
          @click="probeCloud"
        >
          <svg viewBox="0 0 40 36" width="34" height="30">
            <rect x="7" y="4" width="26" height="28" rx="4" fill="#FAF5E8" stroke="#2C2B28" stroke-width="2.2" />
            <rect x="7" y="12" width="26" height="8" fill="#F4CFD4" stroke="#2C2B28" stroke-width="1.8" />
            <circle cx="16" cy="25" r="1.7" fill="#2C2B28" />
            <circle cx="24" cy="25" r="1.7" fill="#2C2B28" />
            <path d="M18 28 Q20 30 22 28" fill="none" stroke="#2C2B28" stroke-width="1.8" stroke-linecap="round" />
          </svg>
        </button>
      </div>
    </footer>
  </div>
</template>

<style scoped>
.mw-desktop {
  position: relative;
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 84px minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr) auto;
  padding: 18px 14px 0 18px;
  gap: 8px;
  overflow: hidden;
  user-select: none;
}

/* Left Desktop Icons Column */
.mw-icons-col {
  grid-column: 1;
  grid-row: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 18px;
  padding-top: 12px;
  z-index: 2;
}

.mw-desk-icon {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 5px;
  width: 78px;
  padding: 6px 4px;
  background: transparent;
  border: 2px solid transparent;
  border-radius: 9px;
  cursor: pointer;
  color: #2C2B28;
  transition: transform 0.12s ease, background-color 0.12s ease, border-color 0.12s ease;
}

.mw-desk-icon:hover {
  background: rgba(250, 245, 232, 0.7);
  transform: translateY(-2px);
}

.mw-desk-icon.is-picked {
  background: rgba(250, 245, 232, 0.92);
  border-color: #2C2B28;
  box-shadow: 2.5px 2.5px 0 #2C2B28;
}

.mw-desk-icon span {
  font-size: 0.67rem;
  font-weight: 800;
  text-align: center;
  line-height: 1.15;
}

/* Center Window Composition */
.mw-center {
  grid-column: 2;
  grid-row: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  min-width: 0;
  padding: 6px 10px 26px 4px;
}

.mw-win-wrap {
  position: relative;
  width: min(100%, 560px);
}

/* Main Illustrated Macindows Window */
.mw-window {
  background: #FAF5E8;
  border: 2px solid #2C2B28;
  border-radius: 12px;
  box-shadow: 6px 6px 0 #2C2B28;
  overflow: hidden;
}

.mw-titlebar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 13px;
  background: #F3ECDD;
  border-bottom: 2px solid #2C2B28;
}

.mw-titlebar__txt {
  font-size: 0.8rem;
  font-weight: 800;
  color: #2C2B28;
}

.mw-titlebar__badge {
  padding: 1px 8px;
  border: 1.5px solid #2C2B28;
  border-radius: 5px;
  font-size: 0.64rem;
  font-weight: 800;
  color: #2C2B28;
}

.mw-win-body {
  display: grid;
  grid-template-columns: 158px minmax(0, 1fr);
  gap: 16px;
  padding: 16px;
}

.mw-art-panel {
  background: linear-gradient(180deg, #C7EBF0 0%, #E6F4F5 100%);
  border: 2px solid #2C2B28;
  border-radius: 8px;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 6px;
  overflow: hidden;
}

.mw-art-svg {
  width: 100%;
  height: auto;
  display: block;
}

.mw-content {
  display: flex;
  flex-direction: column;
  justify-content: center;
  min-width: 0;
}

.mw-content h2 {
  font-size: 1.24rem;
  font-weight: 800;
  color: #2C2B28;
  margin-bottom: 4px;
}

.mw-sub {
  font-size: 0.77rem;
  color: #5A5750;
  font-weight: 500;
  line-height: 1.4;
  margin-bottom: 13px;
}

.mw-features {
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 9px;
}

.mw-features li {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 0.75rem;
  line-height: 1.35;
  color: #2C2B28;
  font-weight: 500;
}

.mw-features code {
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 0.7rem;
  background: #F3ECDD;
  border: 1.5px solid #2C2B28;
  border-radius: 4px;
  padding: 0 4px;
}

.mw-features em {
  font-style: normal;
  font-weight: 800;
  color: #2B7A52;
}

.mw-f-ico {
  width: 28px;
  height: 28px;
  border-radius: 7px;
  border: 2px solid #2C2B28;
  box-shadow: 1.5px 1.5px 0 #2C2B28;
  display: grid;
  place-items: center;
  flex: none;
}

.mw-win-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 16px 12px;
  border-top: 2px solid #2C2B28;
  background: #FFFDF7;
}

.mw-win-foot__host {
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 0.68rem;
  font-weight: 700;
  color: #5A5750;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* Overlapping Mini Window (inspired by "System warning" in Image 2) */
.mw-mini-win {
  position: absolute;
  right: -12px;
  bottom: -36px;
  width: 244px;
  background: #FAF5E8;
  border: 2px solid #2C2B28;
  border-radius: 10px;
  box-shadow: 4px 4px 0 #2C2B28;
  overflow: hidden;
  z-index: 4;
}

.mw-mini-win__bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 5px 10px;
  background: #F3ECDD;
  border-bottom: 2px solid #2C2B28;
  font-size: 0.68rem;
  font-weight: 800;
}

.mw-mini-win__live {
  color: #2B7A52;
  font-size: 0.63rem;
}

.mw-mini-win__body {
  padding: 9px 11px;
  display: flex;
  flex-direction: column;
  gap: 7px;
}

.mw-mini-folders {
  display: flex;
  gap: 7px;
}

.mw-mini-folder {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 3px 6px;
  background: var(--f, #C2E5EC);
  border: 1.5px solid #2C2B28;
  border-radius: 5px;
  font-size: 0.64rem;
  font-weight: 800;
}

.mw-mini-folder i {
  width: 7px;
  height: 5px;
  border-radius: 2px;
  background: #FFFDF7;
  border: 1.25px solid #2C2B28;
}

.mw-mini-id {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  padding-top: 4px;
  border-top: 1.5px dashed rgba(44, 43, 40, 0.2);
}

.mw-mini-id small {
  display: block;
  font-size: 0.58rem;
  font-weight: 700;
  color: #76736A;
}

.mw-mini-id strong {
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 0.84rem;
  font-weight: 800;
  color: #2C2B28;
}

.mw-mini-id b {
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 0.76rem;
  padding: 1px 6px;
  background: #F6D992;
  border: 1.5px solid #2C2B28;
  border-radius: 5px;
}

/* Pastel Spinning Beachball (Image 1 & 2 Easter Egg!) */
.mw-beachball {
  position: absolute;
  left: -14px;
  bottom: -14px;
  width: 26px;
  height: 26px;
  border-radius: 50%;
  border: 2px solid #2C2B28;
  background: conic-gradient(
    #F2A7A0 0deg 60deg,
    #F6D992 60deg 120deg,
    #C4ECD6 120deg 180deg,
    #C2E5EC 180deg 240deg,
    #DCD3EE 240deg 300deg,
    #F4B89B 300deg 360deg
  );
  box-shadow: 2px 2px 0 #2C2B28;
  animation: beachSpin 7s linear infinite;
  z-index: 5;
}

@keyframes beachSpin {
  to { transform: rotate(360deg); }
}

/* Bottom Perspective Trapezoid Dock (exact match to Image 1) */
.mw-dock-area {
  grid-column: 1 / -1;
  grid-row: 2;
  display: flex;
  justify-content: center;
  align-items: flex-end;
  padding-top: 10px;
}

.mw-dock-shelf {
  position: relative;
  display: inline-flex;
  align-items: flex-end;
  gap: 14px;
  padding: 8px 28px 6px;
  z-index: 2;
}

.mw-dock-shelf::before {
  content: '';
  position: absolute;
  left: -14px;
  right: -14px;
  bottom: -2px;
  height: 28px;
  background: #FAF5E8;
  border: 2px solid #2C2B28;
  border-radius: 10px 10px 0 0;
  transform: perspective(180px) rotateX(22deg);
  transform-origin: bottom center;
  z-index: -1;
}

.mw-dock-item {
  width: 44px;
  height: 40px;
  display: grid;
  place-items: center;
  background: transparent;
  border: 0;
  cursor: pointer;
  transition: transform 0.14s cubic-bezier(0.2, 1.4, 0.3, 1);
}

.mw-dock-item:hover,
.mw-dock-item.is-active {
  transform: translateY(-6px) scale(1.08);
}

@media (max-width: 1120px) {
  .mw-desktop {
    grid-template-columns: 1fr;
  }
  .mw-icons-col {
    display: none;
  }
  .mw-center {
    grid-column: 1;
  }
  .mw-win-body {
    grid-template-columns: 1fr;
  }
  .mw-art-panel {
    display: none;
  }
  .mw-mini-win {
    position: static;
    width: 100%;
    margin-top: 10px;
  }
}
</style>

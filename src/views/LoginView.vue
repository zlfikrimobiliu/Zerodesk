<script setup>
import { nextTick, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { agentPublicDownloadUrl, copyTextToClipboard } from '../api/client'
import BrandLogo from '../components/BrandLogo.vue'
import ServerTopo from '../components/ServerTopo.vue'
import { useAuth } from '../stores/auth'
import { DEV_URL } from '../utils/developer'
import { openExternal } from '../utils/openExternal'

const LAST_USER_KEY = 'zd_last_superadmin'

const router = useRouter()
const { login } = useAuth()

const username = ref('')
const password = ref('')
const showPw = ref(false)
const capsLockOn = ref(false)
const copiedAgent = ref('')
const error = ref('')
const loading = ref(false)
const success = ref(false)
const successName = ref('')
const pwInputEl = ref(null)

onMounted(async () => {
  const prev = localStorage.getItem(LAST_USER_KEY) || ''
  if (prev) {
    username.value = prev
    await nextTick()
    pwInputEl.value?.focus()
  }
})

function checkCapsLock(e) {
  if (typeof e?.getModifierState === 'function') {
    capsLockOn.value = Boolean(e.getModifierState('CapsLock'))
  }
}

async function copyQuickAgent(os) {
  const fname =
    os === 'linux'
      ? 'ZerologicAgent-linux-x64.AppImage'
      : 'ZerologicAgent-windows-x64.exe'
  const url = agentPublicDownloadUrl(fname)
  const ok = await copyTextToClipboard(url)
  if (ok) {
    copiedAgent.value = os
    window.setTimeout(() => {
      if (copiedAgent.value === os) copiedAgent.value = ''
    }, 2200)
  }
}

async function submit() {
  error.value = ''
  loading.value = true
  try {
    const user = await login(username.value, password.value)
    const cleanUser = String(username.value || '').trim()
    if (cleanUser) {
      localStorage.setItem(LAST_USER_KEY, cleanUser)
    }
    successName.value = user?.name || user?.username || 'Superadmin'
    success.value = true
    await new Promise((resolve) => window.setTimeout(resolve, 1400))
    await router.push({ name: 'monitor' })
  } catch (err) {
    error.value = err.message || 'Gagal masuk.'
  } finally {
    loading.value = false
  }
}

function visitDeveloper() {
  openExternal(DEV_URL)
}

function onTickerKey(event) {
  if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault()
    visitDeveloper()
  }
}
</script>

<template>
  <div class="login-split">
    <div
      v-if="success"
      class="welcome-overlay success-overlay"
      role="status"
      aria-live="polite"
    >
      <div class="welcome-card">
        <div class="success-stamp">OK</div>
        <h1>Login berhasil</h1>
        <p class="welcome-tag">Halo, {{ successName }}</p>
        <div class="welcome-bar">
          <i class="is-full"></i>
        </div>
        <p class="welcome-step">Membuka ZeroDesk Console...</p>
      </div>
    </div>

    <aside class="login-rail">
      <ServerTopo />
    </aside>

    <main class="mw-login-right">
      <!-- Clean, Minimal Macindows Sign-In Window -->
      <div class="mw-auth-win">
        <div class="mw-auth-bar">
          <span class="mac-dots" aria-hidden="true">
            <span class="is-peach"></span>
            <span class="is-butter"></span>
          </span>
          <span class="mw-auth-bar__title">Sign in</span>
          <span style="width: 30px"></span>
        </div>

        <div class="mw-auth-body">
          <!-- Minimal Brand Header -->
          <div class="mw-brand">
            <BrandLogo :size="42" />
            <div>
              <h2>ZeroDesk</h2>
              <p class="muted">Superadmin Console</p>
            </div>
          </div>

          <!-- Clean Form -->
          <form class="mw-form" @submit.prevent="submit">
            <div class="field">
              <label for="username">Username</label>
              <input
                id="username"
                v-model="username"
                class="modern-input"
                autocomplete="username"
                placeholder="Username"
                :disabled="loading || success"
                @keydown="checkCapsLock"
                @keyup="checkCapsLock"
              />
            </div>

            <div class="field">
              <div class="mw-label-row">
                <label for="password">Password</label>
                <span v-if="capsLockOn" class="mw-caps-badge">Caps Lock</span>
              </div>
              <div class="mw-pw-box">
                <input
                  id="password"
                  ref="pwInputEl"
                  v-model="password"
                  class="modern-input mw-pw-input"
                  :type="showPw ? 'text' : 'password'"
                  autocomplete="current-password"
                  placeholder="Password"
                  :disabled="loading || success"
                  @keydown="checkCapsLock"
                  @keyup="checkCapsLock"
                />
                <button
                  type="button"
                  class="mw-pw-eye"
                  :aria-label="showPw ? 'Sembunyikan password' : 'Lihat password'"
                  :title="showPw ? 'Sembunyikan password' : 'Lihat password'"
                  tabindex="-1"
                  @click="showPw = !showPw"
                >
                  <!-- Clean Hand-Drawn Eye / Eye-Off SVG -->
                  <svg v-if="!showPw" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6z" />
                    <circle cx="12" cy="12" r="3" />
                  </svg>
                  <svg v-else viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M17.94 17.94A10.9 10.9 0 0 1 12 19c-6.5 0-10-7-10-7a19.7 19.7 0 0 1 5.06-5.94" />
                    <path d="M9.9 4.24A10.6 10.6 0 0 1 12 4c6.5 0 10 7 10 7a19.6 19.6 0 0 1-2.16 3.19" />
                    <line x1="2" y1="2" x2="22" y2="22" />
                  </svg>
                </button>
              </div>
            </div>

            <p v-if="error" class="form-error">{{ error }}</p>

            <button class="btn btn--lime btn-block mw-submit" type="submit" :disabled="loading || success">
              {{ loading ? 'Memeriksa...' : 'Masuk' }}
            </button>
          </form>

          <!-- Clean Single-Line Agent Quick Copy Footer -->
          <div class="mw-agent-line">
            <span>Salin Agent:</span>
            <div class="mw-agent-links">
              <button
                type="button"
                class="mw-link-chip"
                :class="{ 'is-copied': copiedAgent === 'windows' }"
                @click="copyQuickAgent('windows')"
              >
                {{ copiedAgent === 'windows' ? '✓ Windows' : 'Windows' }}
              </button>
              <button
                type="button"
                class="mw-link-chip"
                :class="{ 'is-copied': copiedAgent === 'linux' }"
                @click="copyQuickAgent('linux')"
              >
                {{ copiedAgent === 'linux' ? '✓ Linux' : 'Linux' }}
              </button>
            </div>
          </div>
        </div>
      </div>
    </main>

    <!-- Bottom Cream Developer Ticker -->
    <div
      class="login-ticker"
      role="link"
      tabindex="0"
      @click="visitDeveloper"
      @keydown="onTickerKey"
    >
      <div class="login-ticker__track">
        <div v-for="copy in 2" :key="copy" class="login-ticker__copy">
          <span v-for="n in 6" :key="n" class="login-ticker__item">
            <span class="login-ticker__icon" aria-hidden="true">
              <svg viewBox="0 0 24 24" width="14" height="14">
                <path
                  fill="currentColor"
                  d="M12 2C6.48 2 2 6.58 2 12.26c0 4.52 2.87 8.35 6.84 9.71.5.1.68-.22.68-.49 0-.24-.01-.87-.01-1.71-2.78.62-3.37-1.37-3.37-1.37-.45-1.18-1.11-1.5-1.11-1.5-.91-.64.07-.63.07-.63 1 .07 1.53 1.06 1.53 1.06.9 1.57 2.36 1.12 2.94.86.09-.67.35-1.12.63-1.38-2.22-.26-4.56-1.14-4.56-5.07 0-1.12.39-2.03 1.03-2.75-.1-.26-.45-1.3.1-2.71 0 0 .84-.27 2.75 1.05A9.3 9.3 0 0 1 12 6.84c.85 0 1.71.12 2.51.35 1.9-1.32 2.74-1.05 2.74-1.05.56 1.41.21 2.45.1 2.71.64.72 1.03 1.63 1.03 2.75 0 3.94-2.34 4.8-4.58 5.06.36.32.68.95.68 1.92 0 1.38-.01 2.49-.01 2.83 0 .27.18.6.69.49A10.03 10.03 0 0 0 22 12.26C22 6.58 17.52 2 12 2z"
                />
              </svg>
            </span>
            ZeroDesk OS · Developer
            <em>github.com/zlfikrimobiliu</em>
          </span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.mw-login-right {
  grid-column: 2;
  grid-row: 1;
  display: grid;
  place-items: center;
  padding: 20px 28px 20px 10px;
  height: 100%;
  min-height: 0;
  overflow: auto;
}

.mw-auth-win {
  width: min(376px, 100%);
  background: #FAF5E8;
  border: 2px solid #2C2B28;
  border-radius: 12px;
  box-shadow: 6px 6px 0 #2C2B28;
  overflow: hidden;
}

.mw-auth-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 9px 14px;
  background: #F3ECDD;
  border-bottom: 2px solid #2C2B28;
}

.mw-auth-bar__title {
  font-size: 0.8rem;
  font-weight: 800;
  color: #2C2B28;
}

.mw-auth-body {
  padding: 24px 24px 20px;
  display: flex;
  flex-direction: column;
  gap: 20px;
}

.mw-brand {
  display: flex;
  align-items: center;
  gap: 12px;
}

.mw-brand h2 {
  font-size: 1.32rem;
  font-weight: 800;
  line-height: 1.15;
  color: #2C2B28;
}

.mw-brand p {
  font-size: 0.78rem;
  margin-top: 1px;
}

.mw-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.mw-label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.mw-caps-badge {
  padding: 1px 7px;
  background: #F6D992;
  border: 1.5px solid #2C2B28;
  border-radius: 5px;
  font-size: 0.62rem;
  font-weight: 800;
  color: #2C2B28;
}

.mw-pw-box {
  position: relative;
  display: flex;
  align-items: center;
}

.mw-pw-input {
  padding-right: 42px;
}

/* Single Clean Centered Eye Icon Button */
.mw-pw-eye {
  position: absolute;
  right: 6px;
  top: 50%;
  transform: translateY(-50%);
  width: 30px;
  height: 30px;
  display: grid;
  place-items: center;
  background: transparent;
  border: 0;
  border-radius: 6px;
  color: #5A5750;
  cursor: pointer;
  transition: color 0.12s ease, background-color 0.12s ease;
}

.mw-pw-eye:hover {
  color: #2C2B28;
  background: #F3ECDD;
}

.mw-submit {
  margin-top: 4px;
  padding: 0.68rem 1.2rem;
  font-size: 0.88rem;
}

/* Subtle Single-Line Quick Agent Link Row */
.mw-agent-line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-top: 14px;
  border-top: 1.5px dashed rgba(44, 43, 40, 0.22);
  font-size: 0.74rem;
  font-weight: 700;
  color: #76736A;
}

.mw-agent-links {
  display: flex;
  gap: 6px;
}

.mw-link-chip {
  padding: 3px 10px;
  background: #FFFDF7;
  border: 1.5px solid #2C2B28;
  border-radius: 6px;
  font-size: 0.7rem;
  font-weight: 700;
  color: #2C2B28;
  cursor: pointer;
  transition: background-color 0.12s ease, transform 0.1s ease;
}

.mw-link-chip:hover {
  background: #C2E5EC;
  transform: translateY(-1px);
}

.mw-link-chip.is-copied {
  background: #C4ECD6;
}
</style>

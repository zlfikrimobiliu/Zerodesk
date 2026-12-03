<script setup>
defineProps({
  size: {
    type: Number,
    default: 40,
  },
})
</script>

<template>
  <span
    class="zd-logo"
    :style="{ width: size + 'px', height: size + 'px' }"
    aria-hidden="true"
  >
    <svg viewBox="0 0 44 44" width="100%" height="100%" fill="none">
      <!-- Retro Desktop Monitor Frame -->
      <rect
        x="4"
        y="5"
        width="36"
        height="27"
        rx="6"
        fill="#FAF5E8"
        stroke="#2C2B28"
        stroke-width="2.4"
      />
      <!-- Pastel Aqua Screen -->
      <rect
        x="8"
        y="9"
        width="28"
        height="19"
        rx="3"
        fill="#C2E5EC"
        stroke="#2C2B28"
        stroke-width="2"
      />
      <!-- Mini Connected Remote Window inside Screen -->
      <rect
        x="11"
        y="12"
        width="13"
        height="9"
        rx="1.8"
        fill="#FFFDF7"
        stroke="#2C2B28"
        stroke-width="1.6"
      />
      <line x1="11" y1="15.2" x2="24" y2="15.2" stroke="#2C2B28" stroke-width="1.4" />
      <!-- Tactile Remote Control Cursor Arrow -->
      <path
        d="M23 16 L32 19.5 L28 21.3 L29.8 25.2 L27.2 26.4 L25.4 22.5 L23 25 Z"
        fill="#F6D992"
        stroke="#2C2B28"
        stroke-width="1.7"
        stroke-linejoin="round"
      />
      <!-- Monitor Stand -->
      <path
        d="M17 32 L15 38.5 H29 L27 32 Z"
        fill="#C4ECD6"
        stroke="#2C2B28"
        stroke-width="2.2"
        stroke-linejoin="round"
      />
      <line x1="12" y1="38.5" x2="32" y2="38.5" stroke="#2C2B28" stroke-width="2.4" stroke-linecap="round" />
    </svg>
  </span>
</template>

<style scoped>
.zd-logo {
  display: inline-grid;
  place-items: center;
  flex: none;
  filter: drop-shadow(2px 2px 0 #2c2b28);
}
</style>

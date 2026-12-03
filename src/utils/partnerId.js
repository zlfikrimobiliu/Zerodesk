function fnv32(str, seed) {
  let h = seed >>> 0
  for (let i = 0; i < str.length; i += 1) {
    h ^= str.charCodeAt(i) & 0xff
    h = Math.imul(h, 0x01000193) >>> 0
  }
  return h >>> 0
}

export function normalizeSeed(mac = '', hostname = '') {
  const cleanMac = String(mac || '')
    .replace(/[^0-9a-fA-F]/g, '')
    .toUpperCase()
  if (cleanMac.length >= 6 && /[1-9A-F]/.test(cleanMac)) {
    return cleanMac
  }
  const cleanHost = String(hostname || '')
    .trim()
    .toUpperCase()
  if (cleanHost) return cleanHost
  return 'ZEROLOGIC-DEFAULT'
}

export function deriveCredentials(mac = '', hostname = '') {
  const seed = normalizeSeed(mac, hostname)
  const idNum = 100000000 + (fnv32(seed, 0x811c9dc5) % 900000000)
  const pwNum = 10000 + (fnv32(seed, 0x9e3779b9) % 90000)
  return {
    partnerId: String(idNum),
    password: String(pwNum),
  }
}

export function cleanPartnerId(raw = '') {
  return String(raw || '').replace(/\D+/g, '').slice(0, 9)
}

export function formatPartnerId(raw = '') {
  const digits = cleanPartnerId(raw)
  if (!digits) return '—'
  if (digits.length <= 3) return digits
  if (digits.length <= 6) return `${digits.slice(0, 3)} ${digits.slice(3)}`
  return `${digits.slice(0, 3)} ${digits.slice(3, 6)} ${digits.slice(6, 9)}`
}

export function devicePartnerId(device) {
  if (!device) return ''
  const fromBe = cleanPartnerId(device.partnerId || device.partner_id || '')
  if (fromBe.length === 9) return fromBe
  return deriveCredentials(device.macAddress, device.hostname || device.name).partnerId
}

export function devicePartnerIdDisplay(device) {
  if (!device) return '—'
  return formatPartnerId(devicePartnerId(device))
}

export function deviceAccessPassword(device) {
  if (!device) return ''
  const fromBe = String(device.accessPassword || device.access_password || '').trim()
  if (fromBe) return fromBe
  return deriveCredentials(device.macAddress, device.hostname || device.name).password
}

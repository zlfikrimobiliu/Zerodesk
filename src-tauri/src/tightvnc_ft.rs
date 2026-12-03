use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::clipboard::{b64_decode, b64_encode};

const FT_COMP_SUPPORT_REQ: u32 = 0xFC00_0100;
const FT_COMP_SUPPORT_REP: u32 = 0xFC00_0101;
const FT_FILE_LIST_REQ: u32 = 0xFC00_0102;
const FT_FILE_LIST_REP: u32 = 0xFC00_0103;
const FT_MD5_REP: u32 = 0xFC00_0105;
const FT_UPLOAD_START_REQ: u32 = 0xFC00_0106;
const FT_UPLOAD_START_REP: u32 = 0xFC00_0107;
const FT_UPLOAD_DATA_REQ: u32 = 0xFC00_0108;
const FT_UPLOAD_DATA_REP: u32 = 0xFC00_0109;
const FT_UPLOAD_END_REQ: u32 = 0xFC00_010A;
const FT_UPLOAD_END_REP: u32 = 0xFC00_010B;
const FT_DOWNLOAD_START_REQ: u32 = 0xFC00_010C;
const FT_DOWNLOAD_START_REP: u32 = 0xFC00_010D;
const FT_DOWNLOAD_DATA_REQ: u32 = 0xFC00_010E;
const FT_DOWNLOAD_DATA_REP: u32 = 0xFC00_010F;
const FT_DOWNLOAD_END_REP: u32 = 0xFC00_0110;
const FT_MKDIR_REQ: u32 = 0xFC00_0111;
const FT_MKDIR_REP: u32 = 0xFC00_0112;
const FT_REMOVE_REQ: u32 = 0xFC00_0113;
const FT_REMOVE_REP: u32 = 0xFC00_0114;
const FT_RENAME_REQ: u32 = 0xFC00_0115;
const FT_RENAME_REP: u32 = 0xFC00_0116;
const FT_DIRSIZE_REP: u32 = 0xFC00_0118;
const FT_LAST_REQ_FAILED_REP: u32 = 0xFC00_0119;

const MAX_READ_BYTES: usize = 60 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;

// Standard FIPS 46-3 DES tables (used by VNC authentication with bit-reversed key bytes)
const IP: [u8; 64] = [
  58, 50, 42, 34, 26, 18, 10, 2, 60, 52, 44, 36, 28, 20, 12, 4,
  62, 54, 46, 38, 30, 22, 14, 6, 64, 56, 48, 40, 32, 24, 16, 8,
  57, 49, 41, 33, 25, 17, 9, 1, 59, 51, 43, 35, 27, 19, 11, 3,
  61, 53, 45, 37, 29, 21, 13, 5, 63, 55, 47, 39, 31, 23, 15, 7,
];

const FP: [u8; 64] = [
  40, 8, 48, 16, 56, 24, 64, 32, 39, 7, 47, 15, 55, 23, 63, 31,
  38, 6, 46, 14, 54, 22, 62, 30, 37, 5, 45, 13, 53, 21, 61, 29,
  36, 4, 44, 12, 52, 20, 60, 28, 35, 3, 43, 11, 51, 19, 59, 27,
  34, 2, 42, 10, 50, 18, 58, 26, 33, 1, 41, 9, 49, 17, 57, 25,
];

const E_TABLE: [u8; 48] = [
  32, 1, 2, 3, 4, 5, 4, 5, 6, 7, 8, 9,
  8, 9, 10, 11, 12, 13, 12, 13, 14, 15, 16, 17,
  16, 17, 18, 19, 20, 21, 20, 21, 22, 23, 24, 25,
  24, 25, 26, 27, 28, 29, 28, 29, 30, 31, 32, 1,
];

const P_TABLE: [u8; 32] = [
  16, 7, 20, 21, 29, 12, 28, 17, 1, 15, 23, 26, 5, 18, 31, 10,
  2, 8, 24, 14, 32, 27, 3, 9, 19, 13, 30, 6, 22, 11, 4, 25,
];

const PC1: [u8; 56] = [
  57, 49, 41, 33, 25, 17, 9, 1, 58, 50, 42, 34, 26, 18,
  10, 2, 59, 51, 43, 35, 27, 19, 11, 3, 60, 52, 44, 36,
  63, 55, 47, 39, 31, 23, 15, 7, 62, 54, 46, 38, 30, 22,
  14, 6, 61, 53, 45, 37, 29, 21, 13, 5, 28, 20, 12, 4,
];

const PC2: [u8; 48] = [
  14, 17, 11, 24, 1, 5, 3, 28, 15, 6, 21, 10,
  23, 19, 12, 4, 26, 8, 16, 7, 27, 20, 13, 2,
  41, 52, 31, 37, 47, 55, 30, 40, 51, 45, 33, 48,
  44, 49, 39, 56, 34, 53, 46, 42, 50, 36, 29, 32,
];

const SHIFTS: [u8; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];

const SBOX: [[[u8; 16]; 4]; 8] = [
  [
    [14, 4, 13, 1, 2, 15, 11, 8, 3, 10, 6, 12, 5, 9, 0, 7],
    [0, 15, 7, 4, 14, 2, 13, 1, 10, 6, 12, 11, 9, 5, 3, 8],
    [4, 1, 14, 8, 13, 6, 2, 11, 15, 12, 9, 7, 3, 10, 5, 0],
    [15, 12, 8, 2, 4, 9, 1, 7, 5, 11, 3, 14, 10, 0, 6, 13],
  ],
  [
    [15, 1, 8, 14, 6, 11, 3, 4, 9, 7, 2, 13, 12, 0, 5, 10],
    [3, 13, 4, 7, 15, 2, 8, 14, 12, 0, 1, 10, 6, 9, 11, 5],
    [0, 14, 7, 11, 10, 4, 13, 1, 5, 8, 12, 6, 9, 3, 2, 15],
    [13, 8, 10, 1, 3, 15, 4, 2, 11, 6, 7, 12, 0, 5, 14, 9],
  ],
  [
    [10, 0, 9, 14, 6, 3, 15, 5, 1, 13, 12, 7, 11, 4, 2, 8],
    [13, 7, 0, 9, 3, 4, 6, 10, 2, 8, 5, 14, 12, 11, 15, 1],
    [13, 6, 4, 9, 8, 15, 3, 0, 11, 1, 2, 12, 5, 10, 14, 7],
    [1, 10, 13, 0, 6, 9, 8, 7, 4, 15, 14, 3, 11, 5, 2, 12],
  ],
  [
    [7, 13, 14, 3, 0, 6, 9, 10, 1, 2, 8, 5, 11, 12, 4, 15],
    [13, 8, 11, 5, 6, 15, 0, 3, 4, 7, 2, 12, 1, 10, 14, 9],
    [10, 6, 9, 0, 12, 11, 7, 13, 15, 1, 3, 14, 5, 2, 8, 4],
    [3, 15, 0, 6, 10, 1, 13, 8, 9, 4, 5, 11, 12, 7, 2, 14],
  ],
  [
    [2, 12, 4, 1, 7, 10, 11, 6, 8, 5, 3, 15, 13, 0, 14, 9],
    [14, 11, 2, 12, 4, 7, 13, 1, 5, 0, 15, 10, 3, 9, 8, 6],
    [4, 2, 1, 11, 10, 13, 7, 8, 15, 9, 12, 5, 6, 3, 0, 14],
    [11, 8, 12, 7, 1, 14, 2, 13, 6, 15, 0, 9, 10, 4, 5, 3],
  ],
  [
    [12, 1, 10, 15, 9, 2, 6, 8, 0, 13, 3, 4, 14, 7, 5, 11],
    [10, 15, 4, 2, 7, 12, 9, 5, 6, 1, 13, 14, 0, 11, 3, 8],
    [9, 14, 15, 5, 2, 8, 12, 3, 7, 0, 4, 10, 1, 13, 11, 6],
    [4, 3, 2, 12, 9, 5, 15, 10, 11, 14, 1, 7, 6, 0, 8, 13],
  ],
  [
    [4, 11, 2, 14, 15, 0, 8, 13, 3, 12, 9, 7, 5, 10, 6, 1],
    [13, 0, 11, 7, 4, 9, 1, 10, 14, 3, 5, 12, 2, 15, 8, 6],
    [1, 4, 11, 13, 12, 3, 7, 14, 10, 15, 6, 8, 0, 5, 9, 2],
    [6, 11, 13, 8, 1, 4, 10, 7, 9, 5, 0, 15, 14, 2, 3, 12],
  ],
  [
    [13, 2, 8, 4, 6, 15, 11, 1, 10, 9, 3, 14, 5, 0, 12, 7],
    [1, 15, 13, 8, 10, 3, 7, 4, 12, 5, 6, 11, 0, 14, 9, 2],
    [7, 11, 4, 1, 9, 12, 14, 2, 0, 6, 10, 13, 15, 3, 5, 8],
    [2, 1, 14, 7, 4, 10, 8, 13, 15, 12, 9, 0, 3, 5, 6, 11],
  ],
];

fn permute(src: u64, src_bits: u8, table: &[u8]) -> u64 {
  let mut out = 0u64;
  for &pos in table {
    out <<= 1;
    let shift = src_bits - pos;
    out |= (src >> shift) & 1;
  }
  out
}

fn des_encrypt_block(block: [u8; 8], key: [u8; 8]) -> [u8; 8] {
  let k64 = u64::from_be_bytes(key);
  let k56 = permute(k64, 64, &PC1);
  let mut c = ((k56 >> 28) & 0x0FFF_FFFF) as u32;
  let mut d = (k56 & 0x0FFF_FFFF) as u32;
  let mut subkeys = [0u64; 16];
  for (i, &sh) in SHIFTS.iter().enumerate() {
    c = ((c << sh) | (c >> (28 - sh))) & 0x0FFF_FFFF;
    d = ((d << sh) | (d >> (28 - sh))) & 0x0FFF_FFFF;
    let cd = ((c as u64) << 28) | (d as u64);
    subkeys[i] = permute(cd, 56, &PC2);
  }

  let b64 = u64::from_be_bytes(block);
  let ip = permute(b64, 64, &IP);
  let mut l = (ip >> 32) as u32;
  let mut r = (ip & 0xFFFF_FFFF) as u32;

  for &sk in &subkeys {
    let er = permute(r as u64, 32, &E_TABLE) ^ sk;
    let mut s_out = 0u32;
    for box_idx in 0..8 {
      let six = ((er >> (42 - box_idx * 6)) & 0x3F) as u8;
      let row = (((six & 0x20) >> 4) | (six & 0x01)) as usize;
      let col = ((six >> 1) & 0x0F) as usize;
      s_out = (s_out << 4) | (SBOX[box_idx][row][col] as u32);
    }
    let f = permute(s_out as u64, 32, &P_TABLE) as u32;
    let next_l = r;
    r = l ^ f;
    l = next_l;
  }

  let pre_fp = ((r as u64) << 32) | (l as u64);
  let fp = permute(pre_fp, 64, &FP);
  fp.to_be_bytes()
}

fn vnc_des_encrypt_challenge(password: &str, challenge: &[u8; 16]) -> [u8; 16] {
  let mut key = [0u8; 8];
  for (i, b) in password.as_bytes().iter().take(8).enumerate() {
    key[i] = b.reverse_bits();
  }
  let mut b1 = [0u8; 8];
  let mut b2 = [0u8; 8];
  b1.copy_from_slice(&challenge[0..8]);
  b2.copy_from_slice(&challenge[8..16]);
  let e1 = des_encrypt_block(b1, key);
  let e2 = des_encrypt_block(b2, key);
  let mut out = [0u8; 16];
  out[0..8].copy_from_slice(&e1);
  out[8..16].copy_from_slice(&e2);
  out
}

struct TightFtConn {
  tcp: TcpStream,
}

impl TightFtConn {
  fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), String> {
    self.tcp.read_exact(buf).map_err(|e| e.to_string())
  }

  fn read_u8(&mut self) -> Result<u8, String> {
    let mut b = [0u8; 1];
    self.read_exact(&mut b)?;
    Ok(b[0])
  }

  fn read_u16(&mut self) -> Result<u16, String> {
    let mut b = [0u8; 2];
    self.read_exact(&mut b)?;
    Ok(u16::from_be_bytes(b))
  }

  fn read_u32(&mut self) -> Result<u32, String> {
    let mut b = [0u8; 4];
    self.read_exact(&mut b)?;
    Ok(u32::from_be_bytes(b))
  }

  fn read_u64(&mut self) -> Result<u64, String> {
    let mut b = [0u8; 8];
    self.read_exact(&mut b)?;
    Ok(u64::from_be_bytes(b))
  }

  fn read_utf8(&mut self) -> Result<String, String> {
    let len = self.read_u32()? as usize;
    if len > 65536 {
      return Err("String UTF8 TightVNC terlalu panjang".into());
    }
    let mut buf = vec![0u8; len];
    if len > 0 {
      self.read_exact(&mut buf)?;
    }
    Ok(String::from_utf8_lossy(&buf).to_string())
  }

  fn skip(&mut self, len: usize) -> Result<(), String> {
    let mut buf = vec![0u8; len];
    if len > 0 {
      self.read_exact(&mut buf)?;
    }
    Ok(())
  }

  fn write_all(&mut self, buf: &[u8]) -> Result<(), String> {
    self.tcp.write_all(buf).map_err(|e| e.to_string())?;
    self.tcp.flush().map_err(|e| e.to_string())
  }

  fn push_utf8(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
  }

  /// Reads the next TightVNC File Transfer reply (`0xFC0001xx`),
  /// skipping any unsolicited standard RFB Bell (2) or ServerCutText (3) messages.
  fn read_ft_reply_id(&mut self) -> Result<u32, String> {
    loop {
      let b0 = self.read_u8()?;
      match b0 {
        0xFC => {
          let mut rest = [0u8; 3];
          self.read_exact(&mut rest)?;
          let id = u32::from_be_bytes([0xFC, rest[0], rest[1], rest[2]]);
          if id == FT_LAST_REQ_FAILED_REP {
            let reason = self.read_utf8()?;
            return Err(if reason.is_empty() {
              "Operasi ditolak oleh TightVNC Server.".into()
            } else {
              reason
            });
          }
          return Ok(id);
        }
        2 => {
          // RFB Bell (no payload)
          continue;
        }
        3 => {
          // RFB ServerCutText: 3 bytes padding + u32 len + text
          self.skip(3)?;
          let len = self.read_u32()? as usize;
          if len <= 16 * 1024 * 1024 {
            self.skip(len)?;
          }
          continue;
        }
        other => {
          return Err(format!("Pesan RFB tidak terduga dari server (0x{other:02X})"));
        }
      }
    }
  }
}

pub enum TightConnectErr {
  NotSupported(String),
  AuthRequired(String),
  Failed(String),
}

fn connect_tightvnc(ip: Ipv4Addr, port: u16, password: &str) -> Result<TightFtConn, TightConnectErr> {
  let addr = SocketAddr::from((ip, if port == 0 { 5900 } else { port }));
  let tcp = TcpStream::connect_timeout(&addr, Duration::from_millis(1200))
    .map_err(|e| TightConnectErr::NotSupported(format!("Port VNC {addr} tidak terbuka: {e}")))?;
  let _ = tcp.set_nodelay(true);
  let _ = tcp.set_read_timeout(Some(Duration::from_secs(8)));
  let _ = tcp.set_write_timeout(Some(Duration::from_secs(8)));

  let mut conn = TightFtConn { tcp };

  // 1. ProtocolVersion handshake (12 bytes)
  let mut ver = [0u8; 12];
  conn
    .read_exact(&mut ver)
    .map_err(TightConnectErr::NotSupported)?;
  if !ver.starts_with(b"RFB 003.") {
    return Err(TightConnectErr::NotSupported("Bukan server RFB/VNC.".into()));
  }
  conn
    .write_all(b"RFB 003.008\n")
    .map_err(TightConnectErr::NotSupported)?;

  // 2. Security types
  let n_sec = conn.read_u8().map_err(TightConnectErr::NotSupported)? as usize;
  if n_sec == 0 {
    let reason = conn.read_utf8().unwrap_or_else(|_| "Koneksi VNC ditolak.".into());
    return Err(TightConnectErr::Failed(reason));
  }
  let mut sec_types = vec![0u8; n_sec];
  conn
    .read_exact(&mut sec_types)
    .map_err(TightConnectErr::NotSupported)?;

  // Check for SecurityDefs::TIGHT (16)
  if !sec_types.contains(&16) {
    return Err(TightConnectErr::NotSupported(
      "Server VNC di PC ini bukan TightVNC (tidak punya ekstensi Tight File Transfer tipe 16).".into(),
    ));
  }

  // Select SecurityDefs::TIGHT (16)
  conn
    .write_all(&[16u8])
    .map_err(TightConnectErr::NotSupported)?;

  // 3. Tunneling capabilities
  let n_tunnels = conn.read_u32().map_err(TightConnectErr::NotSupported)? as usize;
  if n_tunnels > 0 {
    conn
      .skip(n_tunnels * 16)
      .map_err(TightConnectErr::NotSupported)?;
    conn
      .write_all(&0u32.to_be_bytes())
      .map_err(TightConnectErr::NotSupported)?;
  }

  // 4. Authentication capabilities
  let n_auth = conn.read_u32().map_err(TightConnectErr::NotSupported)? as usize;
  if n_auth > 0 {
    let mut auth_codes = Vec::with_capacity(n_auth);
    for _ in 0..n_auth {
      let code = conn.read_u32().map_err(TightConnectErr::NotSupported)?;
      conn.skip(12).map_err(TightConnectErr::NotSupported)?;
      auth_codes.push(code);
    }

    if auth_codes.contains(&1) {
      // AuthDefs::NONE (1)
      conn
        .write_all(&1u32.to_be_bytes())
        .map_err(TightConnectErr::Failed)?;
      let status = conn.read_u32().map_err(TightConnectErr::Failed)?;
      if status != 0 {
        let reason = conn.read_utf8().unwrap_or_else(|_| "Autentikasi ditolak.".into());
        return Err(TightConnectErr::AuthRequired(reason));
      }
    } else if auth_codes.contains(&2) {
      // AuthDefs::VNC (2)
      conn
        .write_all(&2u32.to_be_bytes())
        .map_err(TightConnectErr::Failed)?;
      let mut challenge = [0u8; 16];
      conn
        .read_exact(&mut challenge)
        .map_err(TightConnectErr::Failed)?;
      let resp = vnc_des_encrypt_challenge(password, &challenge);
      conn.write_all(&resp).map_err(TightConnectErr::Failed)?;
      let status = conn.read_u32().map_err(TightConnectErr::Failed)?;
      if status != 0 {
        let reason = conn
          .read_utf8()
          .unwrap_or_else(|_| "Password TightVNC salah atau kosong.".into());
        return Err(TightConnectErr::AuthRequired(format!(
          "Password TightVNC ditolak ({reason}). Isi Password VNC PC ini."
        )));
      }
    } else {
      return Err(TightConnectErr::NotSupported(
        "Metode autentikasi TightVNC tidak didukung.".into(),
      ));
    }
  }

  // 5. ClientInit (shared = 1)
  conn.write_all(&[1u8]).map_err(TightConnectErr::Failed)?;

  // 6. ServerInit (20 bytes fb info + desktop name)
  conn.skip(20).map_err(TightConnectErr::Failed)?;
  let desk_len = conn.read_u32().map_err(TightConnectErr::Failed)? as usize;
  if desk_len > 65536 {
    return Err(TightConnectErr::Failed("Nama desktop VNC tidak valid.".into()));
  }
  conn.skip(desk_len).map_err(TightConnectErr::Failed)?;

  // 7. TightVNC InteractionCaps
  let n_s2c = conn.read_u16().map_err(TightConnectErr::Failed)? as usize;
  let n_c2s = conn.read_u16().map_err(TightConnectErr::Failed)? as usize;
  let n_enc = conn.read_u16().map_err(TightConnectErr::Failed)? as usize;
  let _pad = conn.read_u16().map_err(TightConnectErr::Failed)?;

  conn.skip(n_s2c * 16).map_err(TightConnectErr::Failed)?;
  let mut has_file_list_cap = false;
  for _ in 0..n_c2s {
    let code = conn.read_u32().map_err(TightConnectErr::Failed)?;
    conn.skip(12).map_err(TightConnectErr::Failed)?;
    if code == FT_FILE_LIST_REQ {
      has_file_list_cap = true;
    }
  }
  conn.skip(n_enc * 16).map_err(TightConnectErr::Failed)?;

  if !has_file_list_cap {
    return Err(TightConnectErr::Failed(
      "File Transfer dinonaktifkan di pengaturan TightVNC Server PC tersebut (Enable file transfers belum dicentang).".into(),
    ));
  }

  Ok(conn)
}

/// Converts a UI path (`"C:\\"`, `"C:\\Users\\Foo"`, `"/"`, `""`) into TightVNC FT wire path (`"/C:"`, `"/C:/Users/Foo"`, `"/"`).
fn to_ft_path(ui_path: &str) -> String {
  let trimmed = ui_path.trim().replace('\\', "/");
  let clean = trimmed.trim_matches('/');
  if clean.is_empty() {
    "/".to_string()
  } else {
    format!("/{clean}")
  }
}

/// Converts a TightVNC FT folder path (`"/C:"`, `"/C:/Users"`) into display Windows path (`"C:\\"`, `"C:\\Users"`).
fn ft_to_ui_path(ft_path: &str) -> String {
  let clean = ft_path.trim().trim_matches('/');
  if clean.is_empty() {
    return String::new();
  }
  let bytes = clean.as_bytes();
  if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
    let letter = (bytes[0] as char).to_ascii_uppercase();
    let rest = clean[2..].trim_matches('/');
    if rest.is_empty() {
      format!(r"{letter}:\")
    } else {
      format!(r"{letter}:\{}", rest.replace('/', r"\"))
    }
  } else {
    format!("/{clean}")
  }
}

fn ft_join_child(parent_ft: &str, child_name: &str) -> String {
  let p = parent_ft.trim_end_matches('/');
  let c = child_name.trim_matches('/');
  if p.is_empty() || p == "/" {
    format!("/{c}")
  } else {
    format!("{p}/{c}")
  }
}

fn ui_parent_of(ui_path: &str) -> String {
  let ft = to_ft_path(ui_path);
  let clean = ft.trim_matches('/');
  if clean.is_empty() {
    return String::new();
  }
  if let Some((parent, _)) = clean.rsplit_once('/') {
    ft_to_ui_path(&format!("/{parent}"))
  } else {
    String::new()
  }
}

struct RawFtEntry {
  name: String,
  size: u64,
  modified_ms: u64,
  is_dir: bool,
}

fn ft_list_raw(conn: &mut TightFtConn, ft_path: &str) -> Result<Vec<RawFtEntry>, String> {
  let mut pkt = Vec::with_capacity(16 + ft_path.len());
  pkt.extend_from_slice(&FT_FILE_LIST_REQ.to_be_bytes());
  pkt.push(0u8); // compressionLevel = 0 (uncompressed)
  TightFtConn::push_utf8(&mut pkt, ft_path);
  conn.write_all(&pkt)?;

  let rep_id = conn.read_ft_reply_id()?;
  if rep_id != FT_FILE_LIST_REP {
    return Err(format!("Balasan FILE_LIST tidak sesuai (0x{rep_id:08X})"));
  }
  let comp_level = conn.read_u8()?;
  let comp_size = conn.read_u32()? as usize;
  let _uncomp_size = conn.read_u32()? as usize;
  if comp_level != 0 {
    return Err("Server memaksa kompresi padahal level 0 diminta.".into());
  }
  if comp_size > 32 * 1024 * 1024 {
    return Err("Daftar file terlalu besar.".into());
  }
  let mut data = vec![0u8; comp_size];
  if comp_size > 0 {
    conn.read_exact(&mut data)?;
  }

  let mut cur = &data[..];
  if cur.len() < 4 {
    return Ok(Vec::new());
  }
  let count = u32::from_be_bytes([cur[0], cur[1], cur[2], cur[3]]) as usize;
  cur = &cur[4..];

  let mut out = Vec::with_capacity(count.min(16384));
  for _ in 0..count {
    if cur.len() < 22 {
      break;
    }
    let size = u64::from_be_bytes([cur[0], cur[1], cur[2], cur[3], cur[4], cur[5], cur[6], cur[7]]);
    let modified_ms =
      u64::from_be_bytes([cur[8], cur[9], cur[10], cur[11], cur[12], cur[13], cur[14], cur[15]]);
    let flags = u16::from_be_bytes([cur[16], cur[17]]);
    let name_len = u32::from_be_bytes([cur[18], cur[19], cur[20], cur[21]]) as usize;
    cur = &cur[22..];
    if cur.len() < name_len {
      break;
    }
    let name = String::from_utf8_lossy(&cur[..name_len]).to_string();
    cur = &cur[name_len..];
    let is_dir = (flags & 0x1) != 0;
    out.push(RawFtEntry {
      name,
      size: if is_dir { 0 } else { size },
      modified_ms,
      is_dir,
    });
  }
  Ok(out)
}

fn ft_download_bytes(conn: &mut TightFtConn, ft_path: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
  let mut pkt = Vec::with_capacity(16 + ft_path.len());
  pkt.extend_from_slice(&FT_DOWNLOAD_START_REQ.to_be_bytes());
  TightFtConn::push_utf8(&mut pkt, ft_path);
  pkt.extend_from_slice(&0u64.to_be_bytes()); // initialOffset = 0
  conn.write_all(&pkt)?;

  let rep_id = conn.read_ft_reply_id()?;
  if rep_id != FT_DOWNLOAD_START_REP {
    return Err(format!("Gagal memulai download TightVNC (0x{rep_id:08X})"));
  }

  let mut out = Vec::new();
  let chunk_req_size: u32 = 65536;
  loop {
    let mut dreq = Vec::with_capacity(9);
    dreq.extend_from_slice(&FT_DOWNLOAD_DATA_REQ.to_be_bytes());
    dreq.push(0u8); // compressionLevel = 0
    dreq.extend_from_slice(&chunk_req_size.to_be_bytes());
    conn.write_all(&dreq)?;

    let did = conn.read_ft_reply_id()?;
    if did == FT_DOWNLOAD_END_REP {
      let _flags = conn.read_u8()?;
      let _mod_time = conn.read_u64()?;
      break;
    }
    if did != FT_DOWNLOAD_DATA_REP {
      return Err(format!("Balasan DOWNLOAD_DATA tidak sesuai (0x{did:08X})"));
    }
    let _comp = conn.read_u8()?;
    let comp_sz = conn.read_u32()? as usize;
    let _uncomp_sz = conn.read_u32()? as usize;
    if out.len() + comp_sz > max_bytes {
      return Err(format!("Ukuran file melebihi batas ({} MB).", max_bytes / (1024 * 1024)));
    }
    if comp_sz > 0 {
      let start = out.len();
      out.resize(start + comp_sz, 0);
      conn.read_exact(&mut out[start..])?;
    }
  }
  Ok(out)
}

fn ft_upload_bytes(conn: &mut TightFtConn, ft_path: &str, bytes: &[u8]) -> Result<(), String> {
  let mut pkt = Vec::with_capacity(16 + ft_path.len());
  pkt.extend_from_slice(&FT_UPLOAD_START_REQ.to_be_bytes());
  TightFtConn::push_utf8(&mut pkt, ft_path);
  pkt.push(1u8); // uploadFlags = 1 (overwrite / truncate)
  pkt.extend_from_slice(&0u64.to_be_bytes()); // initialOffset = 0
  conn.write_all(&pkt)?;

  let rep_id = conn.read_ft_reply_id()?;
  if rep_id != FT_UPLOAD_START_REP {
    return Err(format!("Gagal memulai upload TightVNC (0x{rep_id:08X})"));
  }

  for chunk in bytes.chunks(32768) {
    let sz = chunk.len() as u32;
    let mut dreq = Vec::with_capacity(13 + chunk.len());
    dreq.extend_from_slice(&FT_UPLOAD_DATA_REQ.to_be_bytes());
    dreq.push(0u8); // compressionLevel = 0
    dreq.extend_from_slice(&sz.to_be_bytes());
    dreq.extend_from_slice(&sz.to_be_bytes());
    dreq.extend_from_slice(chunk);
    conn.write_all(&dreq)?;

    let did = conn.read_ft_reply_id()?;
    if did != FT_UPLOAD_DATA_REP {
      return Err(format!("Gagal menulis potongan upload TightVNC (0x{did:08X})"));
    }
  }

  let now_ms = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_millis() as u64)
    .unwrap_or(0);
  let mut ereq = Vec::with_capacity(14);
  ereq.extend_from_slice(&FT_UPLOAD_END_REQ.to_be_bytes());
  ereq.extend_from_slice(&0u16.to_be_bytes()); // fileFlags
  ereq.extend_from_slice(&now_ms.to_be_bytes());
  conn.write_all(&ereq)?;

  let eid = conn.read_ft_reply_id()?;
  if eid != FT_UPLOAD_END_REP {
    return Err(format!("Gagal menyelesaikan upload TightVNC (0x{eid:08X})"));
  }
  Ok(())
}

fn ft_remove_once(conn: &mut TightFtConn, ft_path: &str) -> Result<(), String> {
  let mut pkt = Vec::with_capacity(8 + ft_path.len());
  pkt.extend_from_slice(&FT_REMOVE_REQ.to_be_bytes());
  TightFtConn::push_utf8(&mut pkt, ft_path);
  conn.write_all(&pkt)?;
  let rep_id = conn.read_ft_reply_id()?;
  if rep_id != FT_REMOVE_REP {
    return Err(format!("Gagal menghapus {ft_path} (0x{rep_id:08X})"));
  }
  Ok(())
}

fn ft_remove_recursive(conn: &mut TightFtConn, ft_path: &str, depth: usize) -> Result<(), String> {
  if ft_remove_once(conn, ft_path).is_ok() {
    return Ok(());
  }
  if depth > 12 {
    return Err("Kedalaman sub-folder terlalu dalam untuk dihapus.".into());
  }
  if let Ok(children) = ft_list_raw(conn, ft_path) {
    for child in children {
      if child.name == "." || child.name == ".." {
        continue;
      }
      let child_ft = ft_join_child(ft_path, &child.name);
      if child.is_dir {
        ft_remove_recursive(conn, &child_ft, depth + 1)?;
      } else {
        ft_remove_once(conn, &child_ft)?;
      }
    }
  }
  ft_remove_once(conn, ft_path)
}

pub fn try_tightvnc_fs(ip: Ipv4Addr, port: u16, vnc_password: &str, req: &Value) -> Option<Value> {
  // Explicitly prevent noise warnings on unused constants
  let _ = (FT_COMP_SUPPORT_REQ, FT_COMP_SUPPORT_REP, FT_MD5_REP, FT_DIRSIZE_REP);

  let mut conn = match connect_tightvnc(ip, port, vnc_password) {
    Ok(c) => c,
    Err(TightConnectErr::NotSupported(reason)) => {
      let _ = reason.len();
      return None;
    }
    Err(TightConnectErr::AuthRequired(msg)) => {
      return Some(json!({
        "ok": false,
        "needVncAuth": true,
        "mode": "tightvnc",
        "error": msg,
      }));
    }
    Err(TightConnectErr::Failed(msg)) => {
      return Some(json!({
        "ok": false,
        "mode": "tightvnc",
        "error": msg,
      }));
    }
  };

  let action = req.get("action").and_then(|v| v.as_str()).unwrap_or("");
  let vpath = req.get("path").and_then(|v| v.as_str()).unwrap_or("");

  let result = match action {
    "disks" => match ft_list_raw(&mut conn, "/") {
      Ok(roots) => {
        let mut disks = Vec::new();
        for r in &roots {
          let name = r.name.trim().trim_end_matches(['\\', '/']).to_string();
          if name.len() == 2 && name.as_bytes()[1] == b':' {
            let letter = (name.as_bytes()[0] as char).to_ascii_uppercase();
            disks.push(json!({
              "name": format!("{letter}:"),
              "path": format!(r"{letter}:\"),
              "label": format!("Disk ({letter}:)"),
              "totalBytes": 0,
              "freeBytes": 0,
            }));
          }
        }
        if disks.is_empty() {
          disks.push(json!({
            "name": "/",
            "path": "/",
            "label": "Root (/)",
            "totalBytes": 0,
            "freeBytes": 0,
          }));
        }
        json!({
          "ok": true,
          "mode": "tightvnc",
          "disks": disks,
        })
      }
      Err(e) => json!({ "ok": false, "mode": "tightvnc", "error": e }),
    },
    "list" => {
      let target_ui = if vpath.trim().is_empty() { r"C:\" } else { vpath.trim() };
      let ft_path = to_ft_path(target_ui);
      match ft_list_raw(&mut conn, &ft_path) {
        Ok(items) => {
          let mut dirs: Vec<(String, Value)> = Vec::new();
          let mut files: Vec<(String, Value)> = Vec::new();
          for item in items {
            if item.name == "." || item.name == ".." {
              continue;
            }
            let child_ft = ft_join_child(&ft_path, &item.name);
            let child_ui = ft_to_ui_path(&child_ft);
            let row = json!({
              "name": item.name,
              "path": child_ui,
              "isDir": item.is_dir,
              "size": item.size,
              "modifiedMs": item.modified_ms,
            });
            let key = item.name.to_lowercase();
            if item.is_dir {
              dirs.push((key, row));
            } else {
              files.push((key, row));
            }
          }
          dirs.sort_by(|a, b| a.0.cmp(&b.0));
          files.sort_by(|a, b| a.0.cmp(&b.0));
          let mut entries = Vec::with_capacity(dirs.len() + files.len());
          for (_, v) in dirs {
            entries.push(v);
          }
          for (_, v) in files {
            entries.push(v);
          }
          let canonical_ui = ft_to_ui_path(&ft_path);
          json!({
            "ok": true,
            "mode": "tightvnc",
            "path": canonical_ui,
            "parent": ui_parent_of(&canonical_ui),
            "entries": entries,
          })
        }
        Err(e) => json!({ "ok": false, "mode": "tightvnc", "error": e }),
      }
    }
    "mkdir" => {
      let ft_path = to_ft_path(vpath);
      let mut pkt = Vec::with_capacity(8 + ft_path.len());
      pkt.extend_from_slice(&FT_MKDIR_REQ.to_be_bytes());
      TightFtConn::push_utf8(&mut pkt, &ft_path);
      match conn.write_all(&pkt).and_then(|_| conn.read_ft_reply_id()) {
        Ok(FT_MKDIR_REP) => json!({ "ok": true, "mode": "tightvnc" }),
        Ok(other) => json!({ "ok": false, "mode": "tightvnc", "error": format!("Balasan MKDIR tidak sesuai (0x{other:08X})") }),
        Err(e) => json!({ "ok": false, "mode": "tightvnc", "error": e }),
      }
    }
    "read_text" => {
      let ft_path = to_ft_path(vpath);
      match ft_download_bytes(&mut conn, &ft_path, MAX_TEXT_BYTES) {
        Ok(bytes) => json!({
          "ok": true,
          "mode": "tightvnc",
          "text": String::from_utf8_lossy(&bytes).to_string(),
        }),
        Err(e) => json!({ "ok": false, "mode": "tightvnc", "error": e }),
      }
    }
    "write_text" => {
      let text = req.get("text").and_then(|v| v.as_str()).unwrap_or("");
      let ft_path = to_ft_path(vpath);
      match ft_upload_bytes(&mut conn, &ft_path, text.as_bytes()) {
        Ok(()) => json!({ "ok": true, "mode": "tightvnc" }),
        Err(e) => json!({ "ok": false, "mode": "tightvnc", "error": e }),
      }
    }
    "upload" => {
      let data_b64 = req.get("dataB64").and_then(|v| v.as_str()).unwrap_or("");
      let bytes = b64_decode(data_b64);
      let ft_path = to_ft_path(vpath);
      match ft_upload_bytes(&mut conn, &ft_path, &bytes) {
        Ok(()) => json!({ "ok": true, "mode": "tightvnc", "size": bytes.len() }),
        Err(e) => json!({ "ok": false, "mode": "tightvnc", "error": e }),
      }
    }
    "download" => {
      let ft_path = to_ft_path(vpath);
      match ft_download_bytes(&mut conn, &ft_path, MAX_READ_BYTES) {
        Ok(bytes) => {
          let name = ft_path
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("download.bin")
            .to_string();
          json!({
            "ok": true,
            "mode": "tightvnc",
            "name": name,
            "size": bytes.len(),
            "dataB64": b64_encode(&bytes),
          })
        }
        Err(e) => json!({ "ok": false, "mode": "tightvnc", "error": e }),
      }
    }
    "rename" => {
      let new_v = req.get("newPath").and_then(|v| v.as_str()).unwrap_or("");
      let old_ft = to_ft_path(vpath);
      let new_ft = to_ft_path(new_v);
      let mut pkt = Vec::with_capacity(12 + old_ft.len() + new_ft.len());
      pkt.extend_from_slice(&FT_RENAME_REQ.to_be_bytes());
      TightFtConn::push_utf8(&mut pkt, &old_ft);
      TightFtConn::push_utf8(&mut pkt, &new_ft);
      match conn.write_all(&pkt).and_then(|_| conn.read_ft_reply_id()) {
        Ok(FT_RENAME_REP) => json!({ "ok": true, "mode": "tightvnc" }),
        Ok(other) => json!({ "ok": false, "mode": "tightvnc", "error": format!("Balasan RENAME tidak sesuai (0x{other:08X})") }),
        Err(e) => json!({ "ok": false, "mode": "tightvnc", "error": e }),
      }
    }
    "delete" => {
      let ft_path = to_ft_path(vpath);
      match ft_remove_recursive(&mut conn, &ft_path, 0) {
        Ok(()) => json!({ "ok": true, "mode": "tightvnc" }),
        Err(e) => json!({ "ok": false, "mode": "tightvnc", "error": e }),
      }
    }
    _ => json!({ "ok": false, "mode": "tightvnc", "error": format!("Aksi tidak dikenal: {action}") }),
  };

  Some(result)
}

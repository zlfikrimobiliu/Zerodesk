use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};
use tokio::net::TcpStream;
use tokio_tungstenite::{client_async, tungstenite::Message};

use crate::clipboard::{b64_decode, b64_encode};

const AGENT_LAN_PORT: u16 = 17443;
const MAX_READ_BYTES: usize = 60 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;

fn parse_lan_v4(host: &str) -> Result<Ipv4Addr, String> {
  let ip: Ipv4Addr = host
    .trim()
    .parse()
    .map_err(|_| "IP harus IPv4, contoh 192.168.0.29".to_string())?;
  if ip.is_loopback() || ip.is_private() || ip.is_link_local() {
    Ok(ip)
  } else {
    Err("Hanya IP LAN yang diizinkan.".into())
  }
}

fn is_self_ip(host: &str) -> bool {
  let h = host.trim();
  if h == "127.0.0.1" || h.eq_ignore_ascii_case("localhost") {
    return true;
  }
  crate::local_vnc::local_ipv4_list().iter().any(|ip| ip == h)
}

async fn try_agent_ws(ip: Ipv4Addr, req: &Value) -> Option<Value> {
  let addr = SocketAddr::from((ip, AGENT_LAN_PORT));
  let tcp = tokio::time::timeout(Duration::from_millis(550), TcpStream::connect(addr))
    .await
    .ok()?
    .ok()?;
  let _ = tcp.set_nodelay(true);
  let url = format!("ws://{ip}:{AGENT_LAN_PORT}/");
  let (ws, _) = tokio::time::timeout(Duration::from_millis(800), client_async(url, tcp))
    .await
    .ok()?
    .ok()?;
  let (mut sink, mut stream) = ws.split();
  let mut payload = req.clone();
  if let Some(obj) = payload.as_object_mut() {
    obj.insert("type".to_string(), json!("fs.op"));
  }
  sink
    .send(Message::Text(payload.to_string().into()))
    .await
    .ok()?;

  let reply = tokio::time::timeout(Duration::from_secs(15), async {
    while let Some(Ok(msg)) = stream.next().await {
      if let Message::Text(t) = msg {
        if let Ok(v) = serde_json::from_str::<Value>(&t) {
          return Some(v);
        }
      }
    }
    None
  })
  .await
  .ok()??;

  let _ = sink.close().await;
  Some(reply)
}

#[cfg(windows)]
fn smb_auth(ip: Ipv4Addr, user: &str, password: &str) {
  use std::os::windows::process::CommandExt;
  const CREATE_NO_WINDOW: u32 = 0x0800_0000;
  let u = user.trim();
  if u.is_empty() || password.is_empty() {
    return;
  }
  let ipc = format!(r"\\{ip}\IPC$");
  let user_arg = if u.contains('\\') || u.contains('@') {
    format!("/user:{u}")
  } else {
    format!(r"/user:{ip}\{u}")
  };
  let _ = std::process::Command::new("net")
    .args(["use", &ipc, &user_arg, password])
    .creation_flags(CREATE_NO_WINDOW)
    .output();
}

#[cfg(not(windows))]
fn smb_auth(_ip: Ipv4Addr, _user: &str, _password: &str) {}

fn to_real_path(host: &str, self_pc: bool, virtual_path: &str) -> PathBuf {
  let trimmed = virtual_path.trim();
  if self_pc {
    if trimmed.is_empty() {
      return PathBuf::from(r"C:\");
    }
    return PathBuf::from(trimmed);
  }
  if trimmed.starts_with(r"\\") {
    return PathBuf::from(trimmed);
  }
  let bytes = trimmed.as_bytes();
  if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
    let letter = (bytes[0] as char).to_ascii_uppercase();
    let rest = trimmed[2..].trim_start_matches(['\\', '/']);
    if rest.is_empty() {
      return PathBuf::from(format!(r"\\{host}\{letter}$"));
    }
    return PathBuf::from(format!(r"\\{host}\{letter}$\{}", rest.replace('/', r"\")));
  }
  let clean = trimmed.trim_start_matches(['\\', '/']);
  if clean.is_empty() {
    PathBuf::from(format!(r"\\{host}\C$"))
  } else {
    PathBuf::from(format!(r"\\{host}\{}", clean.replace('/', r"\")))
  }
}

fn to_virtual_path(host: &str, self_pc: bool, real_path: &Path) -> String {
  let s = real_path.to_string_lossy().to_string();
  if self_pc {
    return s;
  }
  let prefix = format!(r"\\{host}\");
  if let Some(rest) = s.strip_prefix(&prefix) {
    let b = rest.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b'$' {
      let letter = (b[0] as char).to_ascii_uppercase();
      let tail = rest[2..].trim_start_matches('\\');
      if tail.is_empty() {
        return format!(r"{letter}:\");
      }
      return format!(r"{letter}:\{tail}");
    }
  }
  s
}

fn virtual_parent(vpath: &str) -> String {
  let t = vpath.trim().trim_end_matches(['\\', '/']);
  if t.len() <= 2 && t.ends_with(':') {
    return String::new();
  }
  if t.starts_with(r"\\") {
    let parts: Vec<&str> = t.trim_start_matches(r"\\").split('\\').collect();
    if parts.len() <= 2 {
      return String::new();
    }
  }
  let p = Path::new(t);
  match p.parent() {
    Some(parent) if !parent.as_os_str().is_empty() && parent != p => {
      let mut out = parent.to_string_lossy().to_string();
      if out.len() == 2 && out.ends_with(':') {
        out.push('\\');
      }
      out
    }
    _ => String::new(),
  }
}

#[cfg(windows)]
fn discover_smb_shares(ip: Ipv4Addr) -> Vec<(String, String, String)> {
  use std::os::windows::process::CommandExt;
  const CREATE_NO_WINDOW: u32 = 0x0800_0000;
  let mut shares = Vec::new();
  let target = format!(r"\\{ip}");
  if let Ok(out) = std::process::Command::new("net")
    .args(["view", &target])
    .creation_flags(CREATE_NO_WINDOW)
    .output()
  {
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
      if line.contains("Disk") {
        let name = line.split_whitespace().next().unwrap_or("").trim();
        if !name.is_empty() && !name.ends_with('$') {
          shares.push((
            name.to_string(),
            format!(r"\\{ip}\{name}"),
            format!("Share ({name})"),
          ));
        }
      }
    }
  }
  shares
}

#[cfg(not(windows))]
fn discover_smb_shares(_ip: Ipv4Addr) -> Vec<(String, String, String)> {
  Vec::new()
}

fn exec_local_or_smb(ip: Ipv4Addr, self_pc: bool, user: &str, password: &str, req: &Value) -> Value {
  let host = ip.to_string();
  if !self_pc {
    smb_auth(ip, user, password);
  }
  let action = req.get("action").and_then(|v| v.as_str()).unwrap_or("");
  let vpath = req.get("path").and_then(|v| v.as_str()).unwrap_or("");
  let mode = if self_pc { "local" } else { "smb" };

  match action {
    "disks" => {
      let mut disks = Vec::new();
      for letter in b'C'..=b'Z' {
        let ch = letter as char;
        let check_path = if self_pc {
          PathBuf::from(format!(r"{ch}:\"))
        } else {
          PathBuf::from(format!(r"\\{host}\{ch}$"))
        };
        if std::fs::read_dir(&check_path).is_ok() {
          disks.push(json!({
            "name": format!("{ch}:"),
            "path": format!(r"{ch}:\"),
            "label": format!("Disk ({ch}:)"),
            "totalBytes": 0,
            "freeBytes": 0,
          }));
        }
      }
      if !self_pc {
        for (name, unc, label) in discover_smb_shares(ip) {
          disks.push(json!({
            "name": name,
            "path": unc,
            "label": label,
            "totalBytes": 0,
            "freeBytes": 0,
          }));
        }
      }
      if disks.is_empty() && !self_pc {
        return json!({
          "ok": false,
          "needAuth": true,
          "mode": "smb",
          "error": format!(
            "Tidak bisa mengakses Disk C:/D: di {host}. Isi User & Password Windows Admin di bawah (atau install ZeroDesk Agent v0.4.2 di PC {host} agar semua disk C:/D: terbuka otomatis tanpa SMB)."
          ),
        });
      }
      json!({
        "ok": true,
        "mode": mode,
        "disks": disks,
      })
    }
    "list" => {
      let default_v = r"C:\";
      let target_v = if vpath.trim().is_empty() { default_v } else { vpath };
      let real = to_real_path(&host, self_pc, target_v);
      let rd = match std::fs::read_dir(&real) {
        Ok(r) => r,
        Err(e) => {
          return json!({
            "ok": false,
            "needAuth": !self_pc,
            "error": format!("Gagal membuka {}: {}", target_v, e),
          });
        }
      };
      let mut dirs: Vec<(String, Value)> = Vec::new();
      let mut files: Vec<(String, Value)> = Vec::new();
      for entry in rd.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let meta = entry.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or_else(|| p.is_dir());
        let size = if is_dir {
          0
        } else {
          meta.as_ref().map(|m| m.len()).unwrap_or(0)
        };
        let modified_ms = meta
          .as_ref()
          .and_then(|m| m.modified().ok())
          .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
          .map(|d| d.as_millis() as u64)
          .unwrap_or(0);
        let row_vpath = to_virtual_path(&host, self_pc, &p);
        let row = json!({
          "name": name,
          "path": row_vpath,
          "isDir": is_dir,
          "size": size,
          "modifiedMs": modified_ms,
        });
        let key = name.to_lowercase();
        if is_dir {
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
      let canonical_v = to_virtual_path(&host, self_pc, &real);
      json!({
        "ok": true,
        "mode": mode,
        "path": canonical_v,
        "parent": virtual_parent(&canonical_v),
        "entries": entries,
      })
    }
    "mkdir" => {
      let real = to_real_path(&host, self_pc, vpath);
      match std::fs::create_dir_all(&real) {
        Ok(()) => json!({ "ok": true }),
        Err(e) => json!({ "ok": false, "error": format!("Gagal buat folder: {e}") }),
      }
    }
    "read_text" => {
      let real = to_real_path(&host, self_pc, vpath);
      let meta = match std::fs::metadata(&real) {
        Ok(m) => m,
        Err(e) => return json!({ "ok": false, "error": format!("Gagal baca file: {e}") }),
      };
      if meta.len() as usize > MAX_TEXT_BYTES {
        return json!({ "ok": false, "error": "File terlalu besar untuk editor teks (> 2 MB). Gunakan tombol Unduh." });
      }
      match std::fs::read(&real) {
        Ok(bytes) => json!({
          "ok": true,
          "text": String::from_utf8_lossy(&bytes).to_string(),
        }),
        Err(e) => json!({ "ok": false, "error": format!("Gagal baca file: {e}") }),
      }
    }
    "write_text" => {
      let text = req.get("text").and_then(|v| v.as_str()).unwrap_or("");
      let real = to_real_path(&host, self_pc, vpath);
      if let Some(parent) = real.parent() {
        let _ = std::fs::create_dir_all(parent);
      }
      match std::fs::write(&real, text.as_bytes()) {
        Ok(()) => json!({ "ok": true }),
        Err(e) => json!({ "ok": false, "error": format!("Gagal simpan file: {e}") }),
      }
    }
    "upload" => {
      let data_b64 = req.get("dataB64").and_then(|v| v.as_str()).unwrap_or("");
      let real = to_real_path(&host, self_pc, vpath);
      if let Some(parent) = real.parent() {
        let _ = std::fs::create_dir_all(parent);
      }
      let bytes = b64_decode(data_b64);
      match std::fs::write(&real, &bytes) {
        Ok(()) => json!({ "ok": true, "size": bytes.len() }),
        Err(e) => json!({ "ok": false, "error": format!("Gagal upload file: {e}") }),
      }
    }
    "download" => {
      let real = to_real_path(&host, self_pc, vpath);
      let meta = match std::fs::metadata(&real) {
        Ok(m) => m,
        Err(e) => return json!({ "ok": false, "error": format!("Gagal akses file: {e}") }),
      };
      if meta.is_dir() {
        return json!({ "ok": false, "error": "Pilih file untuk diunduh, bukan folder." });
      }
      if meta.len() as usize > MAX_READ_BYTES {
        return json!({ "ok": false, "error": "Ukuran file melebihi batas (60 MB)." });
      }
      match std::fs::read(&real) {
        Ok(bytes) => {
          let name = real
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("download.bin")
            .to_string();
          json!({
            "ok": true,
            "name": name,
            "size": bytes.len(),
            "dataB64": b64_encode(&bytes),
          })
        }
        Err(e) => json!({ "ok": false, "error": format!("Gagal baca file: {e}") }),
      }
    }
    "rename" => {
      let new_v = req.get("newPath").and_then(|v| v.as_str()).unwrap_or("");
      let real_old = to_real_path(&host, self_pc, vpath);
      let real_new = to_real_path(&host, self_pc, new_v);
      match std::fs::rename(&real_old, &real_new) {
        Ok(()) => json!({ "ok": true }),
        Err(e) => json!({ "ok": false, "error": format!("Gagal ubah nama: {e}") }),
      }
    }
    "delete" => {
      let real = to_real_path(&host, self_pc, vpath);
      let res = if real.is_dir() {
        std::fs::remove_dir_all(&real)
      } else {
        std::fs::remove_file(&real)
      };
      match res {
        Ok(()) => json!({ "ok": true }),
        Err(e) => json!({ "ok": false, "error": format!("Gagal hapus: {e}") }),
      }
    }
    _ => json!({ "ok": false, "error": format!("Aksi tidak dikenal: {action}") }),
  }
}

#[tauri::command]
pub async fn local_fs_op(
  host: String,
  user: Option<String>,
  password: Option<String>,
  vnc_port: Option<u16>,
  vnc_password: Option<String>,
  req: Value,
) -> Result<Value, String> {
  let ip = parse_lan_v4(&host)?;
  if let Some(reply) = try_agent_ws(ip, &req).await {
    return Ok(reply);
  }
  let self_pc = is_self_ip(&host);
  let u = user.unwrap_or_default();
  let pw = password.unwrap_or_default();
  let vp = vnc_port.unwrap_or(5900);
  let vpw = vnc_password.filter(|s| !s.is_empty()).unwrap_or_else(|| pw.clone());
  let req_clone = req.clone();
  tokio::time::timeout(
    Duration::from_secs(12),
    tauri::async_runtime::spawn_blocking(move || {
      if !self_pc {
        if let Some(tv_reply) = crate::tightvnc_ft::try_tightvnc_fs(ip, vp, &vpw, &req_clone) {
          return tv_reply;
        }
      }
      exec_local_or_smb(ip, self_pc, &u, &pw, &req_clone)
    }),
  )
  .await
  .map_err(|_| "Timeout mengakses disk PC target.".to_string())?
  .map_err(|e| e.to_string())
}

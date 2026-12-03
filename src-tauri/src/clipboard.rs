use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[cfg(windows)]
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
#[cfg(windows)]
use windows::Win32::System::DataExchange::{
  CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
  IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
#[cfg(windows)]
use windows::Win32::System::Memory::{
  GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};

const CF_DIB_FMT: u32 = 8;
const CF_UNICODETEXT_FMT: u32 = 13;
const CF_HDROP_FMT: u32 = 15;
const MAX_TOTAL_FILE_BYTES: usize = 15 * 1024 * 1024;
const MAX_FILES_COUNT: usize = 64;
const MAX_DIB_BYTES: usize = 12 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardFileEntry {
  pub rel_path: String,
  pub is_dir: bool,
  #[serde(default)]
  pub data_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardItem {
  pub seq: u32,
  pub kind: String,
  #[serde(default)]
  pub text: String,
  #[serde(default)]
  pub dib_b64: String,
  #[serde(default)]
  pub files: Vec<ClipboardFileEntry>,
  #[serde(default)]
  pub summary: String,
}

impl ClipboardItem {
  pub fn empty(seq: u32) -> Self {
    Self {
      seq,
      kind: "empty".into(),
      text: String::new(),
      dib_b64: String::new(),
      files: Vec::new(),
      summary: String::new(),
    }
  }
}

const B64_CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(input: &[u8]) -> String {
  let mut out = Vec::with_capacity(((input.len() + 2) / 3) * 4);
  for chunk in input.chunks(3) {
    let b0 = chunk[0] as u32;
    let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
    let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
    let n = (b0 << 16) | (b1 << 8) | b2;
    out.push(B64_CHARS[((n >> 18) & 0x3f) as usize]);
    out.push(B64_CHARS[((n >> 12) & 0x3f) as usize]);
    if chunk.len() > 1 {
      out.push(B64_CHARS[((n >> 6) & 0x3f) as usize]);
    } else {
      out.push(b'=');
    }
    if chunk.len() > 2 {
      out.push(B64_CHARS[(n & 0x3f) as usize]);
    } else {
      out.push(b'=');
    }
  }
  unsafe { String::from_utf8_unchecked(out) }
}

pub fn b64_decode(input: &str) -> Vec<u8> {
  let mut out = Vec::with_capacity((input.len() * 3) / 4);
  let mut buf = 0u32;
  let mut bits = 0u8;
  for &b in input.as_bytes() {
    let val = match b {
      b'A'..=b'Z' => b - b'A',
      b'a'..=b'z' => b - b'a' + 26,
      b'0'..=b'9' => b - b'0' + 52,
      b'+' => 62,
      b'/' => 63,
      b'=' => break,
      _ => continue,
    };
    buf = (buf << 6) | (val as u32);
    bits += 6;
    if bits >= 8 {
      bits -= 8;
      out.push(((buf >> bits) & 0xff) as u8);
    }
  }
  out
}

pub fn get_seq() -> u32 {
  #[cfg(windows)]
  unsafe {
    GetClipboardSequenceNumber()
  }
  #[cfg(not(windows))]
  {
    0
  }
}

#[cfg(windows)]
unsafe fn open_clipboard_retry() -> bool {
  for _ in 0..6 {
    if OpenClipboard(None).is_ok() {
      return true;
    }
    std::thread::sleep(std::time::Duration::from_millis(12));
  }
  false
}

#[cfg(windows)]
unsafe fn read_hdrop_paths() -> Vec<PathBuf> {
  let mut paths = Vec::new();
  if IsClipboardFormatAvailable(CF_HDROP_FMT).is_err() {
    return paths;
  }
  if !open_clipboard_retry() {
    return paths;
  }
  if let Ok(h) = GetClipboardData(CF_HDROP_FMT) {
    let hg = HGLOBAL(h.0);
    let size = GlobalSize(hg);
    let ptr = GlobalLock(hg) as *const u8;
    if !ptr.is_null() && size >= 20 {
      let p_files = u32::from_le_bytes([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)]) as usize;
      let f_wide = i32::from_le_bytes([*ptr.add(16), *ptr.add(17), *ptr.add(18), *ptr.add(19)]);
      if p_files < size {
        if f_wide != 0 {
          let count_u16 = (size - p_files) / 2;
          let slice = std::slice::from_raw_parts(ptr.add(p_files) as *const u16, count_u16);
          let mut start = 0usize;
          while start < slice.len() {
            let mut end = start;
            while end < slice.len() && slice[end] != 0 {
              end += 1;
            }
            if end == start {
              break;
            }
            let s = String::from_utf16_lossy(&slice[start..end]);
            if !s.trim().is_empty() {
              paths.push(PathBuf::from(s));
            }
            start = end + 1;
          }
        } else {
          let slice = std::slice::from_raw_parts(ptr.add(p_files), size - p_files);
          let mut start = 0usize;
          while start < slice.len() {
            let mut end = start;
            while end < slice.len() && slice[end] != 0 {
              end += 1;
            }
            if end == start {
              break;
            }
            let s = String::from_utf8_lossy(&slice[start..end]).to_string();
            if !s.trim().is_empty() {
              paths.push(PathBuf::from(s));
            }
            start = end + 1;
          }
        }
      }
      let _ = GlobalUnlock(hg);
    }
  }
  let _ = CloseClipboard();
  paths
}

fn collect_path_entries(
  path: &Path,
  rel_prefix: &str,
  entries: &mut Vec<ClipboardFileEntry>,
  total_bytes: &mut usize,
  depth: u8,
) {
  if depth > 6 || entries.len() >= MAX_FILES_COUNT {
    return;
  }
  let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
    return;
  };
  let rel = if rel_prefix.is_empty() {
    name.to_string()
  } else {
    format!("{rel_prefix}/{name}")
  };
  let Ok(meta) = std::fs::metadata(path) else {
    return;
  };
  if meta.is_dir() {
    entries.push(ClipboardFileEntry {
      rel_path: rel.clone(),
      is_dir: true,
      data_b64: String::new(),
    });
    if let Ok(rd) = std::fs::read_dir(path) {
      for item in rd.flatten() {
        if entries.len() >= MAX_FILES_COUNT {
          break;
        }
        collect_path_entries(&item.path(), &rel, entries, total_bytes, depth + 1);
      }
    }
  } else if meta.is_file() {
    let len = meta.len() as usize;
    if *total_bytes + len > MAX_TOTAL_FILE_BYTES {
      return;
    }
    if let Ok(bytes) = std::fs::read(path) {
      *total_bytes += bytes.len();
      entries.push(ClipboardFileEntry {
        rel_path: rel,
        is_dir: false,
        data_b64: b64_encode(&bytes),
      });
    }
  }
}

fn read_item_sync(only_text: bool) -> ClipboardItem {
  let seq = get_seq();
  #[cfg(windows)]
  {
    if !only_text {
      let hdrop_paths = unsafe { read_hdrop_paths() };
      if !hdrop_paths.is_empty() {
        let mut entries = Vec::new();
        let mut total_bytes = 0usize;
        let mut names = Vec::new();
        for p in &hdrop_paths {
          if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
            names.push(n.to_string());
          }
          collect_path_entries(p, "", &mut entries, &mut total_bytes, 0);
        }
        if !entries.is_empty() {
          let summary = if names.len() == 1 {
            names[0].clone()
          } else {
            format!("{} item ({})", names.len(), names.join(", "))
          };
          return ClipboardItem {
            seq,
            kind: "files".into(),
            text: String::new(),
            dib_b64: String::new(),
            files: entries,
            summary,
          };
        }
      }
    }

    unsafe {
      if !only_text && IsClipboardFormatAvailable(CF_DIB_FMT).is_ok() && open_clipboard_retry() {
        let mut dib_bytes = Vec::new();
        if let Ok(h) = GetClipboardData(CF_DIB_FMT) {
          let hg = HGLOBAL(h.0);
          let size = GlobalSize(hg);
          let ptr = GlobalLock(hg) as *const u8;
          if !ptr.is_null() && size > 40 && size <= MAX_DIB_BYTES {
            dib_bytes = std::slice::from_raw_parts(ptr, size).to_vec();
          }
          if !ptr.is_null() {
            let _ = GlobalUnlock(hg);
          }
        }
        let _ = CloseClipboard();
        if !dib_bytes.is_empty() {
          return ClipboardItem {
            seq,
            kind: "image".into(),
            text: String::new(),
            dib_b64: b64_encode(&dib_bytes),
            files: Vec::new(),
            summary: format!("Gambar ({:.0} KB)", dib_bytes.len() as f64 / 1024.0),
          };
        }
      }

      if IsClipboardFormatAvailable(CF_UNICODETEXT_FMT).is_ok() && open_clipboard_retry() {
        let mut text = String::new();
        if let Ok(h) = GetClipboardData(CF_UNICODETEXT_FMT) {
          let hg = HGLOBAL(h.0);
          let ptr = GlobalLock(hg) as *const u16;
          if !ptr.is_null() {
            let mut len = 0usize;
            while len < 1_000_000 && *ptr.add(len) != 0 {
              len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            text = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(hg);
          }
        }
        let _ = CloseClipboard();
        if !text.is_empty() {
          return ClipboardItem {
            seq,
            kind: "text".into(),
            summary: format!("Teks ({} karakter)", text.chars().count()),
            text,
            dib_b64: String::new(),
            files: Vec::new(),
          };
        }
      }
    }
  }
  let _ = only_text;
  ClipboardItem::empty(seq)
}

#[tauri::command]
pub async fn clipboard_read_item(only_text: Option<bool>) -> ClipboardItem {
  let text_only = only_text.unwrap_or(false);
  tauri::async_runtime::spawn_blocking(move || read_item_sync(text_only))
    .await
    .unwrap_or_else(|_| ClipboardItem::empty(get_seq()))
}

fn sanitize_rel_path(rel: &str) -> Option<PathBuf> {
  let mut clean = PathBuf::new();
  for part in rel.replace('\\', "/").split('/') {
    let p = part.trim();
    if p.is_empty() || p == "." || p == ".." || p.contains(':') {
      continue;
    }
    clean.push(p);
  }
  if clean.as_os_str().is_empty() {
    None
  } else {
    Some(clean)
  }
}

fn write_item_sync(item: ClipboardItem) -> Result<u32, String> {
  #[cfg(windows)]
  {
    match item.kind.as_str() {
      "text" => {
        write_text(&item.text)?;
        return Ok(get_seq());
      }
      "image" => {
        let bytes = b64_decode(&item.dib_b64);
        if bytes.len() <= 40 {
          return Err("Data gambar kosong".into());
        }
        write_dib(&bytes)?;
        return Ok(get_seq());
      }
      "files" => {
        if item.files.is_empty() {
          return Err("Daftar file kosong".into());
        }
        let staging = std::env::temp_dir().join("ZeroDeskClipboard");
        let _ = std::fs::create_dir_all(&staging);
        let mut top_paths: Vec<PathBuf> = Vec::new();

        for entry in &item.files {
          let Some(rel) = sanitize_rel_path(&entry.rel_path) else {
            continue;
          };
          if let Some(first) = rel.components().next() {
            let top = staging.join(first.as_os_str());
            if !top_paths.contains(&top) {
              let _ = if top.is_dir() {
                std::fs::remove_dir_all(&top)
              } else {
                std::fs::remove_file(&top)
              };
              top_paths.push(top);
            }
          }
        }

        for entry in &item.files {
          let Some(rel) = sanitize_rel_path(&entry.rel_path) else {
            continue;
          };
          let dest = staging.join(&rel);
          if entry.is_dir {
            let _ = std::fs::create_dir_all(&dest);
          } else {
            if let Some(parent) = dest.parent() {
              let _ = std::fs::create_dir_all(parent);
            }
            let data = b64_decode(&entry.data_b64);
            std::fs::write(&dest, &data).map_err(|e| e.to_string())?;
          }
        }

        if top_paths.is_empty() {
          return Err("Tidak ada file valid".into());
        }
        write_hdrop(&top_paths)?;
        return Ok(get_seq());
      }
      _ => {}
    }
  }
  Ok(get_seq())
}

#[tauri::command]
pub async fn clipboard_write_item(item: ClipboardItem) -> Result<u32, String> {
  tauri::async_runtime::spawn_blocking(move || write_item_sync(item))
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(windows)]
fn write_text(text: &str) -> Result<(), String> {
  unsafe {
    if !open_clipboard_retry() {
      return Err("Gagal membuka clipboard".into());
    }
    let _ = EmptyClipboard();
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    if let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
      let ptr = GlobalLock(mem) as *mut u16;
      if !ptr.is_null() {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(mem);
        let _ = SetClipboardData(CF_UNICODETEXT_FMT, HANDLE(mem.0));
      }
    }
    let _ = CloseClipboard();
  }
  Ok(())
}

#[cfg(windows)]
fn write_dib(dib: &[u8]) -> Result<(), String> {
  unsafe {
    if !open_clipboard_retry() {
      return Err("Gagal membuka clipboard".into());
    }
    let _ = EmptyClipboard();
    if let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, dib.len()) {
      let ptr = GlobalLock(mem) as *mut u8;
      if !ptr.is_null() {
        std::ptr::copy_nonoverlapping(dib.as_ptr(), ptr, dib.len());
        let _ = GlobalUnlock(mem);
        let _ = SetClipboardData(CF_DIB_FMT, HANDLE(mem.0));
      }
    }
    let _ = CloseClipboard();
  }
  Ok(())
}

#[cfg(windows)]
fn write_hdrop(paths: &[PathBuf]) -> Result<(), String> {
  let mut wide_list: Vec<u16> = Vec::new();
  for p in paths {
    let s = p.to_string_lossy();
    wide_list.extend(s.encode_utf16());
    wide_list.push(0);
  }
  wide_list.push(0);

  let total_bytes = 20 + wide_list.len() * 2;
  unsafe {
    if !open_clipboard_retry() {
      return Err("Gagal membuka clipboard".into());
    }
    let _ = EmptyClipboard();
    if let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, total_bytes) {
      let ptr = GlobalLock(mem) as *mut u8;
      if !ptr.is_null() {
        std::ptr::write_bytes(ptr, 0, 20);
        std::ptr::copy_nonoverlapping(&20u32.to_le_bytes()[0], ptr, 4);
        std::ptr::copy_nonoverlapping(&1i32.to_le_bytes()[0], ptr.add(16), 4);
        std::ptr::copy_nonoverlapping(
          wide_list.as_ptr() as *const u8,
          ptr.add(20),
          wide_list.len() * 2,
        );
        let _ = GlobalUnlock(mem);
        let _ = SetClipboardData(CF_HDROP_FMT, HANDLE(mem.0));
      }
    }
    let _ = CloseClipboard();
  }
  Ok(())
}

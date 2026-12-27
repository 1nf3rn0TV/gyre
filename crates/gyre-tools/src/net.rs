//! Fetching files, with the part of Windows made for it. Only https, only what the caller names.

use anyhow::{anyhow, bail, Context, Result};
use std::ffi::c_void;
use std::io::{Read, Write};
use std::path::Path;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

const AGENT: &str = concat!("Gyre/", env!("CARGO_PKG_VERSION"));

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}
fn ok(h: *mut c_void) -> Result<Handle> {
    if h.is_null() { Err(anyhow!("No connection: {}", windows::core::Error::from_thread().message())) } else { Ok(Handle(h)) }
}

pub struct Answer {
    pub status: u32,
    /// The bytes still to come, when the server says so.
    pub length: Option<u64>,
    // closed in this order
    request: Handle,
    _connection: Handle,
    _session: Handle,
}

/// Ask for a page. `range` is a first and last byte.
pub fn ask(url: &str, range: Option<(u64, Option<u64>)>, headers: &str) -> Result<Answer> {
    let mut head = String::from(headers);
    if let Some((a, b)) = range {
        head += &format!("Range: bytes={a}-{}\r\n", b.map_or(String::new(), |b| b.to_string()));
    }
    call("GET", url, &head, None)
}

/// Send a text and read the short answer, whatever its status is.
pub fn post(url: &str, headers: &[(&str, String)], body: &str) -> Result<(u32, String)> {
    let mut head = String::from("Content-Type: application/json\r\n");
    for (k, v) in headers {
        if v.contains(['\r', '\n']) { bail!("a header has one line"); }
        head += &format!("{k}: {v}\r\n");
    }
    let a = call("POST", url, &head, Some(body.as_bytes()))?;
    let (status, mut text) = (a.status, String::new());
    std::io::Read::take(a, 1 << 20).read_to_string(&mut text)?;
    Ok((status, text))
}

fn call(verb: &str, url: &str, head: &str, body: Option<&[u8]>) -> Result<Answer> {
    // a test may talk to a server on this PC
    let near = url.strip_prefix("http://127.0.0.1:").filter(|_| cfg!(debug_assertions));
    let rest = near.or_else(|| url.strip_prefix("https://")).ok_or_else(|| anyhow!("Gyre only talks to https addresses"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port, safe) = if near.is_some() { ("127.0.0.1", host.parse()?, WINHTTP_OPEN_REQUEST_FLAGS(0)) } else { (host, 443, WINHTTP_FLAG_SECURE) };
    unsafe {
        let session = ok(WinHttpOpen(&HSTRING::from(AGENT), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 20_000, 30_000)?;
        let connection = ok(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
        let request = ok(WinHttpOpenRequest(connection.0, &HSTRING::from(verb), &HSTRING::from(format!("/{path}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), safe))?;
        let wide: Vec<u16> = head.encode_utf16().collect();
        let go = || -> windows::core::Result<()> {
            WinHttpSendRequest(request.0, if wide.is_empty() { None } else { Some(&wide) }, body.map(|b| b.as_ptr() as _), body.map_or(0, |b| b.len() as u32), body.map_or(0, |b| b.len() as u32), 0)?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut())
        };
        go().map_err(|_| anyhow!("Gyre could not reach {host}. Is this PC online?"))?;
        let number = |what: u32| {
            let (mut v, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(request.0, what | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut v as *mut _ as _), &mut n, std::ptr::null_mut()).ok().map(|_| v)
        };
        let status = number(WINHTTP_QUERY_STATUS_CODE).unwrap_or(0);
        let (mut v, mut n) = (0u64, 8u32);
        let length = WinHttpQueryHeaders(request.0, WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER64, PCWSTR::null(), Some(&mut v as *mut _ as _), &mut n, std::ptr::null_mut()).ok().map(|_| v);
        Ok(Answer { status, length, request, _connection: connection, _session: session })
    }
}

impl Answer {
    pub fn header(&self, name: &str) -> Option<String> {
        let mut buf = vec![0u16; 2048];
        let mut n = (buf.len() * 2) as u32;
        unsafe { WinHttpQueryHeaders(self.request.0, WINHTTP_QUERY_CUSTOM, &HSTRING::from(name), Some(buf.as_mut_ptr() as _), &mut n, std::ptr::null_mut()).ok()? };
        Some(String::from_utf16_lossy(&buf[..n as usize / 2]))
    }
}

impl std::io::Read for Answer {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut n = 0;
        unsafe { WinHttpReadData(self.request.0, buf.as_mut_ptr() as _, buf.len().min(1 << 20) as u32, &mut n) }.map_err(|e| std::io::Error::other(e.message()))?;
        Ok(n as usize)
    }
}

/// Fetch something small.
pub fn get(url: &str, headers: &str, max: u64) -> Result<Vec<u8>> {
    let mut a = ask(url, None, headers)?;
    if a.status != 200 {
        bail!("The server answered {}", a.status);
    }
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(&mut a, max + 1), &mut out).context("The connection was lost")?;
    if out.len() as u64 > max {
        bail!("The answer is too long");
    }
    Ok(out)
}

/// Fetch a part of a file.
pub fn part(url: &str, from: u64, to: u64) -> Result<(Vec<u8>, u64)> {
    let mut a = ask(url, Some((from, Some(to))), "")?;
    if a.status != 206 {
        bail!("The server answered {}", a.status);
    }
    let whole = a.header("Content-Range").and_then(|h| h.rsplit('/').next()?.parse().ok()).ok_or_else(|| anyhow!("The server gave no size"))?;
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(&mut a, to - from + 1), &mut out).context("The connection was lost")?;
    Ok((out, whole))
}

/// Fetch a file to disk, going on where an earlier try stopped, and check it. The file is only there once it is whole.
pub fn download(url: &str, dst: &Path, sha256: &str, cx: crate::Cx) -> Result<()> {
    let tmp = dst.with_extension("part");
    std::fs::create_dir_all(dst.parent().context("no folder")?)?;
    let mut tries = 0;
    loop {
        match go_on(url, &tmp, cx) {
            Ok(()) => break,
            Err(e) if cx.cancel.is_cancelled() || tries > 3 => return Err(e),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(700 << tries)),
        }
        tries += 1;
    }
    if !hash_file(&tmp)?.eq_ignore_ascii_case(sha256) {
        let _ = std::fs::remove_file(&tmp);
        bail!("The download did not arrive as it should. Nothing was kept.");
    }
    std::fs::rename(&tmp, dst)?;
    Ok(())
}

fn go_on(url: &str, tmp: &Path, cx: crate::Cx) -> Result<()> {
    let have = std::fs::metadata(tmp).map_or(0, |m| m.len());
    let mut a = ask(url, (have > 0).then_some((have, None)), "")?;
    // already whole
    if a.status == 416 {
        return Ok(());
    }
    if !matches!(a.status, 200 | 206) {
        bail!("The server answered {}", a.status);
    }
    let start = if a.status == 206 { have } else { 0 };
    let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(start == 0).append(start > 0).open(tmp)?;
    let all = a.length.map(|l| l + start);
    let mut at = start;
    let mut buf = vec![0u8; 1 << 17];
    loop {
        cx.go_on()?;
        let n = std::io::Read::read(&mut a, &mut buf).context("The connection was lost")?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n])?;
        at += n as u64;
        if let Some(all) = all {
            (cx.say)(at as f32 / all.max(1) as f32);
        }
    }
    if all.is_some_and(|a| a != at) {
        bail!("The connection was lost");
    }
    Ok(())
}

pub fn hash_file(p: &Path) -> Result<String> {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    std::io::copy(&mut std::fs::File::open(p)?, &mut h)?;
    Ok(hex(&h.finalize()))
}
pub fn hash(b: &[u8]) -> String {
    use sha2::Digest;
    hex(&sha2::Sha256::digest(b))
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https() {
        assert!(ask("http://example.org/", None, "").is_err());
        assert!(ask("file:///c:/", None, "").is_err());
        assert_eq!(hash(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}

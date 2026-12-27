//! Keeps the key so that only this account on this PC can read it.

use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};

#[cfg(windows)]
fn turn(b: &[u8], shut: bool) -> Result<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::*;
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if shut {
            CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)
        }
        .context("Windows could not keep the key of this device")?;
        let v = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData as _)));
        Ok(v)
    }
}
#[cfg(not(windows))]
fn turn(b: &[u8], _: bool) -> Result<Vec<u8>> {
    Ok(b.to_vec())
}

pub fn shut(b: &[u8]) -> Result<String> {
    Ok(B64.encode(turn(b, true)?))
}
pub fn open(t: &str) -> Result<Vec<u8>> {
    turn(&B64.decode(t).context("not a key")?, false)
}

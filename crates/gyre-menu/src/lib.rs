//! "Open in Gyre" in the right click menu, for Gyre from the Microsoft Store. A package cannot write itself into the
//! menu, it has to name a small library that Windows asks. Windows runs it in a process of its own, not in Explorer.
//! Everywhere else Gyre writes plain entries (`explorer.rs`) and needs none of this.

use std::ffi::{c_void, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows::core::{implement, w, Error, Interface, Ref, Result, BOOL, GUID, HRESULT, HSTRING, PWSTR};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_NOTIMPL, E_POINTER, HMODULE};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx, IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT};
use windows::Win32::UI::Shell::{IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray, SHStrDupW, ECF_DEFAULT, ECS_ENABLED, ECS_HIDDEN, SIGDN_FILESYSPATH};

/// The same number stands in `tools/store.py`.
const ID: GUID = GUID::from_u128(0x7b0c1f52_6d0e_4c58_9a37_5e1f0a6c9d21);

/// The folder of this library, where gyre.exe is too.
fn folder() -> Option<PathBuf> {
    let mut me = HMODULE::default();
    let here = folder as *const () as *const u16;
    let mut path = [0u16; 1024];
    let n = unsafe {
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, windows::core::PCWSTR(here), &mut me).ok()?;
        GetModuleFileNameW(Some(me), &mut path) as usize
    };
    Some(PathBuf::from(OsString::from_wide(&path[..n])).parent()?.to_path_buf())
}

/// Gyre leaves this file when a person switched the entry off (`package.rs`).
fn off() -> bool {
    let mut name = [0u16; 256];
    let mut n = name.len() as u32;
    if unsafe { GetCurrentPackageFamilyName(&mut n, Some(PWSTR(name.as_mut_ptr()))) }.is_err() { return false; }
    let name = OsString::from_wide(&name[..(n as usize).saturating_sub(1)]);
    std::env::var_os("LOCALAPPDATA").is_some_and(|d| PathBuf::from(d).join("Packages").join(name).join(r"LocalState\no-menu").exists())
}

fn french() -> bool {
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x0c }
}

#[implement(IExplorerCommand)]
struct Open;

impl IExplorerCommand_Impl for Open_Impl {
    fn GetTitle(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        unsafe { SHStrDupW(if french() { w!("Ouvrir dans Gyre") } else { w!("Open in Gyre") }) }
    }

    fn GetIcon(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        let exe = folder().ok_or(Error::from(E_FAIL))?.join("gyre.exe");
        unsafe { SHStrDupW(&HSTRING::from(format!("{},0", exe.display()))) }
    }

    fn GetToolTip(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(ID)
    }

    fn GetState(&self, _: Ref<IShellItemArray>, _: BOOL) -> Result<u32> {
        Ok(if off() { ECS_HIDDEN } else { ECS_ENABLED }.0 as u32)
    }

    fn Invoke(&self, items: Ref<IShellItemArray>, _: Ref<IBindCtx>) -> Result<()> {
        let items = items.ok()?;
        let mut files = vec![];
        for i in 0..unsafe { items.GetCount()? } {
            // things without a place on the disk, such as a phone, are left out
            let Ok(p) = (unsafe { items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH) }) else { continue };
            files.push(OsString::from_wide(unsafe { p.as_wide() }));
            unsafe { CoTaskMemFree(Some(p.0 as *const c_void)) };
        }
        let exe = folder().ok_or(Error::from(E_FAIL))?.join("gyre.exe");
        // a command line holds 32,767 letters. Gyre puts together what arrives shortly after one another
        let mut rest = files.as_slice();
        while !rest.is_empty() {
            let mut long = 0;
            let n = rest.iter().take_while(|f| { long += f.len() + 3; long < 30_000 }).count().max(1);
            std::process::Command::new(&exe).arg("--open").args(&rest[..n]).spawn().map_err(|e| Error::new(E_FAIL, e.to_string()))?;
            rest = &rest[n..];
        }
        Ok(())
    }

    fn GetFlags(&self) -> Result<u32> {
        Ok(ECF_DEFAULT.0 as u32)
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<windows::core::IUnknown>, id: *const GUID, out: *mut *mut c_void) -> Result<()> {
        if outer.is_some() { return Err(CLASS_E_NOAGGREGATION.into()); }
        let c: IExplorerCommand = Open.into();
        unsafe { c.query(id, out).ok() }
    }

    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}

/// # Safety
/// Windows calls this with places it owns.
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(class: *const GUID, id: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if class.is_null() || id.is_null() || out.is_null() { return E_POINTER; }
    unsafe {
        *out = std::ptr::null_mut();
        if *class != ID { return CLASS_E_CLASSNOTAVAILABLE; }
        let f: IClassFactory = Factory.into();
        f.query(id, out)
    }
}

/// Never while it runs: Windows ends the process it is in by itself.
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    HRESULT(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_gets_a_name_and_a_picture() {
        let mut f = std::ptr::null_mut();
        assert!(unsafe { DllGetClassObject(&ID, &IClassFactory::IID, &mut f) }.is_ok());
        let f = unsafe { IClassFactory::from_raw(f) };
        let c: IExplorerCommand = unsafe { f.CreateInstance(None).unwrap() };
        unsafe {
            assert!(c.GetTitle(None).unwrap().to_string().unwrap().ends_with(" Gyre"));
            assert!(c.GetIcon(None).unwrap().to_string().unwrap().ends_with(r"\gyre.exe,0"));
            assert_eq!(c.GetState(None, false).unwrap(), ECS_ENABLED.0 as u32);
        }
        let mut none = std::ptr::null_mut();
        assert!(unsafe { DllGetClassObject(&GUID::zeroed(), &IClassFactory::IID, &mut none) }.is_err());
    }
}

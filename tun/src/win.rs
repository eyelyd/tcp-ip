#![cfg(target_os = "windows")]

use std::ffi::c_void;
use std::io;
use std::ptr;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_NO_MORE_ITEMS, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, ReadFile, WriteFile, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ};
use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};

type Adp = *mut c_void;
type Ses = *mut c_void;

type Create = unsafe extern "system" fn(*const u16, *const u16, *const c_void) -> Adp;
type Open = unsafe extern "system" fn(*const u16) -> Adp;
type Close = unsafe extern "system" fn(Adp);
type Start = unsafe extern "system" fn(Adp, u32) -> Ses;
type End = unsafe extern "system" fn(Ses);
type Recv = unsafe extern "system" fn(Ses, *mut u32) -> *mut u8;
type Rel = unsafe extern "system" fn(Ses, *const u8);
type Aloc = unsafe extern "system" fn(Ses, u32) -> *mut u8;
type Send = unsafe extern "system" fn(Ses, *const u8);
type Ev = unsafe extern "system" fn(Ses) -> HANDLE;

struct Api {
    create: Create,
    open: Open,
    close: Close,
    start: Start,
    end: End,
    recv: Recv,
    rel: Rel,
    aloc: Aloc,
    send: Send,
    ev: Ev,
}

pub(crate) enum Imp {
    Wintun(WintunImp),
    Tap(TapImp),
}

pub(crate) struct WintunImp {
    api: Api,
    adp: Adp,
    ses: Ses,
    ev: HANDLE,
}

pub(crate) struct TapImp {
    h: HANDLE,
}

impl Imp {
    pub fn Open(name: &str) -> io::Result<(Self, String)> {
        let (imp, name) = WintunImp::Open(name)?;
        Ok((Self::Wintun(imp), name))
    }

    pub fn OpenTap(name: &str) -> io::Result<(Self, String)> {
        let imp = TapImp::Open(name)?;
        Ok((Self::Tap(imp), name.to_string()))
    }

    pub fn Read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Wintun(imp) => imp.Read(buf),
            Self::Tap(imp) => imp.Read(buf),
        }
    }

    pub fn Write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Wintun(imp) => imp.Write(buf),
            Self::Tap(imp) => imp.Write(buf),
        }
    }
}

impl WintunImp {
    pub fn Open(name: &str) -> io::Result<(Self, String)> {
        let api = _api()?;

        let namew = _wide(name);
        let mut adp = unsafe { (api.open)(namew.as_ptr()) };
        if adp.is_null() {
            let typew = _wide("tcpip");
            adp = unsafe { (api.create)(namew.as_ptr(), typew.as_ptr(), ptr::null()) };
            if adp.is_null() {
                return Err(_lasterr("wintun adapter"));
            }
        }

        let ses = unsafe { (api.start)(adp, 0x400000) };
        if ses.is_null() {
            unsafe { (api.close)(adp) };
            return Err(_lasterr("wintun session"));
        }

        let ev = unsafe { (api.ev)(ses) };
        if ev == 0 {
            unsafe { (api.end)(ses) };
            unsafe { (api.close)(adp) };
            return Err(_lasterr("wintun event"));
        }

        Ok((
            Self {
                api,
                adp,
                ses,
                ev,
            },
            name.to_string(),
        ))
    }

    pub fn Read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let mut len: u32 = 0;
            let pkt = unsafe { (self.api.recv)(self.ses, &mut len as *mut u32) };
            if !pkt.is_null() {
                let len = len as usize;
                if buf.len() < len {
                    unsafe { (self.api.rel)(self.ses, pkt) };
                    return Err(io::Error::new(io::ErrorKind::InvalidInput, "buf too small"));
                }

                unsafe {
                    ptr::copy_nonoverlapping(pkt, buf.as_mut_ptr(), len);
                    (self.api.rel)(self.ses, pkt);
                }

                return Ok(len);
            }

            let err = unsafe { GetLastError() };
            if err != ERROR_NO_MORE_ITEMS {
                return Err(_lasterr("wintun recv"));
            }

            let res = unsafe { WaitForSingleObject(self.ev, INFINITE) };
            if res == 0xffffffff {
                return Err(_lasterr("wintun wait"));
            }
        }
    }

    pub fn Write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let len = buf.len();
        if len > u32::MAX as usize {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "pkt too big"));
        }

        let pkt = unsafe { (self.api.aloc)(self.ses, len as u32) };
        if pkt.is_null() {
            return Err(_lasterr("wintun aloc"));
        }

        unsafe {
            ptr::copy_nonoverlapping(buf.as_ptr(), pkt, len);
            (self.api.send)(self.ses, pkt);
        }

        Ok(len)
    }
}

impl Drop for WintunImp {
    fn drop(&mut self) {
        unsafe {
            (self.api.end)(self.ses);
            (self.api.close)(self.adp);
        }
    }
}

impl TapImp {
    pub fn Open(name: &str) -> io::Result<Self> {
        let id = _tap_id(name)?;
        let path = format!("\\\\.\\\\Global\\\\{}.tap", id);
        let wpath = _wide(&path);
        let acc = 0x8000_0000u32 | 0x4000_0000u32;

        let h = unsafe {
            CreateFileW(
                wpath.as_ptr(),
                acc,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null_mut(),
                OPEN_EXISTING,
                0,
                0,
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return Err(_lasterr("tap open"));
        }

        let mut status: u32 = 1;
        let mut out: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                h,
                0x220018,
                (&mut status as *mut u32) as *mut c_void,
                4,
                ptr::null_mut(),
                0,
                &mut out as *mut u32,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            unsafe {
                CloseHandle(h);
            }
            return Err(_lasterr("tap media"));
        }

        Ok(Self { h })
    }

    pub fn Read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut out: u32 = 0;
        let ok = unsafe {
            ReadFile(
                self.h,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut out as *mut u32,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(_lasterr("tap read"));
        }
        Ok(out as usize)
    }

    pub fn Write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut out: u32 = 0;
        let ok = unsafe {
            WriteFile(
                self.h,
                buf.as_ptr(),
                buf.len() as u32,
                &mut out as *mut u32,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(_lasterr("tap write"));
        }
        Ok(out as usize)
    }
}

impl Drop for TapImp {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.h);
        }
    }
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn _reg_open_opt(parent: HKEY, sub: &str) -> io::Result<Option<Key>> {
    let wsub = _wide(sub);
    let mut out: HKEY = 0;
    let res = unsafe { RegOpenKeyExW(parent, wsub.as_ptr(), 0, KEY_READ, &mut out as *mut HKEY) };
    if res == 2 {
        return Ok(None);
    }
    if res != 0 {
        return Err(io::Error::new(io::ErrorKind::Other, format!("reg open err={}", res)));
    }
    Ok(Some(Key(out)))
}

fn _reg_open(parent: HKEY, sub: &str) -> io::Result<Key> {
    _reg_open_opt(parent, sub)?.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "reg key not found"))
}

fn _reg_read_sz(h: HKEY, name: &str) -> io::Result<Option<String>> {
    let wname = _wide(name);
    let mut typ: u32 = 0;
    let mut len: u32 = 0;
    let res = unsafe {
        RegQueryValueExW(
            h,
            wname.as_ptr(),
            ptr::null_mut(),
            &mut typ as *mut u32,
            ptr::null_mut(),
            &mut len as *mut u32,
        )
    };
    if res != 0 {
        return Ok(None);
    }
    if typ != REG_SZ {
        return Ok(None);
    }
    if len == 0 {
        return Ok(Some(String::new()));
    }

    let mut buf: Vec<u16> = vec![0; (len as usize + 1) / 2];
    let res = unsafe {
        RegQueryValueExW(
            h,
            wname.as_ptr(),
            ptr::null_mut(),
            &mut typ as *mut u32,
            buf.as_mut_ptr() as *mut u8,
            &mut len as *mut u32,
        )
    };
    if res != 0 {
        return Ok(None);
    }
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Ok(Some(String::from_utf16_lossy(&buf[..end])))
}

fn _tap_id(name: &str) -> io::Result<String> {
    if name.starts_with('{') && name.ends_with('}') {
        return Ok(name.to_string());
    }

    let base = _reg_open(
        HKEY_LOCAL_MACHINE,
        "SYSTEM\\CurrentControlSet\\Control\\Network\\{4D36E972-E325-11CE-BFC1-08002BE10318}",
    )?;

    let mut idx: u32 = 0;
    loop {
        let mut nbuf: [u16; 128] = [0; 128];
        let mut nlen: u32 = nbuf.len() as u32;
        let res = unsafe {
            RegEnumKeyExW(
                base.0,
                idx,
                nbuf.as_mut_ptr(),
                &mut nlen as *mut u32,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if res == ERROR_NO_MORE_ITEMS {
            break;
        }
        if res != 0 {
            return Err(io::Error::new(io::ErrorKind::Other, format!("reg enum err={}", res)));
        }
        let inst = String::from_utf16_lossy(&nbuf[..nlen as usize]);
        idx += 1;

        let Some(inst_key) = _reg_open_opt(base.0, &inst)? else {
            continue;
        };
        let Some(conn_key) = _reg_open_opt(inst_key.0, "Connection")? else {
            continue;
        };
        if let Some(v) = _reg_read_sz(conn_key.0, "Name")? {
            if v.eq_ignore_ascii_case(name) {
                return Ok(inst);
            }
        }
    }

    Err(io::Error::new(io::ErrorKind::NotFound, "tap not found"))
}

fn _api() -> io::Result<Api> {
    let dll = unsafe { LoadLibraryA(b"wintun.dll\0".as_ptr()) };
    if dll == 0 {
        return Err(_lasterr("wintun.dll"));
    }

 unsafe {
  Ok(Api {
   create: _proc(dll, b"WintunCreateAdapter\0")?,
   open: _proc(dll, b"WintunOpenAdapter\0")?,
   close: _proc(dll, b"WintunCloseAdapter\0")?,
   start: _proc(dll, b"WintunStartSession\0")?,
   end: _proc(dll, b"WintunEndSession\0")?,
   recv: _proc(dll, b"WintunReceivePacket\0")?,
   rel: _proc(dll, b"WintunReleaseReceivePacket\0")?,
   aloc: _proc(dll, b"WintunAllocateSendPacket\0")?,
   send: _proc(dll, b"WintunSendPacket\0")?,
   ev: _proc(dll, b"WintunGetReadWaitEvent\0")?,
  })
 }
}

unsafe fn _proc<T>(dll: isize, name: &[u8]) -> io::Result<T> {
 let proc = GetProcAddress(dll, name.as_ptr()).ok_or_else(|| _lasterr("wintun proc"))?;
 Ok(std::mem::transmute_copy(&proc))
}

fn _wide(s: &str) -> Vec<u16> {
 let mut wide: Vec<u16> = s.encode_utf16().collect();
 wide.push(0);
 wide
}

fn _lasterr(tag: &str) -> io::Error {
 let err = unsafe { GetLastError() };
 io::Error::new(io::ErrorKind::Other, format!("{} err={}", tag, err))
}

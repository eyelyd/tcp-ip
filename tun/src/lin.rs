#![cfg(target_os = "linux")]

use std::ffi::CString;
use std::io;
use std::os::unix::io::FromRawFd;

const IFF_TUN: i16 = 0x0001;
const IFF_TAP: i16 = 0x0002;
const IFF_NO_PI: i16 = 0x1000;

const TUNSETIFF: u64 = 0x400454ca;

#[repr(C)]
struct Ifreq {
 name: [libc::c_char; libc::IFNAMSIZ],
 data: [u8; 24],
}

pub struct Imp {
 file: std::fs::File,
}

impl Imp {
 pub fn Open(name: &str) -> io::Result<(Self, String)> {
  _Open(name, IFF_TUN | IFF_NO_PI)
 }

 pub fn OpenTap(name: &str) -> io::Result<(Self, String)> {
  _Open(name, IFF_TAP | IFF_NO_PI)
 }
}

fn _Open(name: &str, flags: i16) -> io::Result<(Imp, String)> {
 let fd = unsafe {
  libc::open(
   b"/dev/net/tun\0".as_ptr() as *const libc::c_char,
   libc::O_RDWR,
  )
 };
 if fd < 0 {
  return Err(io::Error::last_os_error());
 }

 let mut ifr = Ifreq {
  name: [0; libc::IFNAMSIZ],
  data: [0; 24],
 };

 let flg = (flags as libc::c_short).to_ne_bytes();
 ifr.data[0] = flg[0];
 ifr.data[1] = flg[1];

 let cstr = match CString::new(name) {
  Ok(cstr) => cstr,
  Err(_) => {
   unsafe {
    libc::close(fd);
   }
   return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad name"));
  }
 };
 let bytes = cstr.as_bytes_with_nul();
 if bytes.len() > libc::IFNAMSIZ {
  unsafe {
   libc::close(fd);
  }
  return Err(io::Error::new(io::ErrorKind::InvalidInput, "name too long"));
 }
 for (i, b) in bytes.iter().enumerate() {
  ifr.name[i] = *b as libc::c_char;
 }

 let res = unsafe { libc::ioctl(fd, TUNSETIFF as _, &mut ifr) };
 if res < 0 {
  let err = io::Error::last_os_error();
  unsafe {
   libc::close(fd);
  }
  return Err(err);
 }

 let file = unsafe { std::fs::File::from_raw_fd(fd) };
 Ok((Imp { file }, name.to_string()))
}

impl Imp {
 pub fn Read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
  use std::io::Read;
  self.file.read(buf)
 }

 pub fn Write(&mut self, buf: &[u8]) -> io::Result<usize> {
  use std::io::Write;
  self.file.write(buf)
 }
}

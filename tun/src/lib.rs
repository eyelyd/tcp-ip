#![allow(non_snake_case)]

use std::io;

#[cfg(target_os = "linux")]
mod lin;
#[cfg(target_os = "windows")]
mod win;

#[cfg(target_os = "linux")]
use lin::Imp;
#[cfg(target_os = "windows")]
use win::Imp;

pub struct Dev {
 name: String,
 imp: Imp,
}

impl Dev {
 pub fn Open(name: &str) -> io::Result<Self> {
  let (imp, name) = Imp::Open(name)?;
  Ok(Self { name, imp })
 }

 pub fn OpenTap(name: &str) -> io::Result<Self> {
  let (imp, name) = Imp::OpenTap(name)?;
  Ok(Self { name, imp })
 }

 pub fn Read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
  self.imp.Read(buf)
 }

 pub fn Write(&mut self, buf: &[u8]) -> io::Result<usize> {
  self.imp.Write(buf)
 }

 pub fn Name(&self) -> &str {
  &self.name
 }
}

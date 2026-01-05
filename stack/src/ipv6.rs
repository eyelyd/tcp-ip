#![allow(non_snake_case)]

use std::net::Ipv6Addr;

#[derive(Clone, Copy, Debug)]
pub struct Hdr {
 src: [u8; 16],
 dst: [u8; 16],
 next: u8,
 hop: u8,
 len: u16,
}

impl Hdr {
 pub fn Parse(buf: &[u8]) -> Option<Self> {
  if buf.len() < 40 {
   return None;
  }

  let ver = buf[0] >> 4;
  if ver != 6 {
   return None;
  }

  let len = u16::from_be_bytes([buf[4], buf[5]]);
  let next = buf[6];
  let hop = buf[7];

  let mut src: [u8; 16] = [0; 16];
  let mut dst: [u8; 16] = [0; 16];
  src.copy_from_slice(&buf[8..24]);
  dst.copy_from_slice(&buf[24..40]);

  Some(Self { src, dst, next, hop, len })
 }

 pub fn Src(&self) -> Ipv6Addr {
  Ipv6Addr::from(self.src)
 }

 pub fn Dst(&self) -> Ipv6Addr {
  Ipv6Addr::from(self.dst)
 }

 pub fn SrcRaw(&self) -> [u8; 16] {
  self.src
 }

 pub fn DstRaw(&self) -> [u8; 16] {
  self.dst
 }

 pub fn Next(&self) -> u8 {
  self.next
 }

 pub fn Hop(&self) -> u8 {
  self.hop
 }

 pub fn Len(&self) -> u16 {
  self.len
 }
}

pub fn Build(src: [u8; 16], dst: [u8; 16], next: u8, hop: u8, pay: &[u8], out: &mut Vec<u8>) {
 out.clear();
 out.reserve(40 + pay.len());

 let ver: u32 = 6u32 << 28;
 out.extend_from_slice(&ver.to_be_bytes());
 out.extend_from_slice(&(pay.len() as u16).to_be_bytes());
 out.push(next);
 out.push(hop);
 out.extend_from_slice(&src);
 out.extend_from_slice(&dst);
 out.extend_from_slice(pay);
}

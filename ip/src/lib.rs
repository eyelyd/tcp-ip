#![allow(non_snake_case)]

use std::net::Ipv4Addr;

#[derive(Clone, Copy, Debug)]
pub struct Hdr {
 src: [u8; 4],
 dst: [u8; 4],
 proto: u8,
 ttl: u8,
 len: u16,
 ihl: u8,
}

impl Hdr {
 pub fn Parse(buf: &[u8]) -> Option<Self> {
  if buf.len() < 20 {
   return None;
  }

  let ver = buf[0] >> 4;
  if ver != 4 {
   return None;
  }

  let ihl = (buf[0] & 0x0f) * 4;
  if ihl < 20 {
   return None;
  }

  if buf.len() < ihl as usize {
   return None;
  }

  let len = u16::from_be_bytes([buf[2], buf[3]]);
  let ttl = buf[8];
  let proto = buf[9];

  let src = [buf[12], buf[13], buf[14], buf[15]];
  let dst = [buf[16], buf[17], buf[18], buf[19]];

  Some(Self {
   src,
   dst,
   proto,
   ttl,
   len,
   ihl: ihl / 4,
  })
 }

 pub fn Src(&self) -> Ipv4Addr {
  Ipv4Addr::new(self.src[0], self.src[1], self.src[2], self.src[3])
 }

 pub fn Dst(&self) -> Ipv4Addr {
  Ipv4Addr::new(self.dst[0], self.dst[1], self.dst[2], self.dst[3])
 }

 pub fn Proto(&self) -> u8 {
  self.proto
 }

 pub fn Ttl(&self) -> u8 {
  self.ttl
 }

 pub fn Len(&self) -> u16 {
  self.len
 }

 pub fn Ihl(&self) -> u8 {
  self.ihl
 }
}

pub fn Sum(buf: &[u8]) -> u16 {
 let mut sum: u32 = 0;
 let mut i = 0;

 while i + 1 < buf.len() {
  let val = u16::from_be_bytes([buf[i], buf[i + 1]]) as u32;
  sum = sum.wrapping_add(val);
  i += 2;
 }

 if i < buf.len() {
  let val = u16::from_be_bytes([buf[i], 0]) as u32;
  sum = sum.wrapping_add(val);
 }

 while (sum >> 16) != 0 {
  sum = (sum & 0xffff) + (sum >> 16);
 }

 !(sum as u16)
}

pub fn Build(src: [u8; 4], dst: [u8; 4], proto: u8, ttl: u8, pay: &[u8], out: &mut Vec<u8>) {
 out.clear();
 out.reserve(20 + pay.len());

 let len = (20 + pay.len()) as u16;

 out.push((4u8 << 4) | 5u8);
 out.push(0);
 out.extend_from_slice(&len.to_be_bytes());
 out.extend_from_slice(&0u16.to_be_bytes());
 out.extend_from_slice(&0u16.to_be_bytes());
 out.push(ttl);
 out.push(proto);
 out.extend_from_slice(&0u16.to_be_bytes());
 out.extend_from_slice(&src);
 out.extend_from_slice(&dst);
 out.extend_from_slice(pay);

 let sum = Sum(&out[..20]);
 out[10..12].copy_from_slice(&sum.to_be_bytes());
}

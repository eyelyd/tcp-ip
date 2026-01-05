#![allow(non_snake_case)]

pub struct Seg<'a> {
 src: u16,
 dst: u16,
 len: u16,
 sum: u16,
 data: &'a [u8],
}

impl<'a> Seg<'a> {
 pub fn Src(&self) -> u16 {
  self.src
 }

 pub fn Dst(&self) -> u16 {
  self.dst
 }

 pub fn Len(&self) -> u16 {
  self.len
 }

 pub fn Sum(&self) -> u16 {
  self.sum
 }

 pub fn Data(&self) -> &'a [u8] {
  self.data
 }
}

pub fn Parse(buf: &[u8]) -> Option<Seg<'_>> {
 if buf.len() < 8 {
  return None;
 }

 let src = u16::from_be_bytes([buf[0], buf[1]]);
 let dst = u16::from_be_bytes([buf[2], buf[3]]);
 let len = u16::from_be_bytes([buf[4], buf[5]]);
 let sum = u16::from_be_bytes([buf[6], buf[7]]);

 if len < 8 {
  return None;
 }

 let end = len as usize;
 if buf.len() < end {
  return None;
 }

 Some(Seg {
  src,
  dst,
  len,
  sum,
  data: &buf[8..end],
 })
}

pub fn Build(sip: [u8; 4], dip: [u8; 4], src: u16, dst: u16, data: &[u8], out: &mut Vec<u8>) {
 out.clear();
 out.reserve(8 + data.len());

 let len = (8 + data.len()) as u16;

 out.extend_from_slice(&src.to_be_bytes());
 out.extend_from_slice(&dst.to_be_bytes());
 out.extend_from_slice(&len.to_be_bytes());
 out.extend_from_slice(&0u16.to_be_bytes());
 out.extend_from_slice(data);

 let sum = Sum(sip, dip, out);
 out[6..8].copy_from_slice(&sum.to_be_bytes());
}

pub fn Sum(sip: [u8; 4], dip: [u8; 4], buf: &[u8]) -> u16 {
 let mut sum: u32 = 0;

 sum = sum.wrapping_add(u16::from_be_bytes([sip[0], sip[1]]) as u32);
 sum = sum.wrapping_add(u16::from_be_bytes([sip[2], sip[3]]) as u32);
 sum = sum.wrapping_add(u16::from_be_bytes([dip[0], dip[1]]) as u32);
 sum = sum.wrapping_add(u16::from_be_bytes([dip[2], dip[3]]) as u32);

 sum = sum.wrapping_add(17u16 as u32);
 sum = sum.wrapping_add((buf.len() as u16) as u32);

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

 let out = !(sum as u16);
 if out == 0 {
  0xffff
 } else {
  out
 }
}

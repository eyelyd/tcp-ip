#![allow(non_snake_case)]

pub struct Seg<'a> {
 src: u16,
 dst: u16,
 seq: u32,
 ack: u32,
 off: u8,
 flg: u16,
 win: u16,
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

 pub fn Seq(&self) -> u32 {
  self.seq
 }

 pub fn Ack(&self) -> u32 {
  self.ack
 }

 pub fn Flg(&self) -> u16 {
  self.flg
 }

 pub fn Win(&self) -> u16 {
  self.win
 }

 pub fn Sum(&self) -> u16 {
  self.sum
 }

 pub fn Data(&self) -> &'a [u8] {
  self.data
 }

 pub fn Off(&self) -> u8 {
  self.off
 }
}

pub fn Parse(buf: &[u8]) -> Option<Seg<'_>> {
 if buf.len() < 20 {
  return None;
 }

 let src = u16::from_be_bytes([buf[0], buf[1]]);
 let dst = u16::from_be_bytes([buf[2], buf[3]]);
 let seq = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]);
 let ack = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]);

 let off = buf[12] >> 4;
 let hlen = (off as usize) * 4;
 if off < 5 {
  return None;
 }
 if buf.len() < hlen {
  return None;
 }

 let flg = (((buf[12] as u16) & 0x01) << 8) | (buf[13] as u16);
 let win = u16::from_be_bytes([buf[14], buf[15]]);
 let sum = u16::from_be_bytes([buf[16], buf[17]]);

 Some(Seg {
  src,
  dst,
  seq,
  ack,
  off,
  flg,
  win,
  sum,
  data: &buf[hlen..],
 })
}

pub fn Build(sip: [u8; 4], dip: [u8; 4], src: u16, dst: u16, seq: u32, ack: u32, flg: u16, win: u16, data: &[u8], out: &mut Vec<u8>) {
 out.clear();
 out.reserve(20 + data.len());

 out.extend_from_slice(&src.to_be_bytes());
 out.extend_from_slice(&dst.to_be_bytes());
 out.extend_from_slice(&seq.to_be_bytes());
 out.extend_from_slice(&ack.to_be_bytes());

 let off: u8 = 5;
 let b12 = (off << 4) | (((flg >> 8) as u8) & 0x01);
 let b13 = (flg & 0xff) as u8;
 out.push(b12);
 out.push(b13);

 out.extend_from_slice(&win.to_be_bytes());
 out.extend_from_slice(&0u16.to_be_bytes());
 out.extend_from_slice(&0u16.to_be_bytes());
 out.extend_from_slice(data);

 let sum = Sum(sip, dip, out);
 out[16..18].copy_from_slice(&sum.to_be_bytes());
}

pub fn Sum(sip: [u8; 4], dip: [u8; 4], buf: &[u8]) -> u16 {
 let mut sum: u32 = 0;

 sum = sum.wrapping_add(u16::from_be_bytes([sip[0], sip[1]]) as u32);
 sum = sum.wrapping_add(u16::from_be_bytes([sip[2], sip[3]]) as u32);
 sum = sum.wrapping_add(u16::from_be_bytes([dip[0], dip[1]]) as u32);
 sum = sum.wrapping_add(u16::from_be_bytes([dip[2], dip[3]]) as u32);

 sum = sum.wrapping_add(6u16 as u32);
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

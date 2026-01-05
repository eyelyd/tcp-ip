#![allow(non_snake_case)]

#[derive(Clone, Copy)]
pub struct Hdr {
 src: [u8; 6],
 typ: u16,
}

impl Hdr {
 pub fn Src(&self) -> [u8; 6] {
  self.src
 }

 pub fn Typ(&self) -> u16 {
  self.typ
 }
}

pub fn Parse(buf: &[u8]) -> Option<(Hdr, &[u8])> {
 if buf.len() < 14 {
  return None;
 }

 let mut src: [u8; 6] = [0; 6];
 src.copy_from_slice(&buf[6..12]);
 let typ = u16::from_be_bytes([buf[12], buf[13]]);

 Some((Hdr { src, typ }, &buf[14..]))
}

pub fn Build(dst: [u8; 6], src: [u8; 6], typ: u16, pay: &[u8], out: &mut Vec<u8>) {
 out.clear();
 out.reserve(14 + pay.len());
 out.extend_from_slice(&dst);
 out.extend_from_slice(&src);
 out.extend_from_slice(&typ.to_be_bytes());
 out.extend_from_slice(pay);
}

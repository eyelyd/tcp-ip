#![allow(non_snake_case)]

pub struct Msg<'a> {
 typ: u8,
 code: u8,
 id: u16,
 seq: u16,
 data: &'a [u8],
}

impl<'a> Msg<'a> {
 pub fn Typ(&self) -> u8 {
  self.typ
 }

 pub fn Code(&self) -> u8 {
  self.code
 }

 pub fn Id(&self) -> u16 {
  self.id
 }

 pub fn Seq(&self) -> u16 {
  self.seq
 }

 pub fn Data(&self) -> &'a [u8] {
  self.data
 }
}

pub fn Parse(buf: &[u8]) -> Option<Msg<'_>> {
 if buf.len() < 8 {
  return None;
 }

 let typ = buf[0];
 let code = buf[1];
 let id = u16::from_be_bytes([buf[4], buf[5]]);
 let seq = u16::from_be_bytes([buf[6], buf[7]]);

 Some(Msg {
  typ,
  code,
  id,
  seq,
  data: &buf[8..],
 })
}

pub fn Reply(req: &Msg<'_>, out: &mut Vec<u8>) {
 out.clear();
 out.reserve(8 + req.data.len());

 out.push(0);
 out.push(0);
 out.push(0);
 out.push(0);
 out.extend_from_slice(&req.id.to_be_bytes());
 out.extend_from_slice(&req.seq.to_be_bytes());
 out.extend_from_slice(req.data);

 let sum = ip::Sum(out);
 out[2..4].copy_from_slice(&sum.to_be_bytes());
}

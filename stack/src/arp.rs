#![allow(non_snake_case)]

#[derive(Clone, Copy)]
pub struct Pkt<'a> {
 sha: &'a [u8],
 spa: [u8; 4],
 tpa: [u8; 4],
 op: u16,
}

impl<'a> Pkt<'a> {
 pub fn Op(&self) -> u16 {
  self.op
 }

 pub fn Sha(&self) -> &'a [u8] {
  self.sha
 }

 pub fn Spa(&self) -> [u8; 4] {
  self.spa
 }

 pub fn Tpa(&self) -> [u8; 4] {
  self.tpa
 }
}

pub fn Parse(buf: &[u8]) -> Option<Pkt<'_>> {
 if buf.len() < 28 {
  return None;
 }

 let htype = u16::from_be_bytes([buf[0], buf[1]]);
 let ptype = u16::from_be_bytes([buf[2], buf[3]]);
 let hlen = buf[4];
 let plen = buf[5];
 let op = u16::from_be_bytes([buf[6], buf[7]]);

 if htype != 1 || ptype != 0x0800 || hlen != 6 || plen != 4 {
  return None;
 }

 let sha = &buf[8..14];
 let spa = [buf[14], buf[15], buf[16], buf[17]];
 let tpa = [buf[24], buf[25], buf[26], buf[27]];

 Some(Pkt { sha, spa, tpa, op })
}

pub fn Reply(req: &Pkt<'_>, mac: [u8; 6], ip: [u8; 4], out: &mut Vec<u8>) {
 out.clear();
 out.reserve(28);

 out.extend_from_slice(&1u16.to_be_bytes());
 out.extend_from_slice(&0x0800u16.to_be_bytes());
 out.push(6);
 out.push(4);
 out.extend_from_slice(&2u16.to_be_bytes());
 out.extend_from_slice(&mac);
 out.extend_from_slice(&ip);
 out.extend_from_slice(req.Sha());
 out.extend_from_slice(&req.Spa());
}

#![allow(non_snake_case)]

pub fn Sum(src: [u8; 16], dst: [u8; 16], next: u8, buf: &[u8]) -> u16 {
 let mut sum: u32 = 0;

 let mut i = 0;
 while i < 16 {
  sum = sum.wrapping_add(u16::from_be_bytes([src[i], src[i + 1]]) as u32);
  i += 2;
 }

 i = 0;
 while i < 16 {
  sum = sum.wrapping_add(u16::from_be_bytes([dst[i], dst[i + 1]]) as u32);
  i += 2;
 }

 let len = buf.len() as u32;
 sum = sum.wrapping_add(((len >> 16) as u16) as u32);
 sum = sum.wrapping_add(((len & 0xffff) as u16) as u32);

 sum = sum.wrapping_add(next as u32);

 i = 0;
 while i + 1 < buf.len() {
  sum = sum.wrapping_add(u16::from_be_bytes([buf[i], buf[i + 1]]) as u32);
  i += 2;
 }
 if i < buf.len() {
  sum = sum.wrapping_add(u16::from_be_bytes([buf[i], 0]) as u32);
 }

 while (sum >> 16) != 0 {
  sum = (sum & 0xffff) + (sum >> 16);
 }

 !(sum as u16)
}

pub fn EchoReply(src: [u8; 16], dst: [u8; 16], req: &[u8], out: &mut Vec<u8>) -> Option<()> {
 if req.len() < 8 {
  return None;
 }
 if req[0] != 128 {
  return None;
 }
 if req[1] != 0 {
  return None;
 }

 out.clear();
 out.reserve(req.len());
 out.push(129);
 out.push(0);
 out.extend_from_slice(&0u16.to_be_bytes());
 out.extend_from_slice(&req[4..]);

 let sum = Sum(src, dst, 58, out);
 out[2..4].copy_from_slice(&sum.to_be_bytes());
 Some(())
}

pub fn NdpNsParse(src: [u8; 16], dst: [u8; 16], buf: &[u8]) -> Option<([u8; 16], Option<[u8; 6]>, bool)> {
 if buf.len() < 24 {
  return None;
 }
 if buf[0] != 135 {
  return None;
 }
 if buf[1] != 0 {
  return None;
 }

 if buf[4..8] != [0, 0, 0, 0] {
  return None;
 }

 if Sum(src, dst, 58, buf) != 0 {
  return None;
 }

 let mut target: [u8; 16] = [0; 16];
 target.copy_from_slice(&buf[8..24]);

 if target[0] == 0xff {
  return None;
 }

 let dad = src == [0; 16];

 let mut sm: Option<[u8; 6]> = None;
 let mut i = 24usize;
 while i + 2 <= buf.len() {
  let typ = buf[i];
  let len = buf[i + 1];
  if len == 0 {
   break;
  }
  let blen = (len as usize) * 8;
  if i + blen > buf.len() {
   break;
  }
  if typ == 1 && len == 1 {
   if !dad {
    let mut m: [u8; 6] = [0; 6];
    m.copy_from_slice(&buf[i + 2..i + 8]);
    sm = Some(m);
   }
   break;
  }
  i += blen;
 }

 Some((target, sm, dad))
}

pub fn NdpNa(src: [u8; 16], dst: [u8; 16], flg: u32, mac: [u8; 6], target: [u8; 16], out: &mut Vec<u8>) {
 out.clear();
 out.reserve(32);
 out.push(136);
 out.push(0);
 out.extend_from_slice(&0u16.to_be_bytes());
 out.extend_from_slice(&flg.to_be_bytes());
 out.extend_from_slice(&target);
 out.push(2);
 out.push(1);
 out.extend_from_slice(&mac);

 let sum = Sum(src, dst, 58, out);
 out[2..4].copy_from_slice(&sum.to_be_bytes());
}

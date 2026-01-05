#![allow(non_snake_case)]

use std::io;
use std::net::Ipv6Addr;

mod arp;
mod eth;
mod icmp6;
mod ipv6;

pub struct Stack {
 dev: tun::Dev,
 tap: bool,
}

impl Stack {
 pub fn Open(name: &str) -> io::Result<Self> {
  let dev = tun::Dev::Open(name)?;
  Ok(Self { dev, tap: false })
 }

 pub fn OpenTap(name: &str) -> io::Result<Self> {
  let dev = tun::Dev::OpenTap(name)?;
  Ok(Self { dev, tap: true })
 }

 pub fn Name(&self) -> &str {
  self.dev.Name()
 }

 pub fn Run(&mut self) -> io::Result<()> {
  let mut buf = [0u8; 65535];
  let mut pay: Vec<u8> = Vec::new();
  let mut up: Vec<u8> = Vec::new();
  let mut tp: Vec<u8> = Vec::new();
  let mut pkt: Vec<u8> = Vec::new();
  let mut frm: Vec<u8> = Vec::new();
  let port: u16 = 9000;
  let tport: u16 = 9001;

  let iptap: [u8; 4] = [10, 0, 0, 2];
  let mac: [u8; 6] = [2, 0, 0, 0, 0, 2];
  let ip6tap: [u8; 16] = [0xfd, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];

  let mut st: u8 = 0;
  let mut lseq: u32 = 0;
  let mut rseq: u32 = 0;
  let mut lip: [u8; 4] = [0; 4];
  let mut rip: [u8; 4] = [0; 4];
  let mut lpt: u16 = 0;
  let mut rpt: u16 = 0;

  loop {
   let len = self.dev.Read(&mut buf)?;

   let mut plen = len;
   let mut sm: [u8; 6] = [0; 6];
   let mut ipbuf: &[u8] = &buf[..len];
   let mut v6 = false;

   if self.tap {
    let Some((eh, pay0)) = eth::Parse(&buf[..len]) else {
     println!("frm len={}", len);
     continue;
    };

    sm = eh.Src();

    if eh.Typ() == 0x0806 {
     if let Some(ap) = arp::Parse(pay0) {
      if ap.Op() == 1 && ap.Tpa() == iptap {
       arp::Reply(&ap, mac, iptap, &mut pkt);
       let mut dst: [u8; 6] = [0; 6];
       dst.copy_from_slice(ap.Sha());
       eth::Build(dst, mac, 0x0806, &pkt, &mut frm);
       let _ = self.dev.Write(&frm)?;
      }
     }
     continue;
    }

    if eh.Typ() == 0x86DD {
     v6 = true;
    } else if eh.Typ() != 0x0800 {
     continue;
    }

    ipbuf = pay0;
    plen = ipbuf.len();
   } else {
    if len != 0 && (buf[0] >> 4) == 6 {
     v6 = true;
    }
   }

   if !v6 {
    let p = ipbuf;
    if let Some(hdr) = ip::Hdr::Parse(p) {
     if self.tap {
      if hdr.Dst().octets() != iptap {
       continue;
      }
     }

     if hdr.Proto() == 1 {
      let ihl = (hdr.Ihl() as usize) * 4;
      let end = usize::min(plen, hdr.Len() as usize);
      if ihl <= end {
       if let Some(msg) = icmp::Parse(&p[ihl..end]) {
        if msg.Typ() == 8 && msg.Code() == 0 {
         icmp::Reply(&msg, &mut pay);
         ip::Build(
          hdr.Dst().octets(),
          hdr.Src().octets(),
          1,
          64,
          &pay,
          &mut pkt,
         );
         if self.tap {
          eth::Build(sm, mac, 0x0800, &pkt, &mut frm);
          let _ = self.dev.Write(&frm)?;
         } else {
          let _ = self.dev.Write(&pkt)?;
         }
        }
       }
      }
     }

     if hdr.Proto() == 17 {
      let ihl = (hdr.Ihl() as usize) * 4;
      let end = usize::min(plen, hdr.Len() as usize);
      if ihl <= end {
       if let Some(seg) = udp::Parse(&p[ihl..end]) {
        if seg.Dst() == port {
         udp::Build(
          hdr.Dst().octets(),
          hdr.Src().octets(),
          seg.Dst(),
          seg.Src(),
          seg.Data(),
          &mut up,
         );
         ip::Build(
          hdr.Dst().octets(),
          hdr.Src().octets(),
          17,
          64,
          &up,
          &mut pkt,
         );
         if self.tap {
          eth::Build(sm, mac, 0x0800, &pkt, &mut frm);
          let _ = self.dev.Write(&frm)?;
         } else {
          let _ = self.dev.Write(&pkt)?;
         }
        }

        println!(
         "udp {}:{} -> {}:{} len={}",
         hdr.Src(),
         seg.Src(),
         hdr.Dst(),
         seg.Dst(),
         seg.Len(),
        );
        continue;
       }
      }
     }

     if hdr.Proto() == 6 {
      let fin: u16 = 0x001;
      let syn: u16 = 0x002;
      let rst: u16 = 0x004;
      let psh: u16 = 0x008;
      let ack: u16 = 0x010;

      let ihl = (hdr.Ihl() as usize) * 4;
      let end = usize::min(plen, hdr.Len() as usize);
      if ihl <= end {
       if let Some(seg) = tcp::Parse(&p[ihl..end]) {
        if seg.Dst() != tport {
         continue;
        }

        let sip = hdr.Src().octets();
        let dip = hdr.Dst().octets();

        if st != 0 {
         if sip != rip || dip != lip || seg.Src() != rpt || seg.Dst() != lpt {
          continue;
         }
        }

        if (seg.Flg() & rst) != 0 {
         st = 0;
         continue;
        }

        if st == 0 {
         if (seg.Flg() & syn) != 0 {
          lip = dip;
          rip = sip;
          lpt = seg.Dst();
          rpt = seg.Src();

          rseq = seg.Seq().wrapping_add(1);
          lseq = 1;

          tcp::Build(lip, rip, lpt, rpt, lseq, rseq, syn | ack, 65535, &[], &mut tp);
          ip::Build(lip, rip, 6, 64, &tp, &mut pkt);
          if self.tap {
           eth::Build(sm, mac, 0x0800, &pkt, &mut frm);
           let _ = self.dev.Write(&frm)?;
          } else {
           let _ = self.dev.Write(&pkt)?;
          }

          lseq = lseq.wrapping_add(1);
          st = 1;
         }
         continue;
        }

        if st == 1 {
         if (seg.Flg() & ack) != 0 && seg.Ack() == lseq {
          st = 2;
         }
         continue;
        }

        if seg.Seq() != rseq {
         tcp::Build(lip, rip, lpt, rpt, lseq, rseq, ack, 65535, &[], &mut tp);
         ip::Build(lip, rip, 6, 64, &tp, &mut pkt);
         if self.tap {
          eth::Build(sm, mac, 0x0800, &pkt, &mut frm);
          let _ = self.dev.Write(&frm)?;
         } else {
          let _ = self.dev.Write(&pkt)?;
         }
         continue;
        }

        if (seg.Flg() & fin) != 0 {
         rseq = rseq.wrapping_add(1);
         tcp::Build(lip, rip, lpt, rpt, lseq, rseq, fin | ack, 65535, &[], &mut tp);
         ip::Build(lip, rip, 6, 64, &tp, &mut pkt);
         if self.tap {
          eth::Build(sm, mac, 0x0800, &pkt, &mut frm);
          let _ = self.dev.Write(&frm)?;
         } else {
          let _ = self.dev.Write(&pkt)?;
         }
         lseq = lseq.wrapping_add(1);
         st = 0;
         continue;
        }

        if seg.Data().len() != 0 {
         rseq = rseq.wrapping_add(seg.Data().len() as u32);
         tcp::Build(lip, rip, lpt, rpt, lseq, rseq, ack | psh, 65535, seg.Data(), &mut tp);
         ip::Build(lip, rip, 6, 64, &tp, &mut pkt);
         if self.tap {
          eth::Build(sm, mac, 0x0800, &pkt, &mut frm);
          let _ = self.dev.Write(&frm)?;
         } else {
          let _ = self.dev.Write(&pkt)?;
         }
         lseq = lseq.wrapping_add(seg.Data().len() as u32);
        } else {
         tcp::Build(lip, rip, lpt, rpt, lseq, rseq, ack, 65535, &[], &mut tp);
         ip::Build(lip, rip, 6, 64, &tp, &mut pkt);
         if self.tap {
          eth::Build(sm, mac, 0x0800, &pkt, &mut frm);
          let _ = self.dev.Write(&frm)?;
         } else {
          let _ = self.dev.Write(&pkt)?;
         }
        }

        println!(
         "tcp {}:{} -> {}:{} flg={} len={}",
         hdr.Src(),
         seg.Src(),
         hdr.Dst(),
         seg.Dst(),
         seg.Flg(),
         seg.Data().len(),
        );
        continue;
       }
      }
     }

     println!(
      "ip {} -> {} proto={} ttl={} len={}",
      hdr.Src(),
      hdr.Dst(),
      hdr.Proto(),
      hdr.Ttl(),
      hdr.Len(),
     );
     continue;
    }

    if ipv6::Hdr::Parse(p).is_some() {
     v6 = true;
    } else {
     println!("pkt len={}", len);
     continue;
    }
   }

   if v6 {
    let p = ipbuf;
    let Some(h6) = ipv6::Hdr::Parse(p) else {
     println!("pkt len={}", len);
     continue;
    };

    let end = usize::min(plen, 40 + (h6.Len() as usize));
    if end < 40 {
     continue;
    }
    let pay6 = &p[40..end];

    if h6.Next() == 58 {
     if h6.DstRaw() == ip6tap {
      if let Some(_) = icmp6::EchoReply(h6.DstRaw(), h6.SrcRaw(), pay6, &mut pay) {
       ipv6::Build(h6.DstRaw(), h6.SrcRaw(), 58, 64, &pay, &mut pkt);
       if self.tap {
        eth::Build(sm, mac, 0x86DD, &pkt, &mut frm);
        let _ = self.dev.Write(&frm)?;
       } else {
        let _ = self.dev.Write(&pkt)?;
       }
       continue;
      }
     }

     if let Some((tgt, _sm2, dad)) = icmp6::NdpNsParse(h6.SrcRaw(), h6.DstRaw(), pay6) {
      if h6.Hop() != 255 {
       if cfg!(debug_assertions) {
        println!(
         "ndp drop hop={} {} -> {} target={}",
         h6.Hop(),
         h6.Src(),
         h6.Dst(),
         Ipv6Addr::from(tgt)
        );
       }
       continue;
      }

      if cfg!(debug_assertions) {
       println!("ndp ns {} -> {} target={}", h6.Src(), h6.Dst(), Ipv6Addr::from(tgt));
      }
      if tgt == ip6tap {
       let z: [u8; 16] = [0; 16];
       let m6: [u8; 16] = [0xff, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
       let mm: [u8; 6] = [0x33, 0x33, 0, 0, 0, 1];
       let flg_dad: u32 = 0x2000_0000;
       let flg: u32 = 0x6000_0000;

       if dad || h6.SrcRaw() == z {
        if cfg!(debug_assertions) {
         println!("ndp na dad -> ff02::1 target={}", Ipv6Addr::from(ip6tap));
        }
        icmp6::NdpNa(ip6tap, m6, flg_dad, mac, ip6tap, &mut pay);
        ipv6::Build(ip6tap, m6, 58, 255, &pay, &mut pkt);
        if self.tap {
         eth::Build(mm, mac, 0x86DD, &pkt, &mut frm);
         let _ = self.dev.Write(&frm)?;
        } else {
         let _ = self.dev.Write(&pkt)?;
        }
       } else {
        if cfg!(debug_assertions) {
         println!("ndp na -> {} target={}", h6.Src(), Ipv6Addr::from(ip6tap));
        }
        icmp6::NdpNa(ip6tap, h6.SrcRaw(), flg, mac, ip6tap, &mut pay);
        ipv6::Build(ip6tap, h6.SrcRaw(), 58, 255, &pay, &mut pkt);
        if self.tap {
         eth::Build(sm, mac, 0x86DD, &pkt, &mut frm);
         let _ = self.dev.Write(&frm)?;
        } else {
         let _ = self.dev.Write(&pkt)?;
        }
       }
       continue;
      }
     }
    }

    println!(
     "ip6 {} -> {} next={} hop={} len={}",
     h6.Src(),
     h6.Dst(),
     h6.Next(),
     h6.Hop(),
     h6.Len(),
    );
    continue;
   }
  }
 }
}

use std::io;

fn main() {
 if let Err(err) = _run() {
  eprintln!("{}", err);
  std::process::exit(1);
 }
}

fn _run() -> io::Result<()> {
 let args: Vec<String> = std::env::args().collect();
 if args.len() < 2 {
  return Err(io::Error::new(
   io::ErrorKind::InvalidInput,
   "usage: cli [--tap] <name>",
  ));
 }

 let mut tap = false;
 let mut name: Option<String> = None;
 for a in args.iter().skip(1) {
  if a == "--tap" {
   tap = true;
  } else if name.is_none() {
   name = Some(a.clone());
  } else {
   return Err(io::Error::new(
    io::ErrorKind::InvalidInput,
    "usage: cli [--tap] <name>",
   ));
  }
 }
 let name = name.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "usage: cli [--tap] <name>"))?;

 let mut st = if tap {
  stack::Stack::OpenTap(&name)?
 } else {
  stack::Stack::Open(&name)?
 };
 st.Run()?;

 Ok(())
}

//! One D-Bus method call, by hand (deadline-thread-priority D4): a Unix socket, `AUTH EXTERNAL`, `Hello`, the call with its
//! arguments marshalled here, the reply or the error read back. Synchronous, bounded by a socket timeout, on the thread that
//! asks. No libdbus (its threading rules for one call), no zbus (an async runtime for one call).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

/// How long the bus may take to answer one step.
const TIMEOUT: Duration = Duration::from_millis(500);

/// A marshalled argument.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    /// `t`
    U64(u64),
    /// `u`
    U32(u32),
    /// `i`
    I32(i32),
    /// `s`
    Str(String),
}

impl Arg {
    fn code(&self) -> char {
        match self {
            Arg::U64(_) => 't',
            Arg::U32(_) => 'u',
            Arg::I32(_) => 'i',
            Arg::Str(_) => 's',
        }
    }
}

/// A value read from a reply's body (the first one).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    I32(i32),
    I64(i64),
    U32(u32),
    U64(u64),
    None,
}

fn pad(buf: &mut Vec<u8>, to: usize) {
    while !buf.len().is_multiple_of(to) {
        buf.push(0);
    }
}

fn put_str(buf: &mut Vec<u8>, s: &str) {
    pad(buf, 4);
    buf.extend_from_slice(&(s.len() as u32).to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
    buf.push(0);
}

fn put_sig(buf: &mut Vec<u8>, s: &str) {
    buf.push(s.len() as u8);
    buf.extend_from_slice(s.as_bytes());
    buf.push(0);
}

/// A header field `(y v)`: its code, the variant's signature, the value.
fn field(buf: &mut Vec<u8>, code: u8, sig: &str, value: &str) {
    pad(buf, 8);
    buf.push(code);
    put_sig(buf, sig);
    if sig == "g" {
        put_sig(buf, value);
    } else {
        put_str(buf, value);
    }
}

/// The bytes of a method call, little-endian, serial `serial`.
pub fn method_call(serial: u32, dest: &str, path: &str, iface: &str, member: &str, args: &[Arg]) -> Vec<u8> {
    let mut body = Vec::new();
    for a in args {
        match a {
            Arg::U64(v) => {
                pad(&mut body, 8);
                body.extend_from_slice(&v.to_le_bytes());
            }
            Arg::U32(v) => {
                pad(&mut body, 4);
                body.extend_from_slice(&v.to_le_bytes());
            }
            Arg::I32(v) => {
                pad(&mut body, 4);
                body.extend_from_slice(&v.to_le_bytes());
            }
            Arg::Str(s) => put_str(&mut body, s),
        }
    }
    let sig: String = args.iter().map(Arg::code).collect();
    let mut fields = Vec::new();
    // the array's offsets count from the message's start: the 16 fixed bytes come first
    let mut msg = vec![b'l', 1, 0, 1];
    msg.extend_from_slice(&(body.len() as u32).to_le_bytes());
    msg.extend_from_slice(&serial.to_le_bytes());
    let fields_at = msg.len() + 4;
    fields.resize(fields_at, 0);
    field(&mut fields, 1, "o", path);
    if !iface.is_empty() {
        field(&mut fields, 2, "s", iface);
    }
    field(&mut fields, 3, "s", member);
    field(&mut fields, 6, "s", dest);
    if !sig.is_empty() {
        field(&mut fields, 8, "g", &sig);
    }
    let fields = &fields[fields_at..];
    msg.extend_from_slice(&(fields.len() as u32).to_le_bytes());
    msg.extend_from_slice(fields);
    pad(&mut msg, 8);
    msg.extend_from_slice(&body);
    msg
}

/// A reply: method return (2) or error (3), the serial it answers, its error name, its body.
#[derive(Debug)]
pub struct Reply {
    pub kind: u8,
    pub reply_to: u32,
    pub error: Option<String>,
    pub body: Vec<u8>,
    pub signature: String,
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// One message off the socket.
fn read_message(sock: &mut UnixStream) -> std::io::Result<Reply> {
    let mut fixed = [0u8; 16];
    sock.read_exact(&mut fixed)?;
    if fixed[0] != b'l' {
        return Err(std::io::Error::other("a big-endian message"));
    }
    let body_len = u32_at(&fixed, 4) as usize;
    let fields_len = u32_at(&fixed, 12) as usize;
    let fields_padded = (fields_len + 7) & !7;
    let mut rest = vec![0u8; fields_padded + body_len];
    sock.read_exact(&mut rest)?;
    let (fields, body) = rest.split_at(fields_padded);
    let mut reply = Reply { kind: fixed[1], reply_to: 0, error: None, body: body.to_vec(), signature: String::new() };
    // the fields, offsets from the message's start (16 bytes before them)
    let mut at = 0usize;
    while at < fields_len {
        let code = fields[at];
        let siglen = fields[at + 1] as usize;
        let sig = &fields[at + 2..at + 2 + siglen];
        at += 2 + siglen + 1;
        match sig {
            b"u" => {
                at = (16 + at).next_multiple_of(4) - 16;
                if code == 5 {
                    reply.reply_to = u32_at(fields, at);
                }
                at += 4;
            }
            b"s" | b"o" => {
                at = (16 + at).next_multiple_of(4) - 16;
                let len = u32_at(fields, at) as usize;
                let s = String::from_utf8_lossy(&fields[at + 4..at + 4 + len]).into_owned();
                if code == 4 {
                    reply.error = Some(s);
                }
                at += 4 + len + 1;
            }
            b"g" => {
                let len = fields[at] as usize;
                if code == 8 {
                    reply.signature = String::from_utf8_lossy(&fields[at + 1..at + 1 + len]).into_owned();
                }
                at += 1 + len + 1;
            }
            _ => return Err(std::io::Error::other(format!("a header field of signature {sig:?}"))),
        }
        // the next field starts on 8
        at = (16 + at).next_multiple_of(8) - 16;
    }
    Ok(reply)
}

/// Where a bus listens: `unix:path=…` or `unix:abstract=…`.
fn connect(address: &str) -> std::io::Result<UnixStream> {
    for part in address.split(';') {
        let Some(rest) = part.strip_prefix("unix:") else { continue };
        for kv in rest.split(',') {
            if let Some(p) = kv.strip_prefix("path=") {
                return UnixStream::connect(p);
            }
            if let Some(name) = kv.strip_prefix("abstract=") {
                use std::os::linux::net::SocketAddrExt;
                let addr = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes())?;
                return UnixStream::connect_addr(&addr);
            }
        }
    }
    Err(std::io::Error::other(format!("no unix address in {address}")))
}

/// The system bus, or the session bus.
pub fn address(system: bool) -> String {
    if system {
        std::env::var("DBUS_SYSTEM_BUS_ADDRESS").unwrap_or_else(|_| "unix:path=/run/dbus/system_bus_socket".into())
    } else {
        std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default()
    }
}

/// A connection after `AUTH EXTERNAL` and `Hello`.
pub struct Bus {
    sock: UnixStream,
    serial: u32,
}

impl Bus {
    pub fn open(address: &str) -> std::io::Result<Bus> {
        let mut sock = connect(address)?;
        sock.set_read_timeout(Some(TIMEOUT))?;
        sock.set_write_timeout(Some(TIMEOUT))?;
        // SAFETY: a plain system call
        let uid = unsafe { libc::geteuid() };
        let hex: String = uid.to_string().bytes().map(|b| format!("{b:02x}")).collect();
        sock.write_all(format!("\0AUTH EXTERNAL {hex}\r\n").as_bytes())?;
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        while !line.ends_with(b"\r\n") {
            sock.read_exact(&mut byte)?;
            line.push(byte[0]);
            if line.len() > 256 {
                return Err(std::io::Error::other("the bus's answer to AUTH is too long"));
            }
        }
        if !line.starts_with(b"OK ") {
            return Err(std::io::Error::other(format!("the bus refused AUTH: {}", String::from_utf8_lossy(&line).trim())));
        }
        sock.write_all(b"BEGIN\r\n")?;
        let mut bus = Bus { sock, serial: 0 };
        bus.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello", &[])?;
        Ok(bus)
    }

    /// Call and wait for the reply to it (signals and other replies are skipped).
    pub fn call(&mut self, dest: &str, path: &str, iface: &str, member: &str, args: &[Arg]) -> std::io::Result<Reply> {
        self.serial += 1;
        let serial = self.serial;
        self.sock.write_all(&method_call(serial, dest, path, iface, member, args))?;
        loop {
            let r = read_message(&mut self.sock)?;
            if (r.kind == 2 || r.kind == 3) && r.reply_to == serial {
                return Ok(r);
            }
        }
    }

    /// A property, through `org.freedesktop.DBus.Properties.Get`.
    pub fn property(&mut self, dest: &str, path: &str, iface: &str, name: &str) -> std::io::Result<Value> {
        let r = self.call(
            dest,
            path,
            "org.freedesktop.DBus.Properties",
            "Get",
            &[Arg::Str(iface.into()), Arg::Str(name.into())],
        )?;
        if let Some(e) = r.error {
            return Err(std::io::Error::other(e));
        }
        Ok(variant(&r.body))
    }
}

/// The value of a `v` body: its signature, then the value at its alignment.
pub fn variant(body: &[u8]) -> Value {
    if body.len() < 3 {
        return Value::None;
    }
    let len = body[0] as usize;
    let sig = &body[1..1 + len];
    let at = 1 + len + 1;
    let read = |align: usize, n: usize| -> Option<&[u8]> {
        let at = at.next_multiple_of(align);
        body.get(at..at + n)
    };
    match sig {
        b"i" => read(4, 4).map_or(Value::None, |b| Value::I32(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))),
        b"u" => read(4, 4).map_or(Value::None, |b| Value::U32(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))),
        b"x" => read(8, 8).map_or(Value::None, |b| Value::I64(i64::from_le_bytes(b.try_into().unwrap()))),
        b"t" => read(8, 8).map_or(Value::None, |b| Value::U64(u64::from_le_bytes(b.try_into().unwrap()))),
        _ => Value::None,
    }
}

impl Value {
    pub fn as_i64(&self) -> Option<i64> {
        match *self {
            Value::I32(v) => Some(v as i64),
            Value::I64(v) => Some(v),
            Value::U32(v) => Some(v as i64),
            Value::U64(v) => i64::try_from(v).ok(),
            Value::None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test t4175 (deadline-thread-priority D4): rtkit's `MakeThreadRealtime(t 0x1234, u 10)` marshals to the bytes the
    /// D-Bus specification gives, written out field by field here (not by the encoder); a property reply's variant reads
    /// back; a reply with header fields of every kind the bus sends parses to its serial and error name.
    #[test]
    fn t4175_the_call_marshals_to_the_specs_bytes() {
        let got = method_call(
            3,
            "org.freedesktop.RealtimeKit1",
            "/org/freedesktop/RealtimeKit1",
            "org.freedesktop.RealtimeKit1",
            "MakeThreadRealtime",
            &[Arg::U64(0x1234), Arg::U32(10)],
        );
        let mut want: Vec<u8> = vec![b'l', 1, 0, 1];
        want.extend_from_slice(&12u32.to_le_bytes()); // body: t (8) + u (4)
        want.extend_from_slice(&3u32.to_le_bytes()); // serial
        let mut f: Vec<u8> = Vec::new();
        let s = |f: &mut Vec<u8>, v: &str| {
            while !(16 + f.len()).is_multiple_of(4) {
                f.push(0)
            }
            f.extend_from_slice(&(v.len() as u32).to_le_bytes());
            f.extend_from_slice(v.as_bytes());
            f.push(0);
        };
        let align8 = |f: &mut Vec<u8>| {
            while !(16 + f.len()).is_multiple_of(8) {
                f.push(0)
            }
        };
        // PATH (1, o)
        f.extend_from_slice(&[1, 1, b'o', 0]);
        s(&mut f, "/org/freedesktop/RealtimeKit1");
        align8(&mut f);
        // INTERFACE (2, s)
        f.extend_from_slice(&[2, 1, b's', 0]);
        s(&mut f, "org.freedesktop.RealtimeKit1");
        align8(&mut f);
        // MEMBER (3, s)
        f.extend_from_slice(&[3, 1, b's', 0]);
        s(&mut f, "MakeThreadRealtime");
        align8(&mut f);
        // DESTINATION (6, s)
        f.extend_from_slice(&[6, 1, b's', 0]);
        s(&mut f, "org.freedesktop.RealtimeKit1");
        align8(&mut f);
        // SIGNATURE (8, g): "tu"
        f.extend_from_slice(&[8, 1, b'g', 0, 2, b't', b'u', 0]);
        want.extend_from_slice(&(f.len() as u32).to_le_bytes());
        want.extend_from_slice(&f);
        while !want.len().is_multiple_of(8) {
            want.push(0);
        }
        want.extend_from_slice(&0x1234u64.to_le_bytes());
        want.extend_from_slice(&10u32.to_le_bytes());
        assert_eq!(got, want);

        // a property's variant: "x" 200000, "i" -15
        let mut v = vec![1, b'x', 0, 0, 0, 0, 0, 0];
        v.extend_from_slice(&200_000i64.to_le_bytes());
        assert_eq!(variant(&v), Value::I64(200_000));
        let mut v = vec![1, b'i', 0, 0];
        v.extend_from_slice(&(-15i32).to_le_bytes());
        assert_eq!(variant(&v).as_i64(), Some(-15));

        // an error reply: REPLY_SERIAL (5, u) 3, ERROR_NAME (4, s), SIGNATURE (8, g) "s"
        let mut f: Vec<u8> = Vec::new();
        f.extend_from_slice(&[5, 1, b'u', 0]);
        f.extend_from_slice(&3u32.to_le_bytes());
        f.extend_from_slice(&[4, 1, b's', 0]);
        s(&mut f, "org.freedesktop.DBus.Error.AccessDenied");
        align8(&mut f);
        f.extend_from_slice(&[8, 1, b'g', 0, 1, b's', 0]);
        let body = {
            let mut b = Vec::new();
            put_str(&mut b, "no");
            b
        };
        let mut m = vec![b'l', 3, 1, 1];
        m.extend_from_slice(&(body.len() as u32).to_le_bytes());
        m.extend_from_slice(&9u32.to_le_bytes());
        m.extend_from_slice(&(f.len() as u32).to_le_bytes());
        m.extend_from_slice(&f);
        while !m.len().is_multiple_of(8) {
            m.push(0);
        }
        m.extend_from_slice(&body);
        let (mut a, mut b) = UnixStream::pair().unwrap();
        a.write_all(&m).unwrap();
        let r = read_message(&mut b).unwrap();
        assert_eq!((r.kind, r.reply_to), (3, 3));
        assert_eq!(r.error.as_deref(), Some("org.freedesktop.DBus.Error.AccessDenied"));
        assert_eq!(r.signature, "s");
    }
}

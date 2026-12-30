//! Bounded RFC 6455 subset shared by CDP and the test backend.
use super::*;
use sha1::{Digest, Sha1};
use std::{
    io::{BufReader, Read, Write},
    net::TcpStream, fs::File,
};
const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub fn base64(data: &[u8]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let mut word = [0u8; 4];
        word[1..=chunk.len()].copy_from_slice(chunk);
        for i in 0..4 {
            out.push(
                if i > chunk.len() {
                    '='
                } else {
                    ALPHABET[((u32::from_be_bytes(word) >> (18 - i * 6)) & 63) as usize]
                        as char
                },
            );
        }
    }
    out
}
pub fn decode(s: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut bits = 0;
    let mut word = 0u32;
    for b in s.trim_end_matches('=').bytes() {
        let n = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(bad("base64")),
        };
        word = (word << 6) | n as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((word >> bits) as u8)
        }
    }
    if bits >= 6 || word & ((1 << bits) - 1) != 0 {
        return Err(bad("base64 tail"));
    }
    Ok(out)
}
fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes)
}
pub fn accept(key: &str) -> String {
    base64(&Sha1::digest(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11")))
}
pub fn connect(port: u16, path: &str, grpc: bool) -> Result<BufReader<TcpStream>> {
    if !(48100..=48199).contains(&port) || !path.starts_with('/')
        || path.contains(['\r', '\n'])
    {
        return Err(bad("invalid endpoint"));
    }
    let mut socket = TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))?;
    socket.set_read_timeout(Some(Duration::from_secs(4)))?;
    socket.set_write_timeout(Some(Duration::from_secs(4)))?;
    socket.set_nodelay(true)?;
    let key = base64(&random::<16>()?);
    let protocol = if grpc { "Sec-WebSocket-Protocol: grpc-websockets\r\n" } else { "" };
    write!(
        socket,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\n{protocol}Sec-WebSocket-Key: {key}\r\n\r\n"
    )?;
    let mut r = BufReader::new(socket);
    let (line, h) = head(&mut r)?;
    if !line.starts_with("HTTP/1.1 101 ")
        || h.get("sec-websocket-accept") != Some(&accept(&key))
        || grpc
            && h.get("sec-websocket-protocol").map(String::as_str)
                != Some("grpc-websockets")
    {
        return Err(bad("upgrade"));
    }
    Ok(r)
}
pub fn send(s: &mut impl Write, client: bool, op: u8, data: &[u8]) -> Result<()> {
    let mask = if client { 128 } else { 0 };
    let mut buf = vec![128 | op];
    match data.len() {
        n @ 0..=125 => buf.push(mask | n as u8),
        n @ 126..=65535 => {
            buf.push(mask | 126);
            buf.extend((n as u16).to_be_bytes())
        }
        n => {
            buf.push(mask | 127);
            buf.extend((n as u64).to_be_bytes())
        }
    }
    if client {
        let key = random::<4>()?;
        buf.extend(key);
        buf.extend(data.iter().enumerate().map(|(i, b)| b ^ key[i % 4]))
    } else {
        buf.extend(data)
    }
    s.write_all(&buf)
}
pub fn receive(
    r: &mut impl Read,
    client: bool,
    mut control: impl FnMut(u8, &[u8]) -> Result<()>,
) -> Result<(u8, Vec<u8>)> {
    let mut payload = vec![];
    let mut kind = 0;
    loop {
        let mut h = [0; 2];
        r.read_exact(&mut h)?;
        let op = h[0] & 15;
        let fin = h[0] & 128 != 0;
        if (h[1] & 128 != 0) == client || h[0] & 112 != 0 {
            return Err(bad("mask or reserved bits"));
        }
        let n = match h[1] & 127 {
            126 => {
                let mut n = [0; 2];
                r.read_exact(&mut n)?;
                u16::from_be_bytes(n) as u64
            }
            127 => {
                let mut n = [0; 8];
                r.read_exact(&mut n)?;
                u64::from_be_bytes(n)
            }
            n => n as u64,
        };
        if n > 32 * 1024 * 1024 - payload.len() as u64 || op >= 8 && (!fin || n > 125) {
            return Err(bad("frame length"));
        }
        let mut key = [0; 4];
        if !client {
            r.read_exact(&mut key)?
        }
        let mut data = vec![0; n as usize];
        r.read_exact(&mut data)?;
        for (i, b) in data.iter_mut().enumerate() {
            *b ^= key[i % 4];
        }
        match op {
            8 => return Ok((8, data)),
            9 => {
                control(10, &data)?;
                continue;
            }
            10 => continue,
            1 | 2 if kind == 0 => kind = op,
            0 if kind != 0 => {}
            _ => return Err(bad("invalid continuation")),
        }
        payload.extend(data);
        if fin {
            return Ok((kind, payload));
        }
    }
}
#[test]
fn rfc_sample() {
    for (client, bytes) in [(true, &[130,128,1,2,3,4][..]), (false, &[130,0][..])] {
        assert!(receive(&mut &bytes[..], client, |_, _| Ok(())).is_err());
    }
    assert_eq!(accept("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    for n in [0, 1, 2, 3, 125, 126, 65536] {
        let data = vec![0xf1; n];
        assert_eq!(decode(& base64(& data)).unwrap(), data);
        let mut msg = vec![];
        send(&mut msg, true, 2, &data).unwrap();
        assert_eq!(
            receive(& mut msg.as_slice(), false,| _, _ | Ok(())).unwrap(), (2, data)
        );
    }
}

// Minimal ZIP32 fixtures with independently mutable metadata and payload.
use miniz_oxide::deflate::compress_to_vec;
use nodekeep_tools::crc32;

#[derive(Clone)]
pub struct Item {
    pub name: String,
    pub bytes: Vec<u8>,
    pub size: u32,
    pub crc: u32,
    pub method: u16,
    pub flags: u16,
    pub mode: u16,
}

pub fn item(name: &str, data: &[u8]) -> Item {
    let dir = name.ends_with('/');
    let method = if dir || name.ends_with(".html") { 0 } else { 8 };
    Item {
        name: name.to_owned(),
        bytes: if method == 8 { compress_to_vec(data,6) } else { data.to_vec() },
        size: data.len() as u32,
        crc: crc32(data),
        method,
        flags: 0x800,
        mode: if dir { 0o040755 } else { 0o100644 },
    }
}

pub fn archive(items: &[Item]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for e in items {
        let offset = out.len() as u32;
        out.extend(0x04034b50u32.to_le_bytes());
        central.extend(0x02014b50u32.to_le_bytes());
        central.extend(0x031eu16.to_le_bytes());
        for buf in [&mut out,&mut central] {
            for w in [20,e.flags,e.method,0,0] { buf.extend(w.to_le_bytes()); }
            for d in [e.crc,e.bytes.len() as u32,e.size] { buf.extend(d.to_le_bytes()); }
            buf.extend((e.name.len() as u16).to_le_bytes());
            buf.extend([0;2]);
        }
        central.extend([0;6]);
        central.extend(((e.mode as u32) << 16).to_le_bytes());
        central.extend(offset.to_le_bytes());
        central.extend(e.name.as_bytes());
        out.extend(e.name.as_bytes());
        out.extend(&e.bytes);
    }
    let start = out.len() as u32;
    out.extend(&central);
    out.extend(0x06054b50u32.to_le_bytes());
    out.extend([0;4]);
    out.extend((items.len() as u16).to_le_bytes().repeat(2));
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0;2]);
    out
}

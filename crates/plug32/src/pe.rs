//! Puts a 32-bit Windows DLL in memory: its parts, its addresses, and the functions it asks for.

use crate::win;

pub struct Image {
    pub base: u32,
    pub entry: u32,
    pub exports: Vec<(String, u32)>,
    pub resources: u32,
}

pub fn u16_at(a: u32) -> u16 {
    unsafe { (a as *const u16).read_unaligned() }
}
pub fn u32_at(a: u32) -> u32 {
    unsafe { (a as *const u32).read_unaligned() }
}
pub fn put(a: u32, v: u32) {
    unsafe { (a as *mut u32).write_unaligned(v) }
}
pub fn text(a: u32) -> String {
    let mut out = vec![];
    let mut p = a as *const u8;
    unsafe {
        while a != 0 && *p != 0 {
            out.push(*p);
            p = p.add(1);
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn load(b: &[u8]) -> Result<Image, String> {
    let bad = || "that isn't a 32-bit Windows plugin".to_string();
    let r16 = |at: usize| b.get(at..at + 2).map(|x| u16::from_le_bytes([x[0], x[1]])).ok_or_else(bad);
    let r32 = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])).ok_or_else(bad);
    let pe = r32(0x3c)? as usize;
    if !b.starts_with(b"MZ") || r32(pe)? != 0x4550 || r16(pe + 4)? != 0x14c || r16(pe + 24)? != 0x10b {
        return Err(bad());
    }
    let (parts, head) = (r16(pe + 6)? as usize, pe + 24);
    let (entry, wanted, size, headers) = (r32(head + 16)?, r32(head + 28)?, r32(head + 56)?, r32(head + 60)? as usize);
    let size = (size + 0xfff) & !0xfff;
    let flags = libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC;
    let mut at =
        unsafe { libc::mmap(wanted as *mut _, size as usize, flags, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_FIXED_NOREPLACE, -1, 0) };
    if at == libc::MAP_FAILED {
        at = unsafe { libc::mmap(std::ptr::null_mut(), size as usize, flags, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) };
    }
    if at == libc::MAP_FAILED {
        return Err("there is no memory for it".into());
    }
    let base = at as u32;
    let mem = unsafe { std::slice::from_raw_parts_mut(at as *mut u8, size as usize) };
    let first = headers.min(b.len()).min(mem.len());
    mem[..first].copy_from_slice(&b[..first]);
    let table = head + r16(pe + 20)? as usize;
    for i in 0..parts {
        let s = table + i * 40;
        let (va, raw, from) = (r32(s + 12)? as usize, r32(s + 16)? as usize, r32(s + 20)? as usize);
        let n = raw.min(b.len().saturating_sub(from));
        mem.get_mut(va..va + n).ok_or_else(bad)?.copy_from_slice(&b[from..from + n]);
    }
    let dir = |i: usize| -> Result<(u32, u32), String> { Ok((r32(head + 96 + i * 8)?, r32(head + 100 + i * 8)?)) };
    let inside = |rva: u32, n: u32| if rva.checked_add(n).is_some_and(|e| e <= size) { Ok(base + rva) } else { Err(bad()) };
    // Addresses that were written for another place.
    let moved = base.wrapping_sub(wanted);
    let (relocs, long) = dir(5)?;
    if moved != 0 {
        if long == 0 {
            return Err("it only works at an address that is taken".into());
        }
        let mut p = inside(relocs, long)?;
        let end = p + long;
        while p + 8 <= end && u32_at(p + 4) >= 8 {
            let (page, n) = (u32_at(p), u32_at(p + 4));
            for k in 0..(n - 8) / 2 {
                let e = u16_at(p + 8 + k * 2);
                if e >> 12 == 3 {
                    let a = inside(page + u32::from(e & 0xfff), 4)?;
                    put(a, u32_at(a).wrapping_add(moved));
                }
            }
            p += n;
        }
    }
    let (imports, long) = dir(1)?;
    if long > 0 {
        let mut p = inside(imports, 20)?;
        while u32_at(p + 12) != 0 {
            let dll = text(inside(u32_at(p + 12), 1)?);
            let to = inside(u32_at(p + 16), 4)?;
            let from = if u32_at(p) != 0 { inside(u32_at(p), 4)? } else { to };
            let mut k = 0;
            while u32_at(from + k) != 0 {
                let e = u32_at(from + k);
                let name = if e >> 31 == 1 { format!("#{}", e & 0xffff) } else { text(inside(e + 2, 1)?) };
                put(to + k, win::door(&dll, &name));
                k += 4;
            }
            p += 20;
        }
    }
    let mut exports = vec![];
    let (table, long) = dir(0)?;
    if long > 0 {
        let e = inside(table, 40)?;
        let (names, funcs, ords) = (u32_at(e + 32), u32_at(e + 28), u32_at(e + 36));
        for i in 0..u32_at(e + 24).min(4096) {
            let ord = u32::from(u16_at(inside(ords + i * 2, 2)?));
            exports.push((text(inside(u32_at(inside(names + i * 4, 4)?), 1)?), inside(u32_at(inside(funcs + ord * 4, 4)?), 1)?));
        }
    }
    if dir(9)?.1 > 0 && u32_at(inside(dir(9)?.0, 24)? + 4) > u32_at(inside(dir(9)?.0, 24)?) {
        return Err("it keeps something for each thread, which isn't done yet".into());
    }
    let resources = if dir(2)?.1 > 0 { inside(dir(2)?.0, 16)? } else { 0 };
    Ok(Image { base, entry: inside(entry, 1)?, exports, resources })
}

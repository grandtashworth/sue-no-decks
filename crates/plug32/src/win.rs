//! The part of Windows that the plugins really use. Nothing here touches the computer: the only file
//! there is is the plugin's own, the registry is empty, and there are no windows and no fonts.

use crate::pe::{Image, put, text, u16_at, u32_at};
use std::collections::HashMap;
use std::ptr::{addr_of_mut, null_mut};

/// The arguments of a call, as they lie on the stack.
#[derive(Clone, Copy)]
struct A(*const u32, u32);
impl A {
    fn n(self, i: usize) -> u32 {
        unsafe { *self.0.add(i) }
    }
}
type Work = fn(A) -> u32;
struct Door {
    name: String,
    work: Work,
}

struct World {
    file: String,
    bytes: Vec<u8>,
    image: Option<Image>,
    doors: Vec<Door>,
    known: HashMap<String, u32>,
    code: u32,
    code_end: u32,
    slots: Vec<u32>,
    open: HashMap<u32, usize>,
    names: HashMap<String, u32>,
    last: u32,
    next: u32,
    folder: Vec<u8>,
    trace: bool,
    dice: u32,
    packed: bool,
    timers: Vec<(u32, u32)>,
    stream: [u32; 14],
}
static mut WORLD: Option<World> = None;

fn w() -> &'static mut World {
    // One thread, and nothing keeps a part of it over a call.
    unsafe { (*addr_of_mut!(WORLD)).as_mut().expect("begun") }
}

pub fn fail(why: &str) -> ! {
    println!("fail\t{why}");
    unsafe { libc::_exit(1) }
}

/// Every timer rings once. These plugins finish their settings in one, not when a dial is turned.
pub fn ring() {
    for (id, work) in w().timers.clone() {
        let work: extern "stdcall" fn(u32, u32, u32, u32) = unsafe { std::mem::transmute(work) };
        work(0, 0x113, id, (nanos() / 1_000_000) as u32);
    }
}

pub fn folder() -> u32 {
    w().folder.as_ptr() as u32
}

pub fn set_image(i: Image) {
    // Hundreds are the rule. A handful is what an unpacker needs for itself.
    w().packed = w().doors.len() < 100;
    w().image = Some(i);
}

extern "C" fn crashed(sig: i32, info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    // 20 bytes before the registers, and the place in the code is the 15th of them.
    let at = u32_at(ctx as u32 + 20 + 14 * 4);
    let to = unsafe { (*info).si_addr() } as u32;
    fail(&format!("it crashed ({sig}) at {at:08x}, reaching for {to:08x}"));
}

pub fn begin(file: &str, bytes: &[u8]) {
    let name = file.rsplit('/').next().unwrap_or("plugin.dll");
    // A name with letters that old Windows didn't have would only confuse it.
    let name: String = name.chars().map(|c| if c.is_ascii() { c } else { '_' }).collect();
    unsafe {
        let flags = libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC;
        let code = libc::mmap(null_mut(), 1 << 16, flags, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0);
        if code == libc::MAP_FAILED {
            fail("there is no memory for it");
        }
        WORLD = Some(World {
            file: format!("C:\\plugins\\{name}"),
            bytes: bytes.to_vec(),
            image: None,
            doors: vec![],
            known: HashMap::new(),
            code: code as u32,
            code_end: code as u32 + (1 << 16),
            slots: vec![],
            open: HashMap::new(),
            names: HashMap::new(),
            last: 0,
            next: 0x100,
            folder: b"C:\\plugins\0".to_vec(),
            dice: 1,
            packed: false,
            timers: vec![],
            trace: std::env::var_os("TRACE").is_some(),
            stream: [0; 14],
        });
        let mut act: libc::sigaction = std::mem::zeroed();
        act.sa_sigaction = crashed as *const () as usize;
        act.sa_flags = libc::SA_SIGINFO;
        for s in [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE] {
            libc::sigaction(s, &act, null_mut());
        }
    }
    thread();
}

/// What Windows keeps for a thread, found through FS. Linux uses GS here, so the two don't meet.
fn thread() {
    #[repr(C)]
    struct Desc {
        entry: u32,
        base: u32,
        limit: u32,
        flags: u32,
    }
    let block = alloc(8192, true);
    let here = &block as *const u32 as u32;
    put(block, u32::MAX);
    put(block + 4, here + 65_536);
    put(block + 8, here - (4 << 20));
    put(block + 0x18, block);
    put(block + 0x20, 8);
    put(block + 0x24, 8);
    put(block + 0x2c, alloc(4096, true));
    put(block + 0x30, block + 4096);
    // 32 bits, counted in pages, usable
    let mut d = Desc { entry: u32::MAX, base: block, limit: 0xfffff, flags: 1 | 1 << 4 | 1 << 6 };
    unsafe {
        if libc::syscall(libc::SYS_set_thread_area, &mut d as *mut Desc) != 0 {
            fail("this computer doesn't let 32-bit programs run as they need");
        }
        std::arch::asm!("mov fs, {0:x}", in(reg) d.entry << 3 | 3);
    }
}

/// From here on the program can only calculate, and read and write what is open already.
pub fn shut_in() {
    use libc::*;
    let allowed = [
        SYS_read,
        SYS_write,
        SYS_readv,
        SYS_writev,
        SYS_brk,
        SYS_mmap2,
        SYS_munmap,
        SYS_mprotect,
        SYS_mremap,
        SYS_madvise,
        SYS_futex,
        422,
        SYS_exit,
        SYS_exit_group,
        SYS_clock_gettime,
        403,
        SYS_gettimeofday,
        SYS_time,
        SYS_sigreturn,
        SYS_rt_sigreturn,
        SYS_rt_sigprocmask,
        SYS_sched_yield,
    ];
    let op = |code: u32, jt, jf, k| sock_filter { code: code as u16, jt, jf, k };
    let n = allowed.len() as u8;
    // The kind of call first: 32 bits, and nothing else.
    let mut f =
        vec![op(BPF_LD | BPF_W | BPF_ABS, 0, 0, 4), op(BPF_JMP | BPF_JEQ | BPF_K, 0, n + 1, 0x4000_0003), op(BPF_LD | BPF_W | BPF_ABS, 0, 0, 0)];
    f.extend(allowed.iter().enumerate().map(|(i, s)| op(BPF_JMP | BPF_JEQ | BPF_K, n - i as u8, 0, *s as u32)));
    f.push(op(BPF_RET | BPF_K, 0, 0, SECCOMP_RET_KILL_PROCESS));
    f.push(op(BPF_RET | BPF_K, 0, 0, SECCOMP_RET_ALLOW));
    let p = sock_fprog { len: f.len() as u16, filter: f.as_mut_ptr() };
    unsafe {
        if prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 || prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &p as *const sock_fprog) != 0 {
            fail("it can't be shut in on this computer, so it wasn't opened");
        }
    }
}

extern "C" fn enter(args: *const u32, id: u32) -> u32 {
    let d = &w().doors[id as usize];
    let (work, trace) = (d.work, w().trace);
    let a = A(args, id);
    if trace {
        eprintln!("{} {:x} {:x} {:x} from {:x}", d.name, a.n(0), a.n(1), a.n(2), unsafe { *args.sub(1) });
    }
    let r = work(a);
    if trace {
        eprintln!("  = {r:x}");
    }
    r
}

/// A little machine code that the plugin can call: it puts the stack in order, calls us, and takes `n` arguments away.
fn build(name: &str, n: u16, work: Work) -> u32 {
    let id = w().doors.len() as u32;
    let mut c = vec![0x55, 0x89, 0xe5, 0x8d, 0x45, 0x08, 0x83, 0xe4, 0xf0, 0x83, 0xec, 0x08, 0x68];
    c.extend(id.to_le_bytes());
    c.extend([0x50, 0xb8]);
    c.extend((enter as *const () as u32).to_le_bytes());
    c.extend([0xff, 0xd0, 0xc9, 0xc2]);
    c.extend((n * 4).to_le_bytes());
    w().doors.push(Door { name: name.into(), work });
    keep(&c)
}

fn keep(c: &[u8]) -> u32 {
    let g = w();
    let at = g.code;
    if at + c.len() as u32 + 16 > g.code_end {
        fail("it asks for too many functions");
    }
    unsafe { std::ptr::copy_nonoverlapping(c.as_ptr(), at as *mut u8, c.len()) };
    g.code += (c.len() as u32 + 15) & !15;
    at
}

pub fn door(dll: &str, name: &str) -> u32 {
    let full = format!("{}!{name}", dll.to_lowercase().trim_end_matches(".dll"));
    if let Some(d) = w().known.get(&full) {
        return *d;
    }
    let c_library = dll.to_lowercase().starts_with("msvc");
    let special = match name {
        // Not a function but a number: whether the processor divides wrongly
        "_adjust_fdiv" => Some(alloc(4, true)),
        _ if c_library => crate::crt::code(name).map(|c| keep(&c)),
        _ => None,
    };
    if let Some(d) = special {
        w().known.insert(full, d);
        return d;
    }
    let (n, work) = find(name).unwrap_or((0, |a| fail(&format!("it needs {} from Windows, which isn't there yet", w().doors[a.1 as usize].name))));
    let d = build(&full, n, work);
    w().known.insert(full, d);
    d
}

fn alloc(n: u32, zero: bool) -> u32 {
    let Some(all) = n.checked_add(16) else { return 0 };
    let p = unsafe { if zero { libc::calloc(1, all as usize) } else { libc::malloc(all as usize) } } as u32;
    if p == 0 {
        return 0;
    }
    put(p, n);
    p + 16
}
fn free(p: u32) {
    if p != 0 {
        unsafe { libc::free((p - 16) as *mut _) }
    }
}
fn again(p: u32, n: u32, zero: bool) -> u32 {
    if p == 0 {
        return alloc(n, zero);
    }
    let (old, Some(all)) = (u32_at(p - 16), n.checked_add(16)) else { return 0 };
    let q = unsafe { libc::realloc((p - 16) as *mut _, all as usize) } as u32;
    if q == 0 {
        return 0;
    }
    put(q, n);
    if zero && n > old {
        unsafe { std::ptr::write_bytes((q + 16 + old) as *mut u8, 0, (n - old) as usize) };
    }
    q + 16
}

fn put16(a: u32, v: u16) {
    unsafe { (a as *mut u16).write_unaligned(v) }
}
fn put8(a: u32, v: u8) {
    unsafe { *(a as *mut u8) = v }
}
fn u8_at(a: u32) -> u8 {
    unsafe { *(a as *const u8) }
}
fn put_some(a: u32, v: u32) {
    if a != 0 {
        put(a, v);
    }
}
/// A text into a room of `most`. Gives its length.
fn put_text(a: u32, t: &str, most: u32) -> u32 {
    let n = (t.len() as u32).min(most.saturating_sub(1));
    if most > 0 {
        t.bytes().take(n as usize).enumerate().for_each(|(i, b)| put8(a + i as u32, b));
        put8(a + n, 0);
    }
    n
}
fn long(a: u32, wide: bool) -> u32 {
    let mut n = 0;
    while if wide { u16_at(a + n * 2) != 0 } else { u8_at(a + n) != 0 } {
        n += 1;
    }
    n
}
fn wide_text(a: u32) -> String {
    String::from_utf16_lossy(&(0..long(a, true)).map(|i| u16_at(a + i * 2)).collect::<Vec<_>>())
}
fn err(e: u32, r: u32) -> u32 {
    w().last = e;
    r
}
fn handle() -> u32 {
    w().next += 4;
    w().next
}
fn named(t: String) -> u32 {
    if let Some(n) = w().names.get(&t) {
        return *n;
    }
    let n = 0xc000 + w().names.len() as u32;
    w().names.insert(t, n);
    n
}

/// Letters, digits and the rest, as Windows sorts them.
fn kind(c: u16) -> u16 {
    let Some(c) = char::from_u32(u32::from(c)) else { return 0 };
    let is = |b: bool, v: u16| if b { v } else { 0 };
    is(c.is_uppercase(), 1)
        | is(c.is_lowercase(), 2)
        | is(c.is_ascii_digit(), 4)
        | is(c.is_whitespace(), 8)
        | is(c.is_ascii_punctuation(), 16)
        | is(c.is_control(), 32)
        | is(c == ' ' || c == '\t', 64)
        | is(c.is_ascii_hexdigit(), 128)
        | is(c.is_alphabetic(), 256)
}
fn map_case(flags: u32, c: u16) -> u16 {
    let Some(ch) = char::from_u32(u32::from(c)) else { return c };
    let one = |mut i: Box<dyn Iterator<Item = char>>| i.next().map_or(c, |x| if (x as u32) < 65536 { x as u16 } else { c });
    match flags {
        f if f & 0x100 != 0 => one(Box::new(ch.to_lowercase())),
        f if f & 0x200 != 0 => one(Box::new(ch.to_uppercase())),
        _ => c,
    }
}
fn map_text(a: A, wide: bool) -> u32 {
    let (flags, from, to, room) = (a.n(1), a.n(2), a.n(4), a.n(5));
    let n = if a.n(3) as i32 >= 0 { a.n(3) } else { long(from, wide) + 1 };
    if room == 0 {
        return n;
    }
    for i in 0..n.min(room) {
        if wide {
            put16(to + i * 2, map_case(flags, u16_at(from + i * 2)));
        } else {
            put8(to + i, map_case(flags, u8_at(from + i).into()) as u8);
        }
    }
    n.min(room)
}

/// The thing in the DLL with this kind and name: where it lies, and how long it is.
fn resource(name: u32, sort: u32, wide: bool) -> u32 {
    let Some(img) = &w().image else { return 0 };
    if img.resources == 0 {
        return 0;
    }
    let root = img.resources;
    let step = |dir: u32, want: u32, any: bool| -> u32 {
        let n = u32::from(u16_at(dir + 12)) + u32::from(u16_at(dir + 14));
        let text_of = |p| if wide { wide_text(p) } else { text(p) };
        for i in 0..n {
            let (id, to) = (u32_at(dir + 16 + i * 8), u32_at(dir + 20 + i * 8));
            let hit = any
                || if id >> 31 == 0 {
                    want == id
                } else {
                    let p = root + (id & 0x7fff_ffff);
                    let t: Vec<u16> = (0..u32::from(u16_at(p))).map(|k| u16_at(p + 2 + k * 2)).collect();
                    want >> 16 != 0 && String::from_utf16_lossy(&t).eq_ignore_ascii_case(&text_of(want))
                };
            if hit {
                return root + (to & 0x7fff_ffff);
            }
        }
        0
    };
    let mut d = step(root, sort, false);
    for (want, any) in [(name, false), (0, true)] {
        if d != 0 {
            d = step(d, want, any);
        }
    }
    d
}

fn is_own(t: &str) -> bool {
    t.eq_ignore_ascii_case(&w().file)
}
fn full_path(t: &str) -> String {
    if t.as_bytes().get(1) == Some(&b':') || t.starts_with("\\\\") { t.into() } else { format!("C:\\plugins\\{t}") }
}

fn nanos() -> u64 {
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}
fn put64(a: u32, v: u64) {
    put(a, v as u32);
    put(a + 4, (v >> 32) as u32);
}

/// A picture: only its size is ever asked, because nobody sees it.
fn picture(wide: u32, high: u32) -> u32 {
    let p = alloc(16, true);
    put(p, wide);
    put(p + 4, high);
    p
}

/// A stream in memory: the table, the data, its length, where it stands, how many hold it.
fn stream(to: u32) -> u32 {
    if w().stream[0] == 0 {
        let all: [(&str, u16, Work); 14] = [
            ("QueryInterface", 3, |a| {
                put(a.n(2), a.n(0));
                put(a.n(0) + 16, u32_at(a.n(0) + 16) + 1);
                0
            }),
            ("AddRef", 1, |a| {
                put(a.n(0) + 16, u32_at(a.n(0) + 16) + 1);
                u32_at(a.n(0) + 16)
            }),
            ("Release", 1, |a| {
                let n = u32_at(a.n(0) + 16) - 1;
                put(a.n(0) + 16, n);
                if n == 0 {
                    free(u32_at(a.n(0) + 4));
                    free(a.n(0));
                }
                n
            }),
            ("Read", 4, |a| {
                let (s, at) = (a.n(0), u32_at(a.n(0) + 12));
                let n = a.n(2).min(u32_at(s + 8).saturating_sub(at));
                unsafe { std::ptr::copy_nonoverlapping((u32_at(s + 4) + at) as *const u8, a.n(1) as *mut u8, n as usize) };
                put(s + 12, at + n);
                put_some(a.n(3), n);
                0
            }),
            ("Write", 4, |a| {
                let (s, at) = (a.n(0), u32_at(a.n(0) + 12));
                let end = at + a.n(2);
                if end > u32_at(s + 8) {
                    put(s + 4, again(u32_at(s + 4), end, true));
                    put(s + 8, end);
                }
                unsafe { std::ptr::copy_nonoverlapping(a.n(1) as *const u8, (u32_at(s + 4) + at) as *mut u8, a.n(2) as usize) };
                put(s + 12, end);
                put_some(a.n(3), a.n(2));
                0
            }),
            ("Seek", 5, |a| {
                let s = a.n(0);
                let from = [0, u32_at(s + 12), u32_at(s + 8)][a.n(3).min(2) as usize];
                put(s + 12, from.wrapping_add(a.n(1)));
                if a.n(4) != 0 {
                    put64(a.n(4), u32_at(s + 12).into());
                }
                0
            }),
            ("SetSize", 3, |a| {
                put(a.n(0) + 4, again(u32_at(a.n(0) + 4), a.n(1), true));
                put(a.n(0) + 8, a.n(1));
                0
            }),
            ("CopyTo", 6, |_| 0x8000_4001),
            ("Commit", 2, |_| 0),
            ("Revert", 1, |_| 0),
            ("LockRegion", 6, |_| 0x8000_4001),
            ("UnlockRegion", 6, |_| 0x8000_4001),
            ("Stat", 3, |_| 0x8000_4001),
            ("Clone", 2, |_| 0x8000_4001),
        ];
        for (i, (name, n, work)) in all.into_iter().enumerate() {
            w().stream[i] = build(&format!("stream!{name}"), n, work);
        }
    }
    let s = alloc(20, true);
    put(s, w().stream.as_ptr() as u32);
    put(s + 16, 1);
    put(to, s);
    0
}

/// How many arguments a function takes, and what it does. Those with the C way of calling take 0 away.
fn find(name: &str) -> Option<(u16, Work)> {
    Some(match name {
        "callback" => (0, |a| crate::vst::host(a.n(1) as i32, a.n(4) as *mut u8) as u32),
        // Memory
        "HeapCreate" => (3, |_| 0x10000),
        "HeapDestroy" => (1, |_| 1),
        "GetProcessHeap" => (0, |_| 0x10000),
        "HeapSetInformation" => (4, |_| 1),
        "HeapAlloc" | "RtlAllocateHeap" => (3, |a| alloc(a.n(2), a.n(1) & 8 != 0)),
        "HeapReAlloc" | "RtlReAllocateHeap" => (4, |a| if a.n(1) & 16 != 0 { 0 } else { again(a.n(2), a.n(3), a.n(1) & 8 != 0) }),
        "HeapFree" | "RtlFreeHeap" => (3, |a| {
            free(a.n(2));
            1
        }),
        "HeapSize" | "RtlSizeHeap" => (3, |a| u32_at(a.n(2) - 16)),
        "HeapValidate" => (3, |_| 1),
        "LocalAlloc" | "GlobalAlloc" => (2, |a| alloc(a.n(1), a.n(0) & 0x40 != 0)),
        "LocalReAlloc" | "GlobalReAlloc" => (3, |a| if a.n(2) & 0x80 != 0 { a.n(0) } else { again(a.n(0), a.n(1), a.n(2) & 0x40 != 0) }),
        "LocalFree" | "GlobalFree" => (1, |a| {
            free(a.n(0));
            0
        }),
        "GlobalLock" | "LocalLock" | "GlobalHandle" => (1, |a| a.n(0)),
        "GlobalUnlock" | "LocalUnlock" => (1, |_| 1),
        "GlobalSize" | "LocalSize" => (1, |a| u32_at(a.n(0) - 16)),
        "GlobalFlags" => (1, |_| 0),
        "VirtualProtect" => (4, |a| {
            let from = a.n(0) & !0xfff;
            let size = (a.n(0) - from + a.n(1) + 0xfff) & !0xfff;
            put_some(a.n(3), 4);
            unsafe { u32::from(libc::mprotect(from as *mut _, size as usize, libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC) == 0) }
        }),
        "VirtualAlloc" => (4, |a| {
            if a.n(0) != 0 {
                return a.n(0);
            }
            let flags = libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC;
            let p = unsafe { libc::mmap(null_mut(), a.n(1) as usize, flags, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) };
            if p == libc::MAP_FAILED { 0 } else { p as u32 }
        }),
        "VirtualFree" => (3, |_| 1),
        "IsBadReadPtr" | "IsBadWritePtr" => (2, |a| u32::from(a.n(0) < 65_536)),
        "FlushInstructionCache" => (3, |_| 1),
        // The C library
        "malloc" | "??2@YAPAXI@Z" | "??_U@YAPAXI@Z" => (0, |a| alloc(a.n(0), false)),
        "calloc" => (0, |a| a.n(0).checked_mul(a.n(1)).map_or(0, |n| alloc(n, true))),
        "realloc" => (0, |a| again(a.n(0), a.n(1), false)),
        "free" | "??3@YAXPAX@Z" | "??_V@YAXPAX@Z" => (0, |a| {
            free(a.n(0));
            0
        }),
        "memmove" | "memcpy" => (0, |a| {
            unsafe { std::ptr::copy(a.n(1) as *const u8, a.n(0) as *mut u8, a.n(2) as usize) };
            a.n(0)
        }),
        "memset" => (0, |a| {
            unsafe { std::ptr::write_bytes(a.n(0) as *mut u8, a.n(1) as u8, a.n(2) as usize) };
            a.n(0)
        }),
        "strrchr" => (0, |a| {
            let end = a.n(0) + long(a.n(0), false);
            (a.n(0)..=end).rev().find(|p| u8_at(*p) == a.n(1) as u8).unwrap_or(0)
        }),
        "_stricmp" | "_strcmpi" => (0, |a| text(a.n(0)).to_lowercase().cmp(&text(a.n(1)).to_lowercase()) as i32 as u32),
        "sprintf" => (0, |a| put_text(a.n(0), &crate::crt::format(&text(a.n(1)), a.0 as u32 + 8), u32::MAX)),
        "_onexit" | "__dllonexit" => (0, |a| a.n(0)),
        "_initterm" => (0, |a| {
            for p in (a.n(0)..a.n(1)).step_by(4) {
                if u32_at(p) != 0 {
                    let f: extern "C" fn() = unsafe { std::mem::transmute(u32_at(p)) };
                    f();
                }
            }
            0
        }),
        "rand" => (0, |_| {
            w().dice = w().dice.wrapping_mul(214_013).wrapping_add(2_531_011);
            w().dice >> 16 & 0x7fff
        }),
        "srand" => (0, |a| {
            w().dice = a.n(0);
            0
        }),
        // Threads and locks: there is one thread
        "TlsAlloc" => (0, |_| slot()),
        "FlsAlloc" => (1, |_| slot()),
        "TlsFree" | "FlsFree" => (1, |_| 1),
        "TlsGetValue" | "FlsGetValue" => (1, |a| {
            w().last = 0;
            w().slots.get(a.n(0) as usize).copied().unwrap_or(0)
        }),
        "TlsSetValue" | "FlsSetValue" => (2, |a| match w().slots.get_mut(a.n(0) as usize) {
            Some(s) => {
                *s = a.n(1);
                1
            }
            None => 0,
        }),
        "GetCurrentThreadId" | "GetCurrentProcessId" => (0, |_| 8),
        "GetCurrentThread" => (0, |_| u32::MAX - 1),
        "GetCurrentProcess" => (0, |_| u32::MAX),
        "InitializeCriticalSection" | "RtlInitializeCriticalSection" => (1, |_| 1),
        "InitializeCriticalSectionAndSpinCount" => (2, |_| 1),
        "EnterCriticalSection"
        | "LeaveCriticalSection"
        | "DeleteCriticalSection"
        | "RtlEnterCriticalSection"
        | "RtlLeaveCriticalSection"
        | "RtlDeleteCriticalSection" => (1, |_| 0),
        "TryEnterCriticalSection" => (1, |_| 1),
        "InterlockedIncrement" => (1, |a| {
            put(a.n(0), u32_at(a.n(0)).wrapping_add(1));
            u32_at(a.n(0))
        }),
        "InterlockedDecrement" => (1, |a| {
            put(a.n(0), u32_at(a.n(0)).wrapping_sub(1));
            u32_at(a.n(0))
        }),
        "InterlockedExchange" => (2, |a| {
            let old = u32_at(a.n(0));
            put(a.n(0), a.n(1));
            old
        }),
        "InterlockedCompareExchange" => (3, |a| {
            let old = u32_at(a.n(0));
            if old == a.n(2) {
                put(a.n(0), a.n(1));
            }
            old
        }),
        "CreateMutexA" | "CreateMutexW" => (3, |_| handle()),
        "CreateEventA" | "CreateEventW" | "CreateSemaphoreA" => (4, |_| handle()),
        "ReleaseMutex" | "SetEvent" | "ResetEvent" => (1, |_| 1),
        "WaitForSingleObject" => (2, |_| 0),
        "WaitForMultipleObjects" => (4, |_| 0),
        "Sleep" => (1, |_| 0),
        "EncodePointer" | "DecodePointer" | "RtlEncodePointer" | "RtlDecodePointer" => (1, |a| a.n(0)),
        // Itself, and other libraries
        "GetLastError" => (0, |_| w().last),
        "SetLastError" => (1, |a| err(a.n(0), 0)),
        "SetErrorMode" | "SetUnhandledExceptionFilter" | "SetHandleCount" => (1, |a| a.n(0)),
        "IsDebuggerPresent" => (0, |_| 0),
        "GetModuleHandleA" => (1, |a| if a.n(0) == 0 { 0x40_0000 } else { module(&text(a.n(0))) }),
        "GetModuleHandleW" => (1, |a| if a.n(0) == 0 { 0x40_0000 } else { module(&wide_text(a.n(0))) }),
        "LoadLibraryA" => (1, |a| module(&text(a.n(0)))),
        "LoadLibraryW" => (1, |a| module(&wide_text(a.n(0)))),
        "FreeLibrary" | "DisableThreadLibraryCalls" => (1, |_| 1),
        "GetProcAddress" => (2, |a| {
            let name = if a.n(1) >> 16 == 0 { format!("#{}", a.n(1)) } else { text(a.n(1)) };
            // A file that unpacks itself gets its functions this way, and needs a door for each. What
            // a program only asks after, to see how new Windows is, isn't there.
            let asks = ["ActCtx", "Flow", "GetLogicalProcessorInformation", "Theme", "CorExitProcess"];
            let packed = w().packed && !asks.iter().any(|x| name.contains(x));
            let dll = DLLS.get((a.n(0) & 0xffff) as usize).copied().unwrap_or("found");
            if packed || find(&name).is_some() { door(dll, &name) } else { err(127, 0) }
        }),
        "GetModuleFileNameA" => (3, |a| {
            let own = w().image.as_ref().is_none_or(|i| i.base == a.n(0));
            put_text(a.n(1), if a.n(0) != 0 && own { &w().file } else { "C:\\plugins\\desk.exe" }, a.n(2))
        }),
        "GetModuleFileNameW" => (3, |a| {
            let t = if a.n(0) != 0 { w().file.clone() } else { "C:\\plugins\\desk.exe".into() };
            let n = (t.len() as u32).min(a.n(2).saturating_sub(1));
            t.bytes().take(n as usize).enumerate().for_each(|(i, b)| put16(a.n(1) + i as u32 * 2, b.into()));
            put16(a.n(1) + n * 2, 0);
            n
        }),
        "FindResourceA" => (3, |a| resource(a.n(1), a.n(2), false)),
        "FindResourceW" => (3, |a| resource(a.n(1), a.n(2), true)),
        "LoadResource" => (2, |a| match &w().image {
            Some(i) if a.n(1) != 0 => i.base + u32_at(a.n(1)),
            _ => 0,
        }),
        "LockResource" => (1, |a| a.n(0)),
        "FreeResource" => (1, |_| 0),
        "SizeofResource" => (2, |a| if a.n(1) == 0 { 0 } else { u32_at(a.n(1) + 4) }),
        "GetVersion" => (0, |_| 0x23f0_0206),
        "GetVersionExA" => (1, |a| {
            [6, 2, 9200, 2, 0].iter().enumerate().for_each(|(i, v)| put(a.n(0) + 4 + i as u32 * 4, *v));
            1
        }),
        "GetCommandLineA" => (0, |_| c"desk.exe".as_ptr() as u32),
        "GetCommandLineW" => (0, |_| [100u16, 0].as_ptr() as u32),
        "GetEnvironmentStringsW" | "GetEnvironmentStrings" | "GetEnvironmentStringsA" => (0, |_| alloc(8, true)),
        "FreeEnvironmentStringsW" | "FreeEnvironmentStringsA" => (1, |a| {
            free(a.n(0));
            1
        }),
        "GetEnvironmentVariableA" | "GetEnvironmentVariableW" => (3, |_| err(203, 0)),
        "GetStartupInfoA" | "GetStartupInfoW" => (1, |a| {
            unsafe { std::ptr::write_bytes(a.n(0) as *mut u8, 0, 68) };
            put(a.n(0), 68);
            0
        }),
        "GetStdHandle" => (1, |a| 8 + (0u32.wrapping_sub(a.n(0)) - 10) * 4),
        "IsProcessorFeaturePresent" => (1, |a| u32::from(matches!(a.n(0), 3 | 6 | 8 | 10))),
        "GetSystemInfo" => (1, |a| {
            [0, 4096, 65_536, 0x7ffe_ffff, 1, 1, 586, 65_536, 6].iter().enumerate().for_each(|(i, v)| put(a.n(0) + i as u32 * 4, *v));
            0
        }),
        "ExitProcess" => (1, |_| fail("it ended by itself")),
        "TerminateProcess" => (2, |_| fail("it ended by itself")),
        "OutputDebugStringA" | "OutputDebugStringW" => (1, |_| 0),
        // Text
        "GetACP" => (0, |_| 1252),
        "GetOEMCP" => (0, |_| 437),
        "IsValidCodePage" => (1, |a| u32::from(matches!(a.n(0), 437 | 1252))),
        "GetCPInfo" => (2, |a| {
            unsafe { std::ptr::write_bytes(a.n(1) as *mut u8, 0, 20) };
            put(a.n(1), 1);
            put8(a.n(1) + 4, b'?');
            1
        }),
        "GetThreadLocale" | "GetUserDefaultLCID" | "GetSystemDefaultLCID" | "GetUserDefaultLangID" | "GetSystemDefaultLangID" => (0, |_| 0x409),
        "GetLocaleInfoA" => (4, |a| match a.n(1) & 0xffff {
            0x1004 => put_text(a.n(2), "1252", a.n(3)) + 1,
            _ => err(87, 0),
        }),
        "GetStringTypeW" => (4, |a| {
            let n = if a.n(2) as i32 >= 0 { a.n(2) } else { long(a.n(1), true) + 1 };
            (0..n).for_each(|i| put16(a.n(3) + i * 2, if a.n(0) == 1 { kind(u16_at(a.n(1) + i * 2)) } else { 0 }));
            1
        }),
        "GetStringTypeA" => (5, |a| {
            let n = if a.n(3) as i32 >= 0 { a.n(3) } else { long(a.n(2), false) + 1 };
            (0..n).for_each(|i| put16(a.n(4) + i * 2, if a.n(1) == 1 { kind(u8_at(a.n(2) + i).into()) } else { 0 }));
            1
        }),
        "LCMapStringW" => (6, |a| map_text(a, true)),
        "LCMapStringA" => (6, |a| map_text(a, false)),
        "MultiByteToWideChar" => (6, |a| {
            let n = if a.n(3) as i32 >= 0 { a.n(3) } else { long(a.n(2), false) + 1 };
            if a.n(5) == 0 {
                return n;
            }
            let n = n.min(a.n(5));
            (0..n).for_each(|i| put16(a.n(4) + i * 2, u8_at(a.n(2) + i).into()));
            n
        }),
        "WideCharToMultiByte" => (8, |a| {
            let n = if a.n(3) as i32 >= 0 { a.n(3) } else { long(a.n(2), true) + 1 };
            if a.n(5) == 0 {
                return n;
            }
            let n = n.min(a.n(5));
            (0..n).for_each(|i| put8(a.n(4) + i, u8::try_from(u16_at(a.n(2) + i * 2)).unwrap_or(b'?')));
            put_some(a.n(7), 0);
            n
        }),
        "lstrlenA" => (1, |a| if a.n(0) == 0 { 0 } else { long(a.n(0), false) }),
        "lstrlenW" => (1, |a| if a.n(0) == 0 { 0 } else { long(a.n(0), true) }),
        "lstrcpyA" => (2, |a| {
            put_text(a.n(0), &text(a.n(1)), u32::MAX);
            a.n(0)
        }),
        "lstrcmpA" => (2, |a| text(a.n(0)).cmp(&text(a.n(1))) as i32 as u32),
        "lstrcmpiA" => (2, |a| text(a.n(0)).to_lowercase().cmp(&text(a.n(1)).to_lowercase()) as i32 as u32),
        "CompareStringA" => (6, |a| {
            let get = |p: u32, n: u32| (0..if n as i32 >= 0 { n } else { long(p, false) }).map(|i| u8_at(p + i)).collect::<Vec<_>>();
            let (mut x, mut y) = (get(a.n(2), a.n(3)), get(a.n(4), a.n(5)));
            if a.n(1) & 1 != 0 {
                (x, y) = (x.to_ascii_lowercase(), y.to_ascii_lowercase());
            }
            (x.cmp(&y) as i32 + 2) as u32
        }),
        "GlobalAddAtomA" => (1, |a| named(text(a.n(0)))),
        "GlobalFindAtomA" => (1, |_| 0),
        "GlobalDeleteAtom" => (1, |_| 0),
        // Time
        "QueryPerformanceCounter" => (1, |a| {
            put64(a.n(0), nanos() / 100);
            1
        }),
        "QueryPerformanceFrequency" => (1, |a| {
            put64(a.n(0), 10_000_000);
            1
        }),
        "GetTickCount" | "timeGetTime" => (0, |_| (nanos() / 1_000_000) as u32),
        "timeBeginPeriod" | "timeEndPeriod" => (1, |_| 0),
        // It is always the first of January 2010, at noon.
        "GetSystemTimeAsFileTime" => (1, |a| {
            put64(a.n(0), NOON);
            0
        }),
        "SystemTimeToFileTime" | "LocalFileTimeToFileTime" | "FileTimeToLocalFileTime" => (2, |a| {
            put64(a.n(1), NOON);
            1
        }),
        "FileTimeToSystemTime" => (2, |a| noon(a.n(1))),
        "GetLocalTime" | "GetSystemTime" => (1, |a| noon(a.n(0))),
        "GetTimeZoneInformation" => (1, |a| {
            unsafe { std::ptr::write_bytes(a.n(0) as *mut u8, 0, 172) };
            0
        }),
        // Files: there is one, the plugin's own
        "GetCurrentDirectoryA" => (2, |a| put_text(a.n(1), "C:\\plugins", a.n(0))),
        "GetTempPathA" => (2, |a| put_text(a.n(1), "C:\\temp\\", a.n(0))),
        "GetFullPathNameA" => (4, |a| {
            let t = full_path(&text(a.n(0)));
            let n = put_text(a.n(2), &t, a.n(1));
            put_some(a.n(3), a.n(2) + t.rfind('\\').map_or(0, |i| i as u32 + 1));
            n
        }),
        "GetVolumeInformationA" => (8, |a| {
            put_some(a.n(4), 255);
            put_some(a.n(5), 7);
            1
        }),
        "GetDriveTypeA" => (1, |_| 3),
        "GetFileAttributesA" => (1, |a| if is_own(&full_path(&text(a.n(0)))) { 0x20 } else { err(2, u32::MAX) }),
        "FindFirstFileA" => (2, |a| {
            if !is_own(&full_path(&text(a.n(0)))) {
                return err(2, u32::MAX);
            }
            let d = a.n(1);
            unsafe { std::ptr::write_bytes(d as *mut u8, 0, 320) };
            put(d, 0x20);
            (0..3).for_each(|i| put64(d + 4 + i * 8, NOON));
            put(d + 32, w().bytes.len() as u32);
            put_text(d + 44, w().file.rsplit('\\').next().unwrap_or(""), 260);
            handle()
        }),
        "FindNextFileA" => (2, |_| err(18, 0)),
        "FindClose" => (1, |_| 1),
        "CreateFileA" => (7, |a| {
            if !is_own(&full_path(&text(a.n(0)))) || a.n(1) & 0x4000_0000 != 0 {
                return err(2, u32::MAX);
            }
            let h = handle();
            w().open.insert(h, 0);
            h
        }),
        "GetFileType" => (1, |a| if w().open.contains_key(&a.n(0)) { 1 } else { 2 }),
        "GetFileSize" => (2, |a| {
            put_some(a.n(1), 0);
            w().bytes.len() as u32
        }),
        "SetFilePointer" => (4, |a| {
            let end = w().bytes.len();
            let Some(at) = w().open.get_mut(&a.n(0)) else { return err(6, u32::MAX) };
            let from = [0, *at, end][a.n(3).min(2) as usize];
            *at = from.wrapping_add_signed(a.n(1) as i32 as isize);
            put_some(a.n(2), 0);
            w().last = 0;
            *at as u32
        }),
        "ReadFile" => (5, |a| {
            let Some(at) = w().open.get_mut(&a.n(0)) else {
                put_some(a.n(3), 0);
                return err(6, 0);
            };
            let from = (*at).min(w().bytes.len());
            let n = (a.n(2) as usize).min(w().bytes.len() - from);
            unsafe { std::ptr::copy_nonoverlapping(w().bytes[from..].as_ptr(), a.n(1) as *mut u8, n) };
            *at = from + n;
            put_some(a.n(3), n as u32);
            1
        }),
        // What it writes goes nowhere.
        "WriteFile" => (5, |a| {
            put_some(a.n(3), a.n(2));
            1
        }),
        "CloseHandle" => (1, |a| {
            w().open.remove(&a.n(0));
            1
        }),
        "PathStripToRootA" => (1, |a| {
            put8(a.n(0) + 3, 0);
            1
        }),
        "PathIsUNCA" => (1, |a| u32::from(text(a.n(0)).starts_with("\\\\"))),
        "PathUnquoteSpacesA" | "PathRemoveBlanksA" => (1, |_| 1),
        "PathFindFileNameA" => (1, |a| a.n(0) + text(a.n(0)).rfind('\\').map_or(0, |i| i as u32 + 1)),
        "PathFindExtensionA" => (1, |a| {
            let t = text(a.n(0));
            a.n(0) + t.rfind('.').unwrap_or(t.len()) as u32
        }),
        // The registry is empty
        "RegOpenKeyA" => (3, |_| 2),
        "RegOpenKeyExA" => (5, |_| 2),
        "RegCreateKeyExA" => (9, |_| 5),
        "RegQueryValueExA" => (6, |_| 2),
        "RegCloseKey" => (1, |_| 0),
        // Windows and drawing: there is no screen
        "RegisterWindowMessageA" | "RegisterClipboardFormatA" => (1, |a| named(text(a.n(0)))),
        "GetSystemMetrics" => (1, |a| match a.n(0) {
            0 => 1920,
            1 => 1080,
            2 | 3 => 17,
            11 | 12 => 32,
            _ => 0,
        }),
        "GetSysColor" => (1, |_| 0xc0_c0c0),
        "GetSysColorBrush" => (1, |_| 0x500),
        "LoadCursorA" | "LoadIconA" | "LoadBitmapA" => (2, |_| 0x504),
        "GetDC" | "GetWindowDC" => (1, |_| 0x508),
        "ReleaseDC" => (2, |_| 1),
        "GetDeviceCaps" => (2, |a| match a.n(1) {
            88 | 90 => 96,
            12 => 32,
            14 => 1,
            _ => 0,
        }),
        "SetRect" => (5, |a| {
            (0..4).for_each(|i| put(a.n(0) + i * 4, a.n(1 + i as usize)));
            1
        }),
        "SetRectEmpty" => (1, |a| {
            (0..4).for_each(|i| put(a.n(0) + i * 4, 0));
            1
        }),
        "GetKeyState" | "GetAsyncKeyState" => (1, |_| 0),
        // No keyboards and no sound cards either
        "midiInGetNumDevs" | "midiOutGetNumDevs" | "waveInGetNumDevs" | "waveOutGetNumDevs" => (0, |_| 0),
        "GetObjectA" => (3, |a| {
            // A picture of one point, whatever it is
            if a.n(2) != 0 {
                [0, 1, 1, 4, 0x0020_0001, 0].iter().take(a.n(1) as usize / 4).enumerate().for_each(|(i, v)| put(a.n(2) + i as u32 * 4, *v));
            }
            a.n(1).min(24)
        }),
        "PeekMessageA" => (5, |_| 0),
        "GetDoubleClickTime" => (0, |_| 500),
        "GetMessageTime" => (0, |_| (nanos() / 1_000_000) as u32),
        "CoCreateInstance" => (5, |_| 0x8004_0154),
        "RegisterDragDrop" => (2, |_| 0),
        "RevokeDragDrop" => (1, |_| 0),
        "IsWindow" => (1, |_| 0),
        "GetCursorPos" => (1, |a| {
            put64(a.n(0), 0);
            1
        }),
        "SetTimer" => (4, |a| {
            let id = handle();
            if a.n(3) != 0 {
                w().timers.push((id, a.n(3)));
            }
            id
        }),
        "KillTimer" => (2, |a| {
            w().timers.retain(|t| t.0 != a.n(1));
            1
        }),
        "CreateStreamOnHGlobal" => (3, |a| stream(a.n(2))),
        "CoInitialize" => (1, |_| 0),
        "OleInitialize" => (1, |_| 0),
        "CoUninitialize" | "OleUninitialize" => (0, |_| 0),
        "CoTaskMemAlloc" => (1, |a| alloc(a.n(0), false)),
        "CoTaskMemFree" => (1, |a| {
            free(a.n(0));
            0
        }),
        "GdiplusStartup" => (3, |a| {
            put(a.n(0), 1);
            0
        }),
        "GdiplusShutdown" => (1, |_| 0),
        "GdipAlloc" => (1, |a| alloc(a.n(0), true)),
        "GdipFree" => (1, |a| {
            free(a.n(0));
            0
        }),
        "GdipNewInstalledFontCollection" => (1, |a| {
            put(a.n(0), 0x600);
            0
        }),
        "GdipGetFontCollectionFamilyCount" => (2, |a| {
            put(a.n(1), 0);
            0
        }),
        "GdipGetFontCollectionFamilyList" => (4, |a| {
            put(a.n(3), 0);
            0
        }),
        "GdipCreateBitmapFromStream" | "GdipCreateBitmapFromStreamICM" => (2, |a| {
            let (data, n) = (u32_at(a.n(0) + 4), u32_at(a.n(0) + 8));
            let b = unsafe { std::slice::from_raw_parts(data as *const u8, if data == 0 { 0 } else { n as usize }) };
            let (wide, high) = size(b);
            put(a.n(1), picture(wide, high));
            0
        }),
        "GdipGetImageWidth" => (2, |a| {
            put(a.n(1), u32_at(a.n(0)));
            0
        }),
        "GdipGetImageHeight" => (2, |a| {
            put(a.n(1), u32_at(a.n(0) + 4));
            0
        }),
        "GdipCloneBitmapAreaI" => (7, |a| {
            put(a.n(6), picture(a.n(2), a.n(3)));
            0
        }),
        "GdipCreateBitmapFromScan0" => (6, |a| {
            put(a.n(5), picture(a.n(0), a.n(1)));
            0
        }),
        "GdipCloneImage" => (2, |a| {
            put(a.n(1), picture(u32_at(a.n(0)), u32_at(a.n(0) + 4)));
            0
        }),
        "GdipCreateRegion" => (1, |a| {
            put(a.n(0), 0x604);
            0
        }),
        "GdipCreateRegionRect" | "GdipCreateRegionRectI" | "GdipCreateRegionPath" | "GdipCloneRegion" => (2, |a| {
            put(a.n(1), 0x604);
            0
        }),
        "GdipDeleteRegion" | "GdipSetEmpty" | "GdipSetInfinite" => (1, |_| 0),
        "GdipCombineRegionRect" | "GdipCombineRegionRectI" | "GdipCombineRegionRegion" | "GdipCombineRegionPath" => (3, |_| 0),
        "GdipDisposeImage" => (1, |a| {
            free(a.n(0));
            0
        }),
        _ => {
            if let Some((n, _)) = SCREEN.iter().find(|s| s.1.split(' ').any(|x| x == name)) {
                return Some((*n, |_| 1));
            }
            let short = name.strip_prefix("Gdip")?;
            let n = DRAW.iter().find(|d| d.1.split(' ').any(|x| x == short))?.0;
            (n, draw(short))
        }
    })
}

/// Nobody sees what is drawn, so it isn't. What is made is a number, and what is measured is empty.
fn draw(name: &str) -> Work {
    fn zeros<const AT: usize, const N: u32>(a: A) -> u32 {
        (0..N).for_each(|i| put_some(a.n(AT) + i * 4, 0));
        0
    }
    match name {
        "CreateBitmapFromFile" | "CreateBitmapFromResource" | "SaveImageToFile" | "SaveImageToStream" => |_| 10,
        "CloneBitmapArea" => |a| {
            let side = |i| f32::from_bits(a.n(i)).max(0.0) as u32;
            put(a.n(6), picture(side(2), side(3)));
            0
        },
        "CreateMatrix" | "CreateImageAttributes" | "GetGenericFontFamilySansSerif" => |a| made::<0>(a),
        "CreateSolidFill"
        | "CreatePath"
        | "CreatePathGradientFromPath"
        | "CreateFromHDC"
        | "CreateFromHWND"
        | "CloneBrush"
        | "GetFamily"
        | "GetImageGraphicsContext"
        | "GetDC" => |a| made::<1>(a),
        "CreateTexture" | "CreateStringFormat" | "CreateCachedBitmap" | "CreateFontFamilyFromName" => |a| made::<2>(a),
        "CreateHBITMAPFromBitmap" => |a| made::<1>(a),
        "CreatePen1" | "CreatePen2" => |a| made::<3>(a),
        "CreateFont" => |a| made::<4>(a),
        "CreateLineBrushFromRectWithAngle" => |a| made::<6>(a),
        "GetMatrixElements" => |a| {
            [1f32, 0.0, 0.0, 1.0, 0.0, 0.0].iter().enumerate().for_each(|(i, v)| put(a.n(1) + i as u32 * 4, v.to_bits()));
            0
        },
        "GetPathWorldBounds" => zeros::<1, 4>,
        "GetRegionBounds" => zeros::<2, 4>,
        "GetImageEncodersSize" => |a| zeros::<0, 1>(a) + zeros::<1, 1>(a),
        "GetPathGradientPointCount"
        | "GetPenColor"
        | "GetPenFillType"
        | "GetPenWidth"
        | "GetPointCount"
        | "GetSmoothingMode"
        | "GetTextRenderingHint"
        | "GetFontStyle" => zeros::<1, 1>,
        "MeasureString" => |a| {
            for i in [7, 8] {
                put_some(a.n(i), 0);
            }
            zeros::<6, 4>(a)
        },
        "BitmapGetPixel" => zeros::<3, 1>,
        _ => |_| 0,
    }
}
fn made<const AT: usize>(a: A) -> u32 {
    put(a.n(AT), 0x608);
    0
}

const DLLS: [&str; 21] = [
    "kernel32",
    "user32",
    "gdi32",
    "ole32",
    "ntdll",
    "gdiplus",
    "advapi32",
    "winmm",
    "odbc32",
    "oleaut32",
    "shlwapi",
    "shell32",
    "dsound",
    "winspool.drv",
    "snmpapi",
    "ws2_32",
    "comdlg32",
    "oledlg",
    "comctl32",
    "msimg32",
    "wsock32",
];
/// Windows and drawing the old way: how many arguments. All of it works and does nothing.
const SCREEN: [(u16, &str); 10] = [
    (0, "CreatePopupMenu"),
    (
        1,
        "DestroyMenu SetFocus RegisterClassA GetParent BringWindowToTop DestroyWindow DispatchMessageA CreateSolidBrush DeleteObject CreatePenIndirect GetStockObject CreateBrushIndirect CreateFontIndirectA CreateCompatibleDC GetMapMode DeleteDC TranslateMessage UpdateWindow",
    ),
    (
        2,
        "BeginPaint UnregisterClassA GetWindowLongA GetWindowRect GetClientRect EndPaint SetBkMode SelectObject SetROP2 SelectClipRgn GetCurrentObject SetTextColor SetBkColor SetMapMode ShowWindow",
    ),
    (3, "GetWindowTextA GetUpdateRect SetWindowLongA FillRect DPtoLP LineTo Polyline Polygon CreateCompatibleBitmap InvalidateRect"),
    (4, "MapWindowPoints AppendMenuA SendMessageA DefWindowProcA MoveToEx CreateRectRgn SetPixel GetTextExtentPoint32A DragQueryFileA PostMessageA"),
    (5, "CallWindowProcA DrawTextA Ellipse CreateBitmap"),
    (7, "TrackPopupMenu SetWindowPos"),
    (9, "Arc Pie BitBlt"),
    (11, "StretchBlt"),
    (12, "CreateWindowExA"),
];
/// Drawing with GDI+: how many arguments each function takes.
const DRAW: [(u16, &str); 10] = [
    (
        1,
        "Alloc ClosePathFigure ClosePathFigures CreateImageAttributes CreateMatrix CreateRegion DeleteBrush DeleteCachedBitmap DeleteFont DeleteFontFamily DeleteGraphics DeleteMatrix DeletePath DeletePen DeleteRegion DeleteStringFormat DisposeImage DisposeImageAttributes Free GetGenericFontFamilySansSerif lusShutdown NewInstalledFontCollection ResetClip ResetWorldTransform",
    ),
    (
        2,
        "CloneBrush CloneFontFamily CloneImage CloneRegion CreateBitmapFromFile CreateBitmapFromStream CreateFromHDC CreateFromHWND CreatePath CreatePathGradientFromPath CreateRegionPath CreateRegionRect CreateRegionRectI CreateSolidFill GetClip GetDC GetFamily GetFontCollectionFamilyCount GetFontStyle GetImageEncodersSize GetImageGraphicsContext GetImageHeight GetImageWidth GetMatrixElements GetPathData GetPathGradientPointCount GetPenColor GetPenFillType GetPenWidth GetPointCount GetSmoothingMode GetTextRenderingHint GetWorldTransform ReleaseDC SetPathGradientCenterColor SetPathGradientCenterPoint SetPenColor SetPenDashStyle SetPenEndCap SetPenLineJoin SetPenMode SetPenStartCap SetPenWidth SetSmoothingMode SetSolidFillColor SetStringFormatAlign SetStringFormatFlags SetStringFormatLineAlign SetTextRenderingHint SetWorldTransform TransformRegion",
    ),
    (
        3,
        "AddPathCurve AddPathPath CombineRegionRegion CreateBitmapFromResource CreateCachedBitmap CreateFontFamilyFromName CreateHBITMAPFromBitmap CreateStringFormat CreateTexture DrawPath FillPath FillRegion FlattenPath GetFamilyName GetImageEncoders GetRegionBounds lusStartup RotateMatrix RotateWorldTransform SetClipRegion SetPathGradientFocusScales SetPathGradientSurroundColorsWithCount SetPenDashArray TransformMatrixPoints TranslateRegion",
    ),
    (
        4,
        "AddPathCurve2 BitmapGetPixel BitmapSetPixel CreatePen1 CreatePen2 DrawCachedBitmap DrawImage DrawImageI GetFontCollectionFamilyList GetPathWorldBounds SaveImageToFile SaveImageToStream ScaleMatrix ScaleWorldTransform SetPenLineCap197819 TranslateMatrix TranslateWorldTransform",
    ),
    (5, "AddPathEllipse AddPathLine AddPathRectangle CreateFont DrawCurve2 SetImageAttributesRemapTable"),
    (
        6,
        "CreateBitmapFromScan0 DrawEllipse DrawImageRectI DrawLine DrawLineI DrawRectangle DrawRectangleI FillEllipse FillEllipseI FillRectangle FillRectangleI SetClipRect SetClipRectI SetImageAttributesColorMatrix",
    ),
    (7, "AddPathArc CloneBitmapArea CloneBitmapAreaI CreateLineBrushFromRectWithAngle DrawString SetMatrixElements"),
    (8, "DrawArc FillPie"),
    (9, "DrawImagePointRectI MeasureString"),
    (14, "DrawImageRectRect DrawImageRectRectI"),
];
const NOON: u64 = 129_068_208_000_000_000;

fn noon(a: u32) -> u32 {
    [2010u16, 1, 5, 1, 12, 0, 0, 0].iter().enumerate().for_each(|(i, v)| put16(a + i as u32 * 2, *v));
    1
}
fn slot() -> u32 {
    w().slots.push(0);
    w().slots.len() as u32 - 1
}
fn module(name: &str) -> u32 {
    let n = name.to_lowercase();
    let n = n.trim_end_matches(".dll");
    DLLS.iter().position(|d| *d == n).map_or_else(|| err(126, 0), |i| 0x7b00_0000 + i as u32)
}

/// How big a picture is, from the start of its file.
fn size(b: &[u8]) -> (u32, u32) {
    let big = |i: usize| b.get(i..i + 4).map_or(1, |x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    let small = |i: usize| b.get(i..i + 4).map_or(1, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    if b.starts_with(b"\x89PNG") {
        return (big(16), big(20));
    }
    if b.starts_with(b"BM") {
        return (small(18), small(22) as i32 as u32 & 0x7fff_ffff);
    }
    if b.starts_with(b"GIF8") {
        return (small(6) & 0xffff, small(8) & 0xffff);
    }
    // JPEG: from mark to mark, up to the one with the size
    let mut i = 2;
    while b.starts_with(b"\xff\xd8") && i + 9 < b.len() {
        let long = usize::from(b[i + 2]) << 8 | usize::from(b[i + 3]);
        if matches!(b[i + 1], 0xc0..=0xc3) {
            return (u32::from(b[i + 7]) << 8 | u32::from(b[i + 8]), u32::from(b[i + 5]) << 8 | u32::from(b[i + 6]));
        }
        i += 2 + long;
    }
    (1, 1)
}

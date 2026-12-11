//! TEMPORARY diagnostic for elevated CI (removed before merge): where a target's
//! SE_DACL_PROTECTED comes from after a verbatim copy of an unprotected DACL.
use super::copy_tests::set;
use super::tests::temp;
use super::*;
use std::fmt::Write as _;
use windows::Win32::Foundation::LUID;
use windows::Win32::Security::{
    GetTokenInformation, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, TOKEN_QUERY, TokenPrivileges,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PCWSTR;

const READS: [u32; 4] = [0x1f, 0x17, 0x07, 0x04];

fn u16_at(raw: &[u8], at: usize) -> usize {
    raw.get(at..at + 2)
        .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize)
}

fn u32_at(raw: &[u8], at: usize) -> usize {
    raw.get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// `type/flags/mask` of each ACE of the ACL at `at` (0 = none).
fn aces(raw: &[u8], at: usize) -> String {
    if at == 0 || at + 8 > raw.len() {
        return "-".into();
    }
    let mut out = format!("n={} [", u16_at(raw, at + 4));
    let mut ace = at + 8;
    for _ in 0..u16_at(raw, at + 4) {
        let size = u16_at(raw, ace + 2);
        if size == 0 || ace + size > raw.len() {
            break;
        }
        let _ = write!(
            out,
            "{:x}/{:x}/{:x} ",
            raw[ace],
            raw[ace + 1],
            u32_at(raw, ace + 4)
        );
        ace += size;
    }
    out + "]"
}

fn raw(path: &Path, scope: u32) -> String {
    let read = open(path, read_access(scope)).and_then(|file| {
        let descriptor = Descriptor::read(&file, scope)?;
        let raw = descriptor.bytes()?.to_vec();
        Ok(raw)
    });
    match read {
        Ok(raw) => format!(
            "ctl={:04x} sacl={} dacl={}",
            u16_at(&raw, 2),
            aces(&raw, u32_at(&raw, 12)),
            aces(&raw, u32_at(&raw, 16))
        ),
        Err(e) => format!("{e:?}"),
    }
}

fn log(out: &mut String, step: &str, path: &Path) {
    for scope in READS {
        let _ = writeln!(
            out,
            "[policy-diag] {step} read {scope:#04x}: {}",
            raw(path, scope)
        );
    }
}

fn privileges() -> String {
    let mut token = HANDLE::default();
    // SAFETY: this process's pseudo-handle and a live out pointer.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) }.is_err() {
        return "token: unavailable".into();
    }
    let mut buffer = vec![0u64; 512];
    let mut len = 0u32;
    // SAFETY: a live token and a buffer of the given size, aligned for TOKEN_PRIVILEGES.
    let read = unsafe {
        GetTokenInformation(
            token,
            TokenPrivileges,
            Some(buffer.as_mut_ptr().cast()),
            (buffer.len() * 8) as u32,
            &raw mut len,
        )
    };
    // SAFETY: the token opened above, closed once.
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(token) };
    if read.is_err() {
        return "privileges: unreadable".into();
    }
    let count = u32_at(&buffer[0].to_le_bytes(), 0);
    // SAFETY: GetTokenInformation wrote `count` entries after the 4-byte count.
    let entries = unsafe {
        std::slice::from_raw_parts(
            buffer
                .as_ptr()
                .cast::<u8>()
                .add(4)
                .cast::<LUID_AND_ATTRIBUTES>(),
            count,
        )
    };
    let mut out = String::new();
    for name in [
        "SeSecurityPrivilege",
        "SeRestorePrivilege",
        "SeTakeOwnershipPrivilege",
    ] {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mut luid = LUID::default();
        // SAFETY: a NUL-terminated name and a live out pointer.
        let _ = unsafe { LookupPrivilegeValueW(None, PCWSTR(wide.as_ptr()), &raw mut luid) };
        let state = entries
            .iter()
            .find(|e| e.Luid.LowPart == luid.LowPart && e.Luid.HighPart == luid.HighPart)
            .map_or("not held".to_string(), |e| {
                format!("held attrs={:#x}", e.Attributes.0)
            });
        let _ = write!(out, "{name}: {state}; ");
    }
    let guard = privilege::SecurityPrivilege::enable().is_some();
    out + &format!("thread enable(SeSecurity)={guard}")
}

/// Write `source`'s descriptor (read in `read`) to `target` with `info`.
fn write_part(source: &Path, target: &Path, read: u32, info: u32) -> String {
    let result = open(source, read_access(read)).and_then(|file| {
        let descriptor = Descriptor::read(&file, read)?;
        let target = open(target, read_access(info) | WRITE_DAC | WRITE_OWNER)?;
        let mut descriptor = descriptor;
        descriptor.info = info;
        descriptor.apply(&target)
    });
    format!("{result:?}")
}

#[test]
fn diagnostic_where_dacl_protection_comes_from() {
    let mut out = String::new();
    let _ = writeln!(out, "[policy-diag] {}", privileges());
    let dir = temp("diag").expect("temp");
    let folder = dir.0.join("folder");
    std::fs::create_dir(&folder).expect("folder");
    log(&mut out, "temp-dir", &dir.0);
    set(
        &folder,
        4,
        "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;OW)",
    )
    .expect("folder");
    log(&mut out, "folder", &folder);
    let names = ["source", "target", "t17", "t07", "tsacl", "tlabel", "tdacl"];
    let paths = names.map(|n| folder.join(n));
    for path in &paths {
        std::fs::write(path, b"policy").expect("file");
    }
    let [source, target, t17, t07, tsacl, tlabel, tdacl] = &paths;
    log(&mut out, "fresh-target", target);
    set(source, 4, "D:(A;;FA;;;OW)(A;;FR;;;WD)").expect("source");
    log(&mut out, "source", source);
    let step = |out: &mut String, what: String, path: &Path| {
        let _ = writeln!(out, "[policy-diag] == {what}");
        log(out, &what, path);
    };
    let r = copy_in_scope(source, target, SACL_POLICY);
    step(&mut out, format!("A after copy 0x1f -> {r:?}"), target);
    let r = write_part(source, target, 0x04, 0x04);
    step(&mut out, format!("A after DACL-only write -> {r}"), target);
    let r = copy_in_scope(source, target, LABEL_POLICY);
    step(&mut out, format!("A after copy 0x17 -> {r:?}"), target);
    let r = copy_in_scope(source, t17, LABEL_POLICY);
    step(&mut out, format!("B fresh copy 0x17 -> {r:?}"), t17);
    let r = copy_in_scope(source, t07, BASIC_POLICY);
    step(&mut out, format!("C fresh copy 0x07 -> {r:?}"), t07);
    let r = write_part(source, tsacl, 0x1f, 0x08);
    step(&mut out, format!("D fresh SACL-only write -> {r}"), tsacl);
    let r = write_part(source, tlabel, 0x17, 0x10);
    step(&mut out, format!("E fresh LABEL-only write -> {r}"), tlabel);
    let r = write_part(source, tdacl, 0x04, 0x04);
    step(&mut out, format!("F fresh DACL-only write -> {r}"), tdacl);
    let r = copy_in_scope(source, tdacl, LABEL_POLICY);
    step(&mut out, format!("F then copy 0x17 -> {r:?}"), tdacl);
    log(&mut out, "source-end", source);
    panic!("diagnostic output (temporary):\n{out}");
}

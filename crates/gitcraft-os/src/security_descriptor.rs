//! A canonical, bounded form of a self-relative Windows security descriptor.
//!
//! It is the form `RawSecurityDescriptor.GetBinaryForm` writes (owner, group, SACL, DACL,
//! each ACL's size recomputed) after clearing the inheritance status bits the resource
//! manager recalculates on an otherwise identical apply. ACE bytes are kept as stored.
//! A snapshot keeps only what its scope covers: the SACL ACEs of the information classes in
//! scope, and the SACL's protection only with the SACL itself. A SACL with no ACE left is
//! no SACL (absent, null and empty all audit nothing and carry no label).
//! Pure byte parsing: no OS calls, so it is checked on every platform.
// Elsewhere only its tests use it.
#![cfg_attr(not(windows), allow(dead_code))]

/// Longest descriptor a snapshot accepts.
pub(crate) const DESCRIPTOR_LIMIT: usize = 1024 * 1024;

const HEADER: usize = 20;
const SELF_RELATIVE: u16 = 0x8000;
const DACL_PRESENT: u16 = 0x0004;
const SACL_PRESENT: u16 = 0x0010;
const SACL_DEFAULTED: u16 = 0x0020;
/// DACL/SACL auto-inherit-required (requests, never policy).
const INHERITANCE_REQUEST: u16 = 0x0100 | 0x0200;
/// The request bits and DACL/SACL auto-inherited.
const INHERITANCE_STATUS: u16 = INHERITANCE_REQUEST | 0x0400 | 0x0800;
pub(crate) const SACL_PROTECTED: u16 = 0x2000;

/// `SACL_SECURITY_INFORMATION`.
pub(crate) const SACL_INFORMATION: u32 = 0x0000_0008;
/// `LABEL_SECURITY_INFORMATION`.
pub(crate) const LABEL_INFORMATION: u32 = 0x0000_0010;

/// The `*_SECURITY_INFORMATION` class a SACL ACE of type `kind` belongs to: mandatory
/// label, resource attribute, scoped policy ID, process trust label, access filter; audit
/// and alarm ACEs (and any other type) are the SACL proper.
fn sacl_class(kind: u8) -> u32 {
    match kind {
        0x11 => LABEL_INFORMATION,
        0x12 => 0x0000_0020,
        0x13 => 0x0000_0040,
        0x14 => 0x0000_0080,
        0x15 => 0x0000_0100,
        _ => SACL_INFORMATION,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DescriptorError {
    /// Empty or over [`DESCRIPTOR_LIMIT`].
    TooLarge,
    /// Not a well-formed self-relative descriptor.
    Malformed,
}

/// The canonical descriptor in `scope` and its control flags (inheritance status cleared).
pub(crate) fn canonical(raw: &[u8], scope: u32) -> Result<(Vec<u8>, u16), DescriptorError> {
    if raw.is_empty() || raw.len() > DESCRIPTOR_LIMIT {
        return Err(DescriptorError::TooLarge);
    }
    if raw.len() < HEADER || raw[0] != 1 {
        return Err(DescriptorError::Malformed);
    }
    let mut control = u16_at(raw, 2)?;
    if control & SELF_RELATIVE == 0 {
        return Err(DescriptorError::Malformed);
    }
    let owner = sid(raw, u32_at(raw, 4)?)?;
    let group = sid(raw, u32_at(raw, 8)?)?;
    let sacl = acl(raw, u32_at(raw, 12)?, control & SACL_PRESENT != 0, |kind| {
        sacl_class(kind) & scope != 0
    })?
    .filter(|sacl| sacl[4..6] != [0, 0]);
    let dacl = acl(raw, u32_at(raw, 16)?, control & DACL_PRESENT != 0, |_| true)?;
    if sacl.is_none() {
        control &= !(SACL_PRESENT | SACL_DEFAULTED);
    }
    if scope & SACL_INFORMATION == 0 {
        // Set only together with the SACL itself; a label scope reports it, cannot set it.
        control &= !SACL_PROTECTED;
    }
    let control = control & !INHERITANCE_STATUS;
    let mut out = Vec::with_capacity(raw.len());
    out.extend_from_slice(&[1, raw[1]]);
    out.extend_from_slice(&control.to_le_bytes());
    out.extend_from_slice(&[0; 16]);
    for (slot, part) in [owner, group].into_iter().enumerate() {
        place(&mut out, 4 + slot * 4, part.as_deref())?;
    }
    for (slot, part) in [sacl, dacl].into_iter().enumerate() {
        place(&mut out, 12 + slot * 4, part.as_deref())?;
    }
    Ok((out, control))
}

/// What a policy snapshot holds: the captured scope, then the canonical descriptor in it.
/// Snapshots of different scopes thereby never compare equal.
pub(crate) fn snapshot_bytes(scope: u32, raw: &[u8]) -> Result<Vec<u8>, DescriptorError> {
    let (canonical, _) = canonical(raw, scope)?;
    let mut snapshot = scope.to_le_bytes().to_vec();
    snapshot.extend_from_slice(&canonical);
    Ok(snapshot)
}

/// A well-formed `raw` as a descriptor to set: in 8-byte aligned words (the kernel probes
/// the alignment of what it captures), without the auto-inherit request bits, so the
/// target stores it as given rather than merged with what it would inherit. An absent or
/// null SACL is given as an empty one: set alone, the label class of an absent SACL leaves
/// the target's label in place (elevated CI), while an empty SACL removes it.
pub(crate) fn to_set(raw: &[u8]) -> Result<Vec<u64>, DescriptorError> {
    canonical(raw, u32::MAX)?;
    let mut bytes = raw.to_vec();
    let mut control = u16_at(raw, 2)? & !INHERITANCE_REQUEST;
    if control & SACL_PRESENT == 0 || u32_at(raw, 12)? == 0 {
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        let at = u32::try_from(bytes.len()).map_err(|_| DescriptorError::TooLarge)?;
        bytes.extend_from_slice(&[2, 0, 8, 0, 0, 0, 0, 0]);
        bytes[12..16].copy_from_slice(&at.to_le_bytes());
        control |= SACL_PRESENT;
    }
    bytes[2..4].copy_from_slice(&control.to_le_bytes());
    let mut words = vec![0u64; bytes.len().div_ceil(8)];
    for (word, chunk) in words.iter_mut().zip(bytes.chunks(8)) {
        let mut eight = [0; 8];
        eight[..chunk.len()].copy_from_slice(chunk);
        *word = u64::from_le_bytes(eight);
    }
    Ok(words)
}

fn place(out: &mut Vec<u8>, slot: usize, part: Option<&[u8]>) -> Result<(), DescriptorError> {
    let Some(part) = part else {
        return Ok(());
    };
    let at = u32::try_from(out.len()).map_err(|_| DescriptorError::TooLarge)?;
    out[slot..slot + 4].copy_from_slice(&at.to_le_bytes());
    out.extend_from_slice(part);
    Ok(())
}

/// `at + len`, refusing an offset past the address space as malformed.
fn end(at: usize, len: usize) -> Result<usize, DescriptorError> {
    at.checked_add(len).ok_or(DescriptorError::Malformed)
}

fn u16_at(raw: &[u8], at: usize) -> Result<u16, DescriptorError> {
    raw.get(at..end(at, 2)?)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or(DescriptorError::Malformed)
}

fn u32_at(raw: &[u8], at: usize) -> Result<usize, DescriptorError> {
    raw.get(at..end(at, 4)?)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .ok_or(DescriptorError::Malformed)
}

fn sid(raw: &[u8], at: usize) -> Result<Option<Vec<u8>>, DescriptorError> {
    if at == 0 {
        return Ok(None);
    }
    let head = raw.get(at..end(at, 8)?).ok_or(DescriptorError::Malformed)?;
    if head[0] != 1 || head[1] > 15 {
        return Err(DescriptorError::Malformed);
    }
    let len = 8 + 4 * usize::from(head[1]);
    raw.get(at..end(at, len)?)
        .map(|b| Some(b.to_vec()))
        .ok_or(DescriptorError::Malformed)
}

/// An ACL with its size recomputed from the ACEs it keeps (stored slack is not policy).
fn acl(
    raw: &[u8],
    at: usize,
    present: bool,
    keep: impl Fn(u8) -> bool,
) -> Result<Option<Vec<u8>>, DescriptorError> {
    if !present || at == 0 {
        return Ok(None);
    }
    let size = usize::from(u16_at(raw, end(at, 2)?)?);
    let count = usize::from(u16_at(raw, end(at, 4)?)?);
    if size < 8 {
        return Err(DescriptorError::Malformed);
    }
    let body = raw
        .get(at..end(at, size)?)
        .ok_or(DescriptorError::Malformed)?;
    let mut aces = Vec::new();
    let mut kept = 0u16;
    let mut next = 8;
    for _ in 0..count {
        let ace_size = usize::from(u16_at(body, end(next, 2)?)?);
        if ace_size < 4 || !ace_size.is_multiple_of(4) {
            return Err(DescriptorError::Malformed);
        }
        let ace = body
            .get(next..end(next, ace_size)?)
            .ok_or(DescriptorError::Malformed)?;
        if keep(ace[0]) {
            aces.extend_from_slice(ace);
            kept += 1;
        }
        next = end(next, ace_size)?;
    }
    let total = u16::try_from(8 + aces.len()).map_err(|_| DescriptorError::Malformed)?;
    let mut out = vec![body[0], 0];
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&kept.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&aces);
    Ok(Some(out))
}

#[cfg(test)]
#[path = "security_descriptor_tests.rs"]
mod tests;

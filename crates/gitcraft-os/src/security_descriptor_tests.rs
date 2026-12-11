use super::*;

const DACL_PROTECTED: u16 = 0x1000;
const ALL: u32 = u32::MAX;

// S-1-5-32-544 (Administrators) and S-1-5-18 (SYSTEM).
const ADMINS: [u8; 16] = [1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 32, 2, 0, 0];
const SYSTEM: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0];

/// ACCESS_ALLOWED_ACE for SYSTEM with full control.
fn allow_system() -> Vec<u8> {
    let mut ace = vec![0, 0x10, 20, 0];
    ace.extend_from_slice(&0x001f_01ffu32.to_le_bytes());
    ace.extend_from_slice(&SYSTEM);
    ace
}

/// An ACL whose stored size has `slack` unused bytes after its ACEs.
fn acl_bytes(aces: &[Vec<u8>], slack: usize) -> Vec<u8> {
    let body: Vec<u8> = aces.concat();
    let size = (8 + body.len() + slack) as u16;
    let mut acl = vec![2, 0];
    acl.extend_from_slice(&size.to_le_bytes());
    acl.extend_from_slice(&(aces.len() as u16).to_le_bytes());
    acl.extend_from_slice(&[0, 0]);
    acl.extend_from_slice(&body);
    acl.extend(std::iter::repeat_n(0, slack));
    acl
}

/// Self-relative descriptor laid out DACL, group, owner (as stored descriptors may be).
fn stored(control: u16, slack: usize) -> Vec<u8> {
    let dacl = acl_bytes(&[allow_system()], slack);
    let mut raw = vec![1, 0];
    raw.extend_from_slice(&control.to_le_bytes());
    raw.extend_from_slice(&[0; 16]);
    let dacl_at = raw.len() as u32;
    raw.extend_from_slice(&dacl);
    let group_at = raw.len() as u32;
    raw.extend_from_slice(&SYSTEM);
    let owner_at = raw.len() as u32;
    raw.extend_from_slice(&ADMINS);
    raw[4..8].copy_from_slice(&owner_at.to_le_bytes());
    raw[8..12].copy_from_slice(&group_at.to_le_bytes());
    raw[16..20].copy_from_slice(&dacl_at.to_le_bytes());
    raw
}

#[test]
fn layout_slack_and_inheritance_status_do_not_change_the_canonical_form() {
    let plain = canonical(&stored(0x8004, 0), ALL).expect("well formed");
    let inherited = canonical(&stored(0x8004 | 0x0400 | 0x0100, 12), ALL).expect("well formed");
    assert_eq!(plain, inherited);
    let (bytes, control) = plain;
    assert_eq!(control, 0x8004);
    // Owner, group, then DACL, right after the header.
    assert_eq!(&bytes[4..8], &20u32.to_le_bytes());
    assert_eq!(&bytes[8..12], &36u32.to_le_bytes());
    assert_eq!(&bytes[12..16], &0u32.to_le_bytes());
    assert_eq!(&bytes[16..20], &48u32.to_le_bytes());
    assert_eq!(&bytes[20..36], &ADMINS);
    assert_eq!(&bytes[36..48], &SYSTEM);
    assert_eq!(&bytes[48..], acl_bytes(&[allow_system()], 0).as_slice());
}

#[test]
fn protection_aces_and_scope_remain_part_of_the_policy() {
    let open = snapshot_bytes(7, &stored(0x8004, 0)).expect("well formed");
    let protected = snapshot_bytes(7, &stored(0x8004 | DACL_PROTECTED, 0)).expect("well formed");
    assert_ne!(open, protected);
    assert_ne!(
        open,
        snapshot_bytes(0x1ff, &stored(0x8004, 0)).expect("well formed")
    );
    assert_eq!(&open[..4], &7u32.to_le_bytes());
    let mut other = stored(0x8004, 0);
    let mask_at = other.len() - ADMINS.len() - SYSTEM.len() - 20 + 4;
    other[mask_at] = 0xa9;
    assert_ne!(open, snapshot_bytes(7, &other).expect("well formed"));
}

#[test]
fn an_absent_dacl_flag_ignores_its_offset_and_a_null_dacl_stays_null() {
    let (absent, _) = canonical(&stored(0x8000, 0), ALL).expect("well formed");
    assert_eq!(&absent[16..20], &0u32.to_le_bytes());
    assert_eq!(absent.len(), 20 + ADMINS.len() + SYSTEM.len());
    let mut null = stored(0x8004, 0);
    null[16..20].copy_from_slice(&0u32.to_le_bytes());
    let (null, control) = canonical(&null, ALL).expect("well formed");
    assert_eq!(control & DACL_PRESENT, DACL_PRESENT);
    assert_eq!(&null[16..20], &0u32.to_le_bytes());
}

#[test]
fn malformed_or_oversized_descriptors_are_refused() {
    assert_eq!(canonical(&[], ALL), Err(DescriptorError::TooLarge));
    assert_eq!(
        canonical(&vec![1; DESCRIPTOR_LIMIT + 1], ALL),
        Err(DescriptorError::TooLarge)
    );
    let good = stored(0x8004, 0);
    assert_eq!(canonical(&good[..19], ALL), Err(DescriptorError::Malformed));
    let mut revision = good.clone();
    revision[0] = 2;
    assert_eq!(canonical(&revision, ALL), Err(DescriptorError::Malformed));
    let mut absolute = good.clone();
    absolute[3] = 0;
    assert_eq!(canonical(&absolute, ALL), Err(DescriptorError::Malformed));
    let mut owner = good.clone();
    owner[4..8].copy_from_slice(&(good.len() as u32 - 4).to_le_bytes());
    assert_eq!(canonical(&owner, ALL), Err(DescriptorError::Malformed));
    let mut count = good.clone();
    count[24] = 2;
    assert_eq!(canonical(&count, ALL), Err(DescriptorError::Malformed));
    let mut ace = good;
    ace[30] = 21;
    assert_eq!(canonical(&ace, ALL), Err(DescriptorError::Malformed));
}

const SACL_POLICY: u32 = 0x1f;
const LABEL_POLICY: u32 = 0x17;
const BASIC_POLICY: u32 = 0x07;

/// An ACE of `kind` for SYSTEM: audit (2), mandatory label (0x11), resource attribute (0x12).
fn sacl_ace(kind: u8) -> Vec<u8> {
    let mut ace = vec![kind, 0x40, 20, 0];
    ace.extend_from_slice(&1u32.to_le_bytes());
    ace.extend_from_slice(&SYSTEM);
    ace
}

/// `stored(control)` with a SACL of `aces` (`None`: present but null) appended.
fn with_sacl(control: u16, aces: Option<&[Vec<u8>]>) -> Vec<u8> {
    let mut raw = stored(control | SACL_PRESENT, 0);
    if let Some(aces) = aces {
        let at = raw.len() as u32;
        raw.extend_from_slice(&acl_bytes(aces, 0));
        raw[12..16].copy_from_slice(&at.to_le_bytes());
    }
    raw
}

fn snap(scope: u32, raw: &[u8]) -> Vec<u8> {
    snapshot_bytes(scope, raw).expect("well formed")
}

#[test]
fn a_sacl_with_no_ace_in_scope_is_no_sacl() {
    let absent = snap(SACL_POLICY, &stored(0x8004, 0));
    for raw in [
        with_sacl(0x8004, None),
        with_sacl(0x8004, Some(&[])),
        with_sacl(0x8004 | SACL_DEFAULTED, Some(&[])),
        // Resource attributes are outside every scope: neither written nor compared.
        with_sacl(0x8004, Some(&[sacl_ace(0x12)])),
    ] {
        assert_eq!(snap(SACL_POLICY, &raw), absent);
    }
    let audited = with_sacl(0x8004, Some(&[sacl_ace(2)]));
    assert_ne!(snap(SACL_POLICY, &audited), absent);
    let (bytes, control) = canonical(&audited, SACL_POLICY).expect("well formed");
    assert_eq!(control & SACL_PRESENT, SACL_PRESENT);
    assert_eq!(&bytes[12..16], &48u32.to_le_bytes(), "SACL before DACL");
}

#[test]
fn a_scope_keeps_only_the_sacl_aces_of_its_classes() {
    let both = with_sacl(0x8004, Some(&[sacl_ace(2), sacl_ace(0x11), sacl_ace(0x12)]));
    let label = with_sacl(0x8004, Some(&[sacl_ace(0x11)]));
    let audit = with_sacl(0x8004, Some(&[sacl_ace(2)]));
    let none = stored(0x8004, 0);
    assert_eq!(
        snap(SACL_POLICY, &both),
        snap(
            SACL_POLICY,
            &with_sacl(0x8004, Some(&[sacl_ace(2), sacl_ace(0x11)]))
        )
    );
    assert_eq!(snap(LABEL_POLICY, &both), snap(LABEL_POLICY, &label));
    assert_eq!(snap(LABEL_POLICY, &audit), snap(LABEL_POLICY, &none));
    assert_ne!(snap(LABEL_POLICY, &label), snap(LABEL_POLICY, &none));
    assert_eq!(snap(BASIC_POLICY, &both), snap(BASIC_POLICY, &none));
}

#[test]
fn sacl_protection_counts_only_with_the_sacl_in_scope() {
    let open = with_sacl(0x8004, Some(&[sacl_ace(0x11)]));
    let protected = with_sacl(0x8004 | SACL_PROTECTED, Some(&[sacl_ace(0x11)]));
    assert_ne!(snap(SACL_POLICY, &open), snap(SACL_POLICY, &protected));
    assert_eq!(snap(LABEL_POLICY, &open), snap(LABEL_POLICY, &protected));
    // A protected absent SACL still blocks inheritance: it is policy in the SACL scope.
    let blocked = stored(0x8004 | SACL_PROTECTED, 0);
    assert_ne!(
        snap(SACL_POLICY, &blocked),
        snap(SACL_POLICY, &stored(0x8004, 0))
    );
    // DACL protection is policy in every scope.
    let dacl = stored(0x8004 | DACL_PROTECTED, 0);
    assert_ne!(
        snap(BASIC_POLICY, &dacl),
        snap(BASIC_POLICY, &stored(0x8004, 0))
    );
}

fn bytes_of(words: &[u64]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[test]
fn a_descriptor_to_set_is_aligned_as_read_without_inheritance_requests() {
    let raw = with_sacl(0x8004 | 0x0100 | 0x0200 | 0x0400, Some(&[sacl_ace(2)]));
    let bytes = bytes_of(&to_set(&raw).expect("well formed"));
    assert_eq!(bytes.len(), raw.len().div_ceil(8) * 8);
    assert_eq!(&bytes[2..4], &(0x8014u16 | 0x0400).to_le_bytes());
    assert_eq!(&bytes[..2], &raw[..2]);
    assert_eq!(&bytes[4..raw.len()], &raw[4..]);
    assert!(bytes[raw.len()..].iter().all(|&b| b == 0));
    let mut malformed = raw;
    malformed[0] = 2;
    assert_eq!(to_set(&malformed), Err(DescriptorError::Malformed));
}

#[test]
fn an_absent_or_null_sacl_is_set_as_an_empty_one() {
    for raw in [stored(0x8004 | SACL_PROTECTED, 0), with_sacl(0x8004, None)] {
        let bytes = bytes_of(&to_set(&raw).expect("well formed"));
        let control = u16::from_le_bytes([bytes[2], bytes[3]]);
        assert_eq!(control & SACL_PRESENT, SACL_PRESENT);
        let at = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
        assert_eq!(at % 4, 0);
        assert_eq!(&bytes[at..at + 8], &[2, 0, 8, 0, 0, 0, 0, 0]);
        assert_eq!(&bytes[16..at], &raw[16..at], "the rest as read");
        // The same policy in every scope: an empty SACL is no SACL.
        for scope in [SACL_POLICY, LABEL_POLICY, BASIC_POLICY] {
            assert_eq!(snap(scope, &bytes[..at + 8]), snap(scope, &raw));
        }
    }
}

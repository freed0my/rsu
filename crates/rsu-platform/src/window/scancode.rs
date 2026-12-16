//! Win32 set-1 physical scan codes -> the existing rsu! binding numbers.
//! Keep text layout and gameplay keys independent; never pass VK codes through.
pub(crate) fn key_code(lparam: isize) -> Option<u32> {
    let scan = ((lparam >> 16) & 0xff) as u32;
    if lparam & (1 << 24) == 0 {
        return match scan {
            1..=83 | 86..=88 => Some(scan),
            _ => None,
        };
    }
    Some(match scan {
        0x1c => 96,
        0x1d => 97,
        0x35 => 98,
        0x37 => 99,
        0x38 => 100,
        0x47 => 102,
        0x48 => 103,
        0x49 => 104,
        0x4b => 105,
        0x4d => 106,
        0x4f => 107,
        0x50 => 108,
        0x51 => 109,
        0x52 => 110,
        0x53 => 111,
        0x5b => 125,
        0x5c => 126,
        0x5d => 127,
        _ => return None,
    })
}

#[test]
fn physical_keys_preserve_existing_bindings() {
    for (scan, key) in [(0x2c, 44), (0x2d, 45), (0x1d, 29), (0x11d, 97), (0x48, 72), (0x148, 103), (0x11c, 96)] {
        assert_eq!(key_code(scan << 16), Some(key));
        assert_eq!(key_code((scan << 16) | (3 << 30)), Some(key));
    }
    assert_eq!(key_code(0), None);
    assert_eq!(key_code(0x12c << 16), None);
}

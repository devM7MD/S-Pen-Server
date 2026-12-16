pub const MAGIC: u16 = 0x5053;
pub const VERSION: u8 = 1;
pub const EVENT_PEN: u8 = 1;
pub const PACKET_LEN: usize = 24;

#[derive(Debug, Clone, Copy)]
pub struct PenEvent {
    pub timestamp_ms: u32,
    pub x: u16,
    pub y: u16,
    pub pressure: u16,
    pub tilt_x: i8,
    pub tilt_y: i8,
    pub buttons: u8,
    pub pointer_flags: u8,
    pub screen_width: u16,
    pub screen_height: u16,
    pub monitor_id: u16,
    pub preserve_aspect: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerFlags(pub u8);

impl PointerFlags {
    pub const INRANGE: u8 = 1 << 0;
    pub const CONTACT: u8 = 1 << 1;
    pub const DOWN: u8 = 1 << 2;
    pub const UP: u8 = 1 << 3;

    pub fn has(self, flag: u8) -> bool {
        (self.0 & flag) != 0
    }
}

pub fn parse(buf: &[u8; PACKET_LEN]) -> Option<PenEvent> {
    if u16::from_le_bytes([buf[0], buf[1]]) != MAGIC || buf[2] != VERSION || buf[3] != EVENT_PEN {
        return None;
    }

    let monitor_settings = u16::from_le_bytes([buf[22], buf[23]]);
    Some(PenEvent {
        timestamp_ms: u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
        x: u16::from_le_bytes([buf[8], buf[9]]),
        y: u16::from_le_bytes([buf[10], buf[11]]),
        pressure: u16::from_le_bytes([buf[12], buf[13]]),
        tilt_x: buf[14] as i8,
        tilt_y: buf[15] as i8,
        buttons: buf[16],
        pointer_flags: buf[17],
        screen_width: u16::from_le_bytes([buf[18], buf[19]]),
        screen_height: u16::from_le_bytes([buf[20], buf[21]]),
        monitor_id: monitor_settings & 0x7fff,
        preserve_aspect: monitor_settings & 0x8000 == 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_little_endian_packet() {
        let mut buf = [0u8; PACKET_LEN];
        buf[0..2].copy_from_slice(&MAGIC.to_le_bytes());
        buf[2] = VERSION;
        buf[3] = EVENT_PEN;
        buf[4..8].copy_from_slice(&1234u32.to_le_bytes());
        buf[8..10].copy_from_slice(&100u16.to_le_bytes());
        buf[10..12].copy_from_slice(&200u16.to_le_bytes());
        buf[12..14].copy_from_slice(&2048u16.to_le_bytes());
        buf[14] = 30u8;
        buf[15] = 250u8;
        buf[16] = 1;
        buf[17] = PointerFlags::INRANGE | PointerFlags::CONTACT;
        buf[18..20].copy_from_slice(&2560u16.to_le_bytes());
        buf[20..22].copy_from_slice(&1440u16.to_le_bytes());
        buf[22..24].copy_from_slice(&2u16.to_le_bytes());

        let event = parse(&buf).unwrap();
        assert_eq!(event.timestamp_ms, 1234);
        assert_eq!(event.pressure, 2048);
        assert_eq!(event.tilt_x, 30);
        assert_eq!(event.tilt_y, -6);
        assert_eq!(event.monitor_id, 2);
        assert!(event.preserve_aspect);
    }

    #[test]
    fn rejects_bad_header() {
        let mut buf = [0u8; PACKET_LEN];
        buf[0..2].copy_from_slice(&MAGIC.to_le_bytes());
        buf[2] = VERSION;
        assert!(parse(&buf).is_none());
    }
}

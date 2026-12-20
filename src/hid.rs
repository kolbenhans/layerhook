use std::time::{Duration, Instant};

const RAW_EPSIZE: usize = 32;
const READ_TIMEOUT: Duration = Duration::from_millis(1000);

pub type HidResult<T> = Result<T, String>;

fn transact(device: &hidapi::HidDevice, payload: &[u8]) -> HidResult<[u8; RAW_EPSIZE]> {
    let mut buf = [0u8; RAW_EPSIZE + 1];
    buf[1..1 + payload.len()].copy_from_slice(payload);
    device.write(&buf).map_err(|e| e.to_string())?;

    let deadline = Instant::now() + READ_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("timeout waiting for reply".to_string());
        }
        let mut resp = [0u8; RAW_EPSIZE];
        let n = device.read_timeout(&mut resp, remaining.as_millis() as i32).map_err(|e| e.to_string())?;
        if n > 0 && resp[0] == payload[0] && resp[1] == payload[1] {
            return Ok(resp);
        }
    }
}

pub fn set_layer(device: &hidapi::HidDevice, layer: u8) -> HidResult<()> {
    transact(device, &[0x02, 0xB0, layer])?;
    Ok(())
}

pub fn get_layer(device: &hidapi::HidDevice) -> HidResult<u8> {
    let resp = transact(device, &[0x02, 0xB1])?;
    Ok(resp[2])
}

pub const MOUSE_VENDOR_ID: u16 = 0x3554;
const MOUSE_CONFIG_INTERFACE: i32 = 1;
const MOUSE_ACK_TIMEOUT: Duration = Duration::from_millis(500);

fn mouse_profile_packet(profile: u8) -> [u8; 17] {
    let mut buf = [0u8; 17];
    buf[..7].copy_from_slice(&[0x08, 0x0F, 0, 0, 0, 1, profile]);
    buf[16] = buf[..16].iter().fold(0x55u8, |sum, b| sum.wrapping_sub(*b));
    buf
}

pub fn open_mouse(api: &hidapi::HidApi) -> Option<hidapi::HidDevice> {
    api.device_list()
        .find(|d| d.vendor_id() == MOUSE_VENDOR_ID && d.interface_number() == MOUSE_CONFIG_INTERFACE)?
        .open_device(api)
        .ok()
}

pub fn set_mouse_profile(device: &hidapi::HidDevice, profile: u8) -> HidResult<()> {
    let packet = mouse_profile_packet(profile);
    device.write(&packet).map_err(|e| e.to_string())?;

    let deadline = Instant::now() + MOUSE_ACK_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            // ponytail: the mouse occasionally stays silent on a switch that did apply, so no ack counts as sent
            return Ok(());
        }
        let mut resp = [0u8; 17];
        let n = device.read_timeout(&mut resp, remaining.as_millis() as i32).map_err(|e| e.to_string())?;
        if n > 6 && resp[..2] == packet[..2] && resp[6] == profile {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_profile_packet_matches_capture() {
        assert_eq!(mouse_profile_packet(1)[16], 0x3C);
        assert_eq!(mouse_profile_packet(2)[16], 0x3B);
        assert_eq!(mouse_profile_packet(3)[16], 0x3A);
        assert_eq!(mouse_profile_packet(0)[16], 0x3D);
    }
}

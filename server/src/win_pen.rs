use crate::{
    mapping::MonitorInfo,
    pen::{PenBackend, PenFrame},
};
use anyhow::{Context, Result};
use std::time::{Duration, Instant};

#[cfg(windows)]
use windows::Win32::{
    Foundation::{BOOL, LPARAM, POINT},
    Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW},
    UI::Controls::{
        CreateSyntheticPointerDevice, DestroySyntheticPointerDevice, HSYNTHETICPOINTERDEVICE,
        POINTER_FEEDBACK_DEFAULT, POINTER_TYPE_INFO, POINTER_TYPE_INFO_0,
    },
    UI::Input::Pointer::{
        InjectSyntheticPointerInput, POINTER_FLAGS, POINTER_FLAG_DOWN, POINTER_FLAG_INCONTACT,
        POINTER_FLAG_INRANGE, POINTER_FLAG_NEW, POINTER_FLAG_UP, POINTER_FLAG_UPDATE, POINTER_INFO,
        POINTER_PEN_INFO,
    },
    UI::WindowsAndMessaging::{PEN_MASK_PRESSURE, PEN_MASK_TILT_X, PEN_MASK_TILT_Y, PT_PEN},
};

pub struct WindowsPenBackend {
    #[cfg(windows)]
    device: HSYNTHETICPOINTERDEVICE,
    monitors: Vec<MonitorInfo>,
    needs_new: bool,
    in_range: bool,
    in_contact: bool,
    last_position: Option<(i32, i32)>,
    last_event_at: Instant,
}

impl WindowsPenBackend {
    pub fn new() -> Result<Self> {
        let monitors = enumerate_monitors()?;
        anyhow::ensure!(!monitors.is_empty(), "Windows reported no active monitors");

        #[cfg(windows)]
        let device = unsafe {
            CreateSyntheticPointerDevice(PT_PEN, 1, POINTER_FEEDBACK_DEFAULT)
                .context("CreateSyntheticPointerDevice failed; requires Windows 10 1709+")?
        };

        tracing::info!("created persistent synthetic pen device");
        for monitor in &monitors {
            tracing::info!(
                "monitor {}: {} at {}:{} {}x{}",
                monitor.id,
                monitor.name,
                monitor.x,
                monitor.y,
                monitor.width,
                monitor.height
            );
        }

        Ok(Self {
            #[cfg(windows)]
            device,
            monitors,
            needs_new: true,
            in_range: false,
            in_contact: false,
            last_position: None,
            last_event_at: Instant::now(),
        })
    }
}

impl PenBackend for WindowsPenBackend {
    fn monitors(&self) -> &[MonitorInfo] {
        &self.monitors
    }

    fn begin_connection(&mut self) {
        self.needs_new = true;
        self.in_range = false;
        self.in_contact = false;
        self.last_position = None;
    }

    fn end_connection(&mut self) -> Result<()> {
        if self.in_contact {
            self.send_pointer(
                self.last_position.unwrap_or((0, 0)),
                POINTER_FLAG_UP,
                0,
                0,
                0,
                0,
            )?;
        }
        self.in_range = false;
        self.in_contact = false;
        self.last_position = None;
        Ok(())
    }

    fn inject(&mut self, frame: &PenFrame) -> Result<()> {
        let mut pointer_flags = if frame.down {
            POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_DOWN
        } else if frame.up {
            POINTER_FLAG_INRANGE | POINTER_FLAG_UP
        } else if frame.in_contact {
            POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_UPDATE
        } else if frame.in_range {
            POINTER_FLAG_INRANGE | POINTER_FLAG_UPDATE
        } else {
            POINTER_FLAG_UPDATE
        };
        if self.needs_new {
            pointer_flags |= POINTER_FLAG_NEW;
        }

        let pressure = if frame.in_contact {
            (frame.pressure as u32 * 1024 / 4096).min(1024)
        } else {
            0
        };
        self.send_pointer(
            (frame.x, frame.y),
            pointer_flags,
            PEN_MASK_PRESSURE | PEN_MASK_TILT_X | PEN_MASK_TILT_Y,
            pressure,
            frame.tilt_x,
            frame.tilt_y,
        )?;

        self.needs_new = false;
        self.in_range = frame.in_range;
        self.in_contact = frame.in_contact;
        if !self.in_range {
            self.needs_new = true;
        }
        self.last_position = Some((frame.x, frame.y));
        self.last_event_at = Instant::now();
        Ok(())
    }

    fn inject_hover_if_idle(&mut self, now: Instant) -> Result<()> {
        if !self.in_range || now.duration_since(self.last_event_at) < Duration::from_millis(50) {
            return Ok(());
        }
        if let Some(position) = self.last_position {
            let mut flags = POINTER_FLAG_INRANGE | POINTER_FLAG_UPDATE;
            if self.needs_new {
                flags |= POINTER_FLAG_NEW;
            }
            self.send_pointer(position, flags, 0, 0, 0, 0)?;
            self.needs_new = false;
        }
        Ok(())
    }
}

impl WindowsPenBackend {
    #[cfg(windows)]
    fn send_pointer(
        &self,
        position: (i32, i32),
        pointer_flags: POINTER_FLAGS,
        pen_mask: u32,
        pressure: u32,
        tilt_x: i32,
        tilt_y: i32,
    ) -> Result<()> {
        let info = POINTER_TYPE_INFO {
            r#type: PT_PEN,
            Anonymous: POINTER_TYPE_INFO_0 {
                penInfo: POINTER_PEN_INFO {
                    pointerInfo: POINTER_INFO {
                        pointerType: PT_PEN,
                        pointerId: 0,
                        pointerFlags: pointer_flags,
                        ptPixelLocation: POINT {
                            x: position.0,
                            y: position.1,
                        },
                        ..Default::default()
                    },
                    penMask: pen_mask,
                    pressure,
                    tiltX: tilt_x,
                    tiltY: tilt_y,
                    ..Default::default()
                },
            },
        };
        unsafe { InjectSyntheticPointerInput(self.device, &[info]) }
            .context("InjectSyntheticPointerInput failed")
    }
}

#[cfg(windows)]
impl Drop for WindowsPenBackend {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroySyntheticPointerDevice(self.device);
        }
    }
}

#[cfg(windows)]
fn enumerate_monitors() -> Result<Vec<MonitorInfo>> {
    let mut monitors = Vec::new();
    let succeeded = unsafe {
        EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(collect_monitor),
            LPARAM(&mut monitors as *mut Vec<MonitorInfo> as isize),
        )
    };
    anyhow::ensure!(succeeded.0 != 0, "EnumDisplayMonitors failed");
    Ok(monitors)
}

#[cfg(windows)]
unsafe extern "system" fn collect_monitor(
    handle: HMONITOR,
    _dc: HDC,
    _rect: *mut windows::Win32::Foundation::RECT,
    data: LPARAM,
) -> BOOL {
    let monitors = &mut *(data.0 as *mut Vec<MonitorInfo>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(handle, &mut info.monitorInfo).0 == 0 {
        return BOOL(1);
    }

    let rect = info.monitorInfo.rcMonitor;
    let name_end = info
        .szDevice
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(info.szDevice.len());
    monitors.push(MonitorInfo {
        id: monitors.len() as u16,
        name: String::from_utf16_lossy(&info.szDevice[..name_end]),
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    });
    BOOL(1)
}

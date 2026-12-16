use crate::{
    config::SmoothingConfig,
    mapping::{MappingConfig, MonitorInfo},
    protocol::{PenEvent, PointerFlags},
    smoothing::OneEuroFilter,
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

pub struct PenInjector {
    #[cfg(windows)]
    device: HSYNTHETICPOINTERDEVICE,
    #[cfg(not(windows))]
    device: (),
    pub mapping: MappingConfig,
    smoothing: SmoothingConfig,
    filter_x: OneEuroFilter,
    filter_y: OneEuroFilter,
    last_timestamp_ms: Option<u32>,
    monitors: Vec<MonitorInfo>,
    prev_in_contact: bool,
    needs_new: bool,
    device_in_range: bool,
    last_position: Option<(i32, i32)>,
    last_event_at: Instant,
}

impl PenInjector {
    pub fn new(mapping: MappingConfig, smoothing: SmoothingConfig) -> Result<Self> {
        let filter_x = OneEuroFilter::new(smoothing.min_cutoff, smoothing.beta);
        let filter_y = OneEuroFilter::new(smoothing.min_cutoff, smoothing.beta);

        #[cfg(windows)]
        {
            let monitors = enumerate_monitors()?;
            anyhow::ensure!(!monitors.is_empty(), "Windows reported no active monitors");

            let device = unsafe {
                CreateSyntheticPointerDevice(PT_PEN, 1, POINTER_FEEDBACK_DEFAULT)
                    .context("CreateSyntheticPointerDevice failed; requires Windows 10 1709+")?
            };
            tracing::info!(
                "created persistent synthetic pen device; smoothing={} min_cutoff={} beta={}",
                smoothing.enabled,
                smoothing.min_cutoff,
                smoothing.beta
            );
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
                device,
                mapping,
                smoothing,
                filter_x,
                filter_y,
                last_timestamp_ms: None,
                monitors,
                prev_in_contact: false,
                needs_new: true,
                device_in_range: false,
                last_position: None,
                last_event_at: Instant::now(),
            })
        }
        #[cfg(not(windows))]
        {
            Ok(Self {
                device: (),
                mapping,
                smoothing,
                filter_x,
                filter_y,
                last_timestamp_ms: None,
                monitors: Vec::new(),
                prev_in_contact: false,
                needs_new: true,
                device_in_range: false,
                last_position: None,
                last_event_at: Instant::now(),
            })
        }
    }

    pub fn monitors(&self) -> &[MonitorInfo] {
        &self.monitors
    }

    pub fn default_preserve_aspect(&self) -> bool {
        self.mapping.preserve_aspect
    }

    pub fn begin_connection(&mut self) {
        self.prev_in_contact = false;
        self.needs_new = true;
        self.device_in_range = false;
        self.last_position = None;
        self.last_timestamp_ms = None;
        self.filter_x.reset();
        self.filter_y.reset();
    }

    pub fn end_connection(&mut self) -> Result<()> {
        #[cfg(windows)]
        if self.prev_in_contact {
            self.send_pointer(
                self.last_position.unwrap_or((0, 0)),
                POINTER_FLAG_UP,
                0,
                0,
                0,
                0,
            )?;
        }
        self.prev_in_contact = false;
        self.device_in_range = false;
        self.last_position = None;
        self.filter_x.reset();
        self.filter_y.reset();
        Ok(())
    }

    pub fn inject(&mut self, event: &PenEvent) -> Result<()> {
        #[cfg(windows)]
        {
            let monitor = self
                .monitors
                .iter()
                .find(|monitor| monitor.id == event.monitor_id)
                .with_context(|| format!("unknown selected monitor id {}", event.monitor_id))?;
            let mapping = if self.mapping.desktop_x == 0
                && self.mapping.desktop_y == 0
                && self.mapping.desktop_w == 1920
                && self.mapping.desktop_h == 1080
            {
                MappingConfig {
                    desktop_x: monitor.x,
                    desktop_y: monitor.y,
                    desktop_w: monitor.width,
                    desktop_h: monitor.height,
                    preserve_aspect: self.mapping.preserve_aspect,
                }
            } else {
                self.mapping
            };

            let flags = PointerFlags(event.pointer_flags);
            let is_down = flags.has(PointerFlags::DOWN);
            let is_up = flags.has(PointerFlags::UP);
            if is_down {
                self.filter_x.reset();
                self.filter_y.reset();
                self.last_timestamp_ms = None;
            }

            let screen_width = event.screen_width.max(1);
            let screen_height = event.screen_height.max(1);
            let raw_x = (event.x as f64 / screen_width as f64).clamp(0.0, 1.0);
            let raw_y = (event.y as f64 / screen_height as f64).clamp(0.0, 1.0);
            let elapsed_ms = self
                .last_timestamp_ms
                .map(|last| event.timestamp_ms.wrapping_sub(last).clamp(1, 100))
                .unwrap_or(16);
            self.last_timestamp_ms = Some(event.timestamp_ms);

            let (x, y) = if self.smoothing.enabled {
                let dt = elapsed_ms as f64 / 1000.0;
                (
                    self.filter_x.filter(raw_x, dt),
                    self.filter_y.filter(raw_y, dt),
                )
            } else {
                (raw_x, raw_y)
            };
            let position = mapping.map_normalized(
                x,
                y,
                screen_width as f64 / screen_height as f64,
                event.preserve_aspect,
            );

            let mut pointer_flags = if is_down {
                POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_DOWN
            } else if is_up {
                POINTER_FLAG_INRANGE | POINTER_FLAG_UP
            } else if flags.has(PointerFlags::CONTACT) {
                POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_UPDATE
            } else if flags.has(PointerFlags::INRANGE) {
                POINTER_FLAG_INRANGE | POINTER_FLAG_UPDATE
            } else {
                POINTER_FLAG_UPDATE
            };
            if self.needs_new {
                pointer_flags |= POINTER_FLAG_NEW;
            }

            let pressure = if flags.has(PointerFlags::CONTACT) {
                (event.pressure as u32 * 1024 / 4096).min(1024)
            } else {
                0
            };
            self.send_pointer(
                position,
                pointer_flags,
                PEN_MASK_PRESSURE | PEN_MASK_TILT_X | PEN_MASK_TILT_Y,
                pressure,
                (event.tilt_x as i32).clamp(-90, 90),
                (event.tilt_y as i32).clamp(-90, 90),
            )?;

            self.needs_new = false;
            self.prev_in_contact = flags.has(PointerFlags::CONTACT) && !is_up;
            self.device_in_range = flags.has(PointerFlags::INRANGE);
            if !self.device_in_range {
                self.needs_new = true;
            }
            self.last_position = Some(position);
            self.last_event_at = Instant::now();
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = event;
            Ok(())
        }
    }

    pub fn inject_hover_if_idle(&mut self, now: Instant) -> Result<()> {
        #[cfg(windows)]
        {
            if !self.device_in_range
                || now.duration_since(self.last_event_at) < Duration::from_millis(50)
            {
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
        #[cfg(not(windows))]
        {
            let _ = now;
            Ok(())
        }
    }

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

#[cfg(windows)]
impl Drop for PenInjector {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroySyntheticPointerDevice(self.device);
        }
    }
}

use crate::{
    config::SmoothingConfig,
    mapping::{MappingConfig, MonitorInfo},
    protocol::{PenEvent, PointerFlags},
    smoothing::OneEuroFilter,
};
use anyhow::Result;
use std::time::Instant;

/// Backend-agnostic description of one pen sample, already mapped from
/// tablet-normalized coordinates to desktop pixel coordinates.
#[derive(Debug, Clone, Copy)]
pub struct PenFrame {
    pub x: i32,
    pub y: i32,
    /// Tip is touching the surface (button down or drawing).
    #[allow(dead_code)] // read only by the Windows backend
    pub in_contact: bool,
    /// Button-down transition (first sample of a stroke).
    pub down: bool,
    /// Button-up transition (last sample of a stroke).
    pub up: bool,
    /// Pen is within hover range of the digitizer.
    pub in_range: bool,
    /// Wire pressure, 0-4096.
    pub pressure: u16,
    pub tilt_x: i32,
    pub tilt_y: i32,
    /// Button bits: 1 = primary (barrel), 2 = secondary.
    #[allow(dead_code)] // read only by the Linux backend (uinput stylus buttons)
    pub buttons: u8,
}

/// Platform-specific pen injection backend (Windows synthetic pointer
/// device, Linux uinput virtual tablet, ...).
pub trait PenBackend {
    /// Monitors reported to the Android client in the handshake message.
    fn monitors(&self) -> &[MonitorInfo];

    /// Called when a client connects, before any events.
    fn begin_connection(&mut self);

    /// Called after a client disconnects; backends should release any
    /// half-finished stroke.
    fn end_connection(&mut self) -> Result<()>;

    fn inject(&mut self, frame: &PenFrame) -> Result<()>;

    /// Re-send the last hover position while the pen is in range but idle.
    fn inject_hover_if_idle(&mut self, now: Instant) -> Result<()>;
}

pub struct PenInjector {
    backend: Box<dyn PenBackend>,
    mapping: MappingConfig,
    smoothing: SmoothingConfig,
    filter_x: OneEuroFilter,
    filter_y: OneEuroFilter,
    last_timestamp_ms: Option<u32>,
}

impl PenInjector {
    pub fn new(
        backend: Box<dyn PenBackend>,
        mapping: MappingConfig,
        smoothing: SmoothingConfig,
    ) -> Self {
        Self {
            backend,
            mapping,
            smoothing,
            filter_x: OneEuroFilter::new(smoothing.min_cutoff, smoothing.beta),
            filter_y: OneEuroFilter::new(smoothing.min_cutoff, smoothing.beta),
            last_timestamp_ms: None,
        }
    }

    pub fn monitors(&self) -> &[MonitorInfo] {
        self.backend.monitors()
    }

    pub fn default_preserve_aspect(&self) -> bool {
        self.mapping.preserve_aspect
    }

    pub fn begin_connection(&mut self) {
        self.backend.begin_connection();
        self.last_timestamp_ms = None;
        self.filter_x.reset();
        self.filter_y.reset();
    }

    pub fn end_connection(&mut self) -> Result<()> {
        self.backend.end_connection()?;
        self.last_timestamp_ms = None;
        self.filter_x.reset();
        self.filter_y.reset();
        Ok(())
    }

    pub fn inject(&mut self, event: &PenEvent) -> Result<()> {
        let monitor = self
            .backend
            .monitors()
            .iter()
            .find(|monitor| monitor.id == event.monitor_id)
            .ok_or_else(|| anyhow::anyhow!("unknown selected monitor id {}", event.monitor_id))?;

        // A mapping of exactly 0,0,1920,1080 is treated as "use the selected
        // monitor's bounds" (the config default cannot otherwise be expressed).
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
        let (px, py) = mapping.map_normalized(
            x,
            y,
            screen_width as f64 / screen_height as f64,
            event.preserve_aspect,
        );

        self.backend.inject(&PenFrame {
            x: px,
            y: py,
            in_contact: flags.has(PointerFlags::CONTACT) && !flags.has(PointerFlags::UP),
            down: is_down,
            up: flags.has(PointerFlags::UP),
            in_range: flags.has(PointerFlags::INRANGE),
            pressure: event.pressure,
            tilt_x: (event.tilt_x as i32).clamp(-90, 90),
            tilt_y: (event.tilt_y as i32).clamp(-90, 90),
            buttons: event.buttons,
        })
    }

    pub fn inject_hover_if_idle(&mut self, now: Instant) -> Result<()> {
        self.backend.inject_hover_if_idle(now)
    }
}

pub fn create_backend(mapping: MappingConfig) -> Result<Box<dyn PenBackend>> {
    #[cfg(windows)]
    {
        let _ = mapping;
        Ok(Box::new(crate::win_pen::WindowsPenBackend::new()?))
    }
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(crate::linux_pen::LinuxPenBackend::new(mapping)?))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = mapping;
        anyhow::bail!("no pen injection backend for this platform");
    }
}

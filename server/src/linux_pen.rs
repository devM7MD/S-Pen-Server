use crate::{
    mapping::{MappingConfig, MonitorInfo},
    pen::{PenBackend, PenFrame},
};
use anyhow::{Context, Result};
use evdev::uinput::VirtualDevice;
use evdev::{AbsInfo, AbsoluteAxisCode, AttributeSet, EventType, InputEvent, KeyCode};
use serde::Deserialize;
use std::time::{Duration, Instant};

const MAX_TILT: i32 = 90;
const PRESSURE_MAX: i32 = 1023;

/// Linux backend: a uinput virtual tablet device. libinput (both X11 and
/// Wayland) turns `BTN_TOOL_PEN` + `ABS_PRESSURE` + `ABS_TILT_X/Y` into full
/// tablet tool events carrying pressure and tilt; XTest-style pointer
/// emulation cannot carry those axes.
///
/// libinput maps the tablet's ABS_X/Y range onto the full logical desktop, so
/// the backend converts desktop pixels back into a normalized range over the
/// whole desktop before emitting. The monitor list comes from Hyprland when
/// available (so the Android client can pick a physical monitor) and falls
/// back to a single virtual display built from `[mapping]`.
pub struct LinuxPenBackend {
    device: VirtualDevice,
    monitors: Vec<MonitorInfo>,
    /// Bounding box of the whole logical desktop (x, y, w, h); libinput
    /// stretches the tablet area over exactly this rectangle.
    desktop: (i32, i32, i32, i32),
    in_range: bool,
    in_contact: bool,
    last_position: Option<(i32, i32)>,
    last_event_at: Instant,
}

/// Standard tablet tablet-area resolution used by most pen digitizers.
const TABLET_MAX: i32 = 32767;

/// Axis resolution (units per 10 mm) reported to libinput for ABS_X/ABS_Y.
/// libinput ignores tablets whose axes report resolution 0.
const TABLET_RESOLUTION: i32 = 3277;

impl LinuxPenBackend {
    pub fn new(mapping: MappingConfig) -> Result<Self> {
        // Prefer Hyprland's real monitors so the Android client can select a
        // physical one; fall back to a single virtual display from [mapping].
        let (monitors, source) = match hyprland_monitors() {
            Some(monitors) => (monitors, "hyprland"),
            None => (
                vec![MonitorInfo {
                    id: 0,
                    name: "RustyPen virtual display".to_string(),
                    x: mapping.desktop_x,
                    y: mapping.desktop_y,
                    width: mapping.desktop_w,
                    height: mapping.desktop_h,
                }],
                "config mapping",
            ),
        };
        let desktop = union_bounds(&monitors);

        let mut keys = AttributeSet::<KeyCode>::new();
        for code in [
            KeyCode::BTN_TOOL_PEN,
            KeyCode::BTN_TOOL_RUBBER,
            KeyCode::BTN_TOUCH,
            KeyCode::BTN_STYLUS,
            KeyCode::BTN_STYLUS2,
        ] {
            keys.insert(code);
        }

        let device = VirtualDevice::builder()
            .context("failed to open /dev/uinput (run as root or add a udev rule)")?
            .name(b"RustyPen S Pen")
            .with_keys(&keys)
            .context("failed to declare key bits on the virtual device")?
            // libinput rejects tablets without per-axis resolution; 3277 units
            // per 10 mm makes the 0..32767 range a plausible ~100 mm tablet.
            .with_absolute_axis(&abs_setup(
                AbsoluteAxisCode::ABS_X,
                0,
                TABLET_MAX,
                TABLET_RESOLUTION,
            ))?
            .with_absolute_axis(&abs_setup(
                AbsoluteAxisCode::ABS_Y,
                0,
                TABLET_MAX,
                TABLET_RESOLUTION,
            ))?
            .with_absolute_axis(&abs_setup(
                AbsoluteAxisCode::ABS_PRESSURE,
                0,
                PRESSURE_MAX,
                0,
            ))?
            .with_absolute_axis(&abs_setup(
                AbsoluteAxisCode::ABS_TILT_X,
                -MAX_TILT,
                MAX_TILT,
                0,
            ))?
            .with_absolute_axis(&abs_setup(
                AbsoluteAxisCode::ABS_TILT_Y,
                -MAX_TILT,
                MAX_TILT,
                0,
            ))?
            .build()
            .context("failed to create the uinput virtual tablet")?;

        tracing::info!(
            "created uinput virtual tablet; {} monitor(s) from {}: {}",
            monitors.len(),
            source,
            monitors
                .iter()
                .map(|m| format!("{} ({}x{} at {}:{})", m.name, m.width, m.height, m.x, m.y))
                .collect::<Vec<_>>()
                .join(", ")
        );

        Ok(Self {
            device,
            monitors,
            desktop,
            in_range: false,
            in_contact: false,
            last_position: None,
            last_event_at: Instant::now(),
        })
    }

    /// Convert a desktop-logical pixel position into the tablet's normalized
    /// ABS space, which libinput stretches over the whole logical desktop
    /// (the union of all monitors).
    fn to_abs(&self, position: (i32, i32)) -> (i32, i32) {
        let (dx, dy, dw, dh) = self.desktop;
        let nx = ((position.0 - dx) as f64 / dw.max(1) as f64).clamp(0.0, 1.0);
        let ny = ((position.1 - dy) as f64 / dh.max(1) as f64).clamp(0.0, 1.0);
        (
            (nx * TABLET_MAX as f64).round() as i32,
            (ny * TABLET_MAX as f64).round() as i32,
        )
    }

    /// Emit one SYN frame with position, tilt, pressure and button state.
    fn emit_frame(&mut self, frame: &PenFrame) -> Result<()> {
        let (x, y) = self.to_abs((frame.x, frame.y));
        let pressure = if self.in_contact {
            (frame.pressure as i32 * PRESSURE_MAX / 4096).clamp(1, PRESSURE_MAX)
        } else {
            0
        };

        let events = vec![
            key(KeyCode::BTN_TOOL_PEN, self.in_range),
            key(KeyCode::BTN_TOUCH, self.in_contact),
            key(KeyCode::BTN_STYLUS, frame.buttons & 1 != 0),
            key(KeyCode::BTN_STYLUS2, frame.buttons & 2 != 0),
            abs(AbsoluteAxisCode::ABS_X, x),
            abs(AbsoluteAxisCode::ABS_Y, y),
            abs(AbsoluteAxisCode::ABS_PRESSURE, pressure),
            abs(AbsoluteAxisCode::ABS_TILT_X, frame.tilt_x),
            abs(AbsoluteAxisCode::ABS_TILT_Y, frame.tilt_y),
        ];
        // VirtualDevice::emit appends SYN_REPORT.
        self.device
            .emit(&events)
            .context("failed to emit pen frame to the virtual tablet")
    }
}

impl PenBackend for LinuxPenBackend {
    fn monitors(&self) -> &[MonitorInfo] {
        &self.monitors
    }

    fn begin_connection(&mut self) {
        self.in_range = false;
        self.in_contact = false;
        self.last_position = None;
    }

    fn end_connection(&mut self) -> Result<()> {
        // Release a half-finished stroke if the client dropped mid-draw.
        if self.in_range || self.in_contact {
            self.in_range = false;
            self.in_contact = false;
            let events = vec![
                key(KeyCode::BTN_TOOL_PEN, false),
                key(KeyCode::BTN_TOUCH, false),
                key(KeyCode::BTN_STYLUS, false),
                key(KeyCode::BTN_STYLUS2, false),
            ];
            self.device
                .emit(&events)
                .context("failed to reset the virtual tablet state")?;
        }
        self.last_position = None;
        Ok(())
    }

    fn inject(&mut self, frame: &PenFrame) -> Result<()> {
        // Track proximity/contact transitions across events.
        if !frame.in_range {
            self.in_range = false;
            self.in_contact = false;
        } else {
            self.in_range = true;
            if frame.down {
                self.in_contact = true;
            } else if frame.up {
                self.in_contact = false;
            }
        }

        self.emit_frame(frame)?;
        self.last_position = Some((frame.x, frame.y));
        self.last_event_at = Instant::now();
        Ok(())
    }

    fn inject_hover_if_idle(&mut self, now: Instant) -> Result<()> {
        if !self.in_range
            || self.in_contact
            || now.duration_since(self.last_event_at) < Duration::from_millis(50)
        {
            return Ok(());
        }
        if let Some(position) = self.last_position {
            let frame = PenFrame {
                x: position.0,
                y: position.1,
                in_contact: false,
                down: false,
                up: false,
                in_range: true,
                pressure: 0,
                tilt_x: 0,
                tilt_y: 0,
                buttons: 0,
            };
            self.emit_frame(&frame)?;
            self.last_event_at = now;
        }
        Ok(())
    }
}

fn abs_setup(code: AbsoluteAxisCode, min: i32, max: i32, resolution: i32) -> evdev::UinputAbsSetup {
    evdev::UinputAbsSetup::new(code, AbsInfo::new(0, min, max, 0, 0, resolution))
}

fn key(code: KeyCode, pressed: bool) -> InputEvent {
    InputEvent::new(EventType::KEY.0, code.0, i32::from(pressed))
}

fn abs(code: AbsoluteAxisCode, value: i32) -> InputEvent {
    InputEvent::new(EventType::ABSOLUTE.0, code.0, value)
}

/// One monitor entry from `hyprctl -j monitors all`. Width/height are mode
/// pixels; the logical size is the mode size divided by the scale factor.
#[derive(Deserialize)]
struct HyprlandMonitor {
    #[serde(default)]
    name: String,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default)]
    width: i32,
    #[serde(default)]
    height: i32,
    #[serde(default)]
    scale: f64,
}

/// Enumerate monitors from the running Hyprland session. Returns `None` when
/// no session is detected or `hyprctl` fails, so the backend falls back to a
/// single virtual display derived from `[mapping]`.
fn hyprland_monitors() -> Option<Vec<MonitorInfo>> {
    std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let out = std::process::Command::new("hyprctl")
        .args(["-j", "monitors", "all"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let raw: Vec<HyprlandMonitor> = serde_json::from_slice(&out.stdout).ok()?;
    let monitors: Vec<MonitorInfo> = raw
        .into_iter()
        .filter(|m| m.width > 0 && m.height > 0)
        .enumerate()
        .map(|(id, m)| {
            let scale = if m.scale > 0.0 { m.scale } else { 1.0 };
            MonitorInfo {
                id: id as u16,
                name: m.name,
                x: m.x,
                y: m.y,
                width: (m.width as f64 / scale).round() as i32,
                height: (m.height as f64 / scale).round() as i32,
            }
        })
        .collect();
    if monitors.is_empty() {
        None
    } else {
        Some(monitors)
    }
}

/// Union bounding box (x, y, w, h) of all monitors — the logical desktop
/// that libinput stretches the tablet area over.
fn union_bounds(monitors: &[MonitorInfo]) -> (i32, i32, i32, i32) {
    let x0 = monitors.iter().map(|m| m.x).min().unwrap_or(0);
    let y0 = monitors.iter().map(|m| m.y).min().unwrap_or(0);
    let x1 = monitors.iter().map(|m| m.x + m.width).max().unwrap_or(0);
    let y1 = monitors.iter().map(|m| m.y + m.height).max().unwrap_or(0);
    (x0, y0, (x1 - x0).max(1), (y1 - y0).max(1))
}

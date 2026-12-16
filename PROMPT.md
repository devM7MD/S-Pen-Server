# Project: RustyPen — Open-Source S Pen → Windows Pen Input Bridge

## Overview
Build a low-latency, open-source replacement for VirtualTablet's USB mode, 
targeting Samsung S Pen (and any Android stylus) → Windows PC.

The user draws on their Android tablet with an S Pen. Events are streamed 
over USB (via ADB reverse tunnel) to a Rust server on Windows, which injects 
them as **real pen input** (with pressure + tilt) into Windows apps like 
Krita, Xournal++, OneNote, and PDF readers.

**Hard constraints:**
- Must work over USB (ADB tunnel), NOT Wi-Fi (latency must be < 10ms)
- Must support **pressure** (S Pen: 0–4096) and **tilt**
- Must filter **only stylus events** (palm rejection)
- Must work with WinTab/Windows Ink apps (pen input, not mouse)
- Target OS for server: **Windows 10/11**
- Target OS for app: **Android 8+**

---

## Architecture

```
┌─────────────────────┐   ADB reverse    ┌──────────────────────┐   InjectSynthetic  ┌──────────┐
│  Android App        │   tcp:47474      │  Rust Server (Win)   │   PointerInput     │ Windows  │
│  (Kotlin)           │ ───────────────▶ │  (tokio + windows)   │ ─────────────────▶ │ Apps     │
│  - Capture S Pen    │   over USB       │  - Parse protocol    │                    │          │
│  - Filter stylus     │                  │  - Map coords        │                    │          │
│  - Pack binary      │                  │  - Inject pen events │                    │          │
└─────────────────────┘                  └──────────────────────┘                    └──────────┘
```

**Setup command (user runs once):**
```bash
adb reverse tcp:47474 tcp:47474
```
This makes `localhost:47474` on the Android device route to `localhost:47474` 
on the Windows PC over the USB cable.

---

## Wire Protocol (fixed 24 bytes, little-endian)

```
Offset  Size  Field             Notes
------  ----  ----------------  -------------------------------------
0       2     magic             u16 = 0x5053 ('SP' little-endian)
2       1     version           u8 = 1
3       1     event_type        u8: 1=pen_event, 2=config, 3=ping, 4=pong
4       4     timestamp_ms      u32 — ms since app start
8       2     x                 u16 — tablet pixels (0..screen_width)
10      2     y                 u16 — tablet pixels (0..screen_height)
12      2     pressure          u16 — 0..4096 (raw S Pen)
14      1     tilt_x            i8  — -90..90 degrees
15      1     tilt_y            i8  — -90..90 degrees
16      1     buttons           u8  — bit0=primary, bit1=secondary
17      1     pointer_flags     u8  — bit0=in_range, bit1=contact, bit2=down, bit3=up
18      2     screen_width      u16 — tablet display width in px
20      2     screen_height     u16 — tablet display height in px
22      2     monitor_id        u16 — zero-based Windows monitor selected in the app
------  ----  ----------------  -------------------------------------
TOTAL:  24 bytes
```

The Android app should send the tablet's `screen_width`/`screen_height` in 
**every** event so the server can recompute the mapping if the user rotates 
the screen or the app is redrawn.

On each TCP connection, the server first sends one newline-terminated JSON 
message containing the detected Windows monitors:
`{"type":"monitors","monitors":[{"id":0,"name":"\\\\.\\DISPLAY1","x":0,"y":0,"width":1920,"height":1080}]}`
The Android app must read this message before sending event packets. Monitor 
IDs are the `monitor_id` field in every pen event.

---

## Component 1: Android App (Kotlin)

**Package name:** `com.rustypen.app`
**Min SDK:** 26 (Android 8)
**Permissions:** INTERNET (for TCP), FOREGROUND_SERVICE

### Files to generate:

**`MainActivity.kt`**
- Full-screen immersive mode (hide system bars)
- Lock the capture UI to landscape
- Monitor selector populated from the connected server's monitor list
- A `PenView` (custom View) fills the screen
- Button to start/stop the service
- Status text showing connection state (Disconnected / Connecting / Connected)
- Reads saved settings: target host/port (default `127.0.0.1:47474`)

**`PenView.kt`** (custom View)
- Override `onTouchEvent(MotionEvent)`
- **Only process** events where `getToolType(0) == MotionEvent.TOOL_TYPE_STYLUS`
- **Reject all finger touches** (palm rejection) — but DO NOT call `super` 
  on finger events so the system doesn't scroll/zoom
- On stylus events, iterate over **historical points** using 
  `motionEvent.historySize` and `getHistoricalX(i)` / `getHistoricalY(i)` / 
  `getHistoricalPressure(i)` — this is critical for smooth high-frequency capture
- Extract:
  - `x = getX(i)`, `y = getY(i)`
  - `pressure = (getPressure(i) * 4096).toInt().coerceIn(0, 4096)`
  - `tilt` from `getAxisValue(MotionEvent.AXIS_TILT, i)` and 
    `getAxisValue(MotionEvent.AXIS_ORIENTATION, i)`
  - **Convert spherical tilt to cartesian** (see formula below)
  - `buttons` from `getButtonState()` (BUTTON_STYLUS_PRIMARY, BUTTON_STYLUS_SECONDARY)
  - `pointer_flags` based on action:
    - `ACTION_DOWN` → in_range | contact | down
    - `ACTION_MOVE` → in_range | contact
    - `ACTION_UP` → in_range | up
    - `ACTION_HOVER_ENTER` / `ACTION_HOVER_MOVE` → in_range
    - `ACTION_HOVER_EXIT` → 0

**Tilt conversion (spherical → cartesian):**
```
tilt_rad  = getAxisValue(AXIS_TILT)     // 0..π/2 radians
ori_rad   = getAxisValue(AXIS_ORIENTATION)  // 0..2π radians
tilt_x_deg = (tilt_rad * cos(ori_rad) * 180 / π).toInt().coerceIn(-90, 90)
tilt_y_deg = (tilt_rad * sin(ori_rad) * 180 / π).toInt().coerceIn(-90, 90)
```

**`PenProtocol.kt`**
- Data class `PenEvent(...)`
- `fun encode(event: PenEvent): ByteArray` — pack 24 bytes as per spec
- Use `ByteBuffer.order(ByteOrder.LITTLE_ENDIAN)`

**`PenTcpClient.kt`**
- Runs on a background thread (`CoroutineScope(Dispatchers.IO)`)
- Connects to `127.0.0.1:47474` (localhost — ADB reverse handles the rest)
- Auto-reconnect with 500ms backoff if connection drops
- `fun send(event: PenEvent)` — encode + write to socket + flush
- Should use `TCP_NODELAY` (disable Nagle's algorithm) for latency
- Buffer: use a single reusable ByteArray(24) and write it directly

**`PenService.kt`** (foreground service)
- Keeps the TCP connection alive when the screen is active
- Notification: "RustyPen connected" / "RustyPen disconnected"
- Handles reconnection logic
- Optional: listens for `CONFIGURATION_CHANGED` broadcasts to log screen 
  orientation changes

**`res/layout/activity_main.xml`**
- Minimal UI: PenView on top, small status bar at bottom (or overlay)

**`AndroidManifest.xml`**
- Foreground service permission
- Declare MainActivity as launcher

---

## Component 2: Rust Server (Windows)

**Binary name:** `rustypen-server`
**Edition:** 2021
**Target:** `x86_64-pc-windows-msvc`

### `Cargo.toml`
```toml
[package]
name = "rustypen-server"
version = "0.1.0"
edition = "2021"

[dependencies]
tokio = { version = "1", features = ["full"] }
anyhow = "1"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
clap = { version = "4", features = ["derive"] }
serde = { version = "1", features = ["derive"] }
toml = "0.8"

[target.'cfg(windows)'.dependencies]
windows = { version = "0.58", features = [
    "Win32_UI_Input_Pointer",
    "Win32_UI_Input_Pointer_InputInject",
    "Win32_UI_WindowsAndMessaging",
    "Win32_Foundation",
    "Win32_Graphics_Gdi",
    "Win32_System_LibraryLoader",
    "Win32_System_Threading",
    "Win32_UI_Input_KeyboardAndMouse",
] }
```

### Files to generate:

**`src/main.rs`**
- Parse CLI args with `clap`:
  - `--port <u16>` (default 47474)
  - `--config <path>` (optional TOML config)
  - `--verbose`
- Initialize tracing
- Create the synthetic pen device (once)
- Bind TCP listener on `0.0.0.0:<port>`
- Loop: accept connection → spawn task to read 24-byte packets
- On each packet: validate magic + version, parse, call `inject_pen(event)`

**`src/protocol.rs`**
- `#[derive(Debug, Clone, Copy)] pub struct PenEvent { ... }` matching the wire spec
- `pub fn parse(buf: &[u8; 24]) -> Option<PenEvent>`
  - Verify `magic == 0x5053`, `version == 1`, `event_type == 1`
- `#[derive(Debug, Clone, Copy)] pub enum PointerFlags { ... }` (bitflags)

**`src/win_pen.rs`** — THE CORE MODULE

This is the trickiest part. Use the modern 
**`InjectSyntheticPointerInput`** API (Windows 10 1709+):

```rust
use windows::Win32::UI::Input::Pointer::{
    CreateSyntheticPointerDevice,
    InjectSyntheticPointerInput,
    DestroySyntheticPointerDevice,
    POINTER_INPUT_TYPE, PT_PEN,
    POINTER_TYPE_INFO, POINTER_TYPE_INFO_0,
    POINTER_PEN_INFO,
    POINTER_INFO,
    POINTER_FLAGS,
    POINTER_FLAG_INRANGE,
    POINTER_FLAG_INCONTACT,
    POINTER_FLAG_DOWN,
    POINTER_FLAG_UPDATE,
    POINTER_FLAG_UP,
    POINTER_FLAG_NEW,
    PEN_MASK_PRESSURE,
    PEN_MASK_TILT_X,
    PEN_MASK_TILT_Y,
    PEN_MASK_ROTATION,
    POINTER_FEEDBACK_DEFAULT,
    HSYNTHETICPOINTERDEVICE,
};
use windows::Win32::Foundation::POINT;
```

**Structure:**
```rust
pub struct PenInjector {
    device: HSYNTHETICPOINTERDEVICE,
    // mapping config
    desktop_x: i32,
    desktop_y: i32,
    desktop_w: i32,
    desktop_h: i32,
    prev_in_contact: bool,
}

impl PenInjector {
    pub fn new(mapping: &MappingConfig) -> anyhow::Result<Self> {
        // Get desktop dimensions using GetSystemMetrics(SM_XVIRTUALSCREEN, 
        // SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN)
        let device = unsafe {
            CreateSyntheticPointerDevice(PT_PEN, 1, POINTER_FEEDBACK_DEFAULT)?
        };
        Ok(Self { device, ... })
    }

    pub fn inject(&mut self, event: &PenEvent) -> anyhow::Result<()> {
        // 1. Map (x,y) from tablet space to desktop space
        //    desktop_x_new = config.desktop_x + 
        //        (event.x as f32 / event.screen_width as f32) * config.desktop_w
        //    desktop_y_new = config.desktop_y + 
        //        (event.y as f32 / event.screen_height as f32) * config.desktop_h
        //
        // 2. Scale pressure from 0..4096 to 0..1024:
        //    pressure = (event.pressure as u32 * 1024 / 4096).min(1024) as u32
        //
        // 3. Determine POINTER_FLAGS:
        //    - If event.flags & DOWN: 
        //        POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_DOWN | POINTER_FLAG_NEW
        //    - If event.flags & UP: 
        //        POINTER_FLAG_UP
        //    - If event.flags & CONTACT (and prev was in_contact):
        //        POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_UPDATE
        //    - If event.flags & IN_RANGE only (hover):
        //        POINTER_FLAG_INRANGE | POINTER_FLAG_UPDATE
        //
        // 4. Build POINTER_TYPE_INFO:
        //    r#type: PT_PEN,
        //    penInfo: POINTER_PEN_INFO {
        //        pointerInfo: POINTER_INFO {
        //            pointerType: PT_PEN,
        //            pointerId: 0,
        //            pointerFlags: flags,
        //            ptPixelLocation: POINT { x: mapped_x, y: mapped_y },
        //            ..Default::default()
        //        },
        //        penMask: PEN_MASK_PRESSURE | PEN_MASK_TILT_X | PEN_MASK_TILT_Y,
        //        pressure,
        //        tiltX: event.tilt_x as i32,
        //        tiltY: event.tilt_y as i32,
        //        ..Default::default()
        //    }
        //
        // 5. Call InjectSyntheticPointerInput(self.device, &info, 1)
        //    If it fails, log the error and continue (don't crash)
        //
        // 6. Update self.prev_in_contact
    }
}

impl Drop for PenInjector {
    fn drop(&mut self) {
        unsafe { let _ = DestroySyntheticPointerDevice(self.device); }
    }
}
```

**Important:** use `..Default::default()` liberally — many fields in 
`POINTER_INFO` and `POINTER_PEN_INFO` can be zero/default.

**`src/mapping.rs`**
- `#[derive(Serialize, Deserialize, Clone, Copy)] pub struct MappingConfig`
- Fields: `desktop_x, desktop_y, desktop_w, desktop_h` 
  (the rectangle on the desktop to map to)
- Default: full virtual screen
- `pub fn map(&self, x: u16, y: u16, sw: u16, sh: u16) -> (i32, i32)`

**`src/config.rs`**
- Load/save TOML config file at `%APPDATA%/RustyPen/config.toml`
- Schema:
```toml
[mapping]
desktop_x = 0
desktop_y = 0
desktop_w = 1920
desktop_h = 1080
```

---

## Component 3: Setup Scripts

**`scripts/setup-adb.ps1`** (PowerShell)
- Checks if `adb` is on PATH (if not, prints instructions to install 
  platform-tools)
- Lists connected devices (`adb devices`)
- Runs `adb reverse tcp:47474 tcp:47474` on the first device
- Prints "Ready! Start RustyPen Server and connect the Android app."

**`scripts/run-all.ps1`**
- Starts `rustypen-server.exe`
- Runs `setup-adb.ps1`
- Prints instructions: "Now open the RustyPen app on your tablet"

---

## File Structure

```
rustypen/
├── android/
│   ├── app/
│   │   ├── build.gradle.kts
│   │   └── src/main/
│   │       ├── AndroidManifest.xml
│   │       ├── java/com/rustypen/app/
│   │       │   ├── MainActivity.kt
│   │       │   ├── PenView.kt
│   │       │   ├── PenService.kt
│   │       │   ├── PenTcpClient.kt
│   │       │   └── PenProtocol.kt
│   │       └── res/
│   │           ├── layout/activity_main.xml
│   │           └── values/strings.xml
│   ├── build.gradle.kts
│   └── settings.gradle.kts
├── server/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs
│       ├── protocol.rs
│       ├── win_pen.rs
│       ├── mapping.rs
│       └── config.rs
├── scripts/
│   ├── setup-adb.ps1
│   └── run-all.ps1
└── README.md
```

---

## Implementation Order (do in this sequence)

1. `server/src/protocol.rs` + unit tests (round-trip encode/decode with fake bytes)
2. `server/src/mapping.rs` + unit tests (coordinate math)
3. `server/src/config.rs`
4. `server/src/win_pen.rs` — **test manually** by calling it with hardcoded 
   events from `main.rs` before adding TCP
5. `server/src/main.rs` — TCP listener + wire it all up
6. Android `PenProtocol.kt` (encode)
7. Android `PenView.kt` — capture events, log them to Logcat first
8. Android `PenTcpClient.kt` — connect + send
9. Android `MainActivity.kt` + `PenService.kt`
10. Scripts + README

---

## Testing Checklist

- [ ] Server parses a hardcoded 24-byte buffer without error
- [ ] `win_pen::inject` draws a visible stroke in **Krita** with variable 
      pressure (test by hardcoding a sine-wave pressure series)
- [ ] `win_pen::inject` draws in **Xournal++** and **Edge (PDF annotation)**
- [ ] Android app connects to `127.0.0.1:47474` and shows "Connected"
- [ ] Draw on tablet → cursor moves on PC with **< 10ms latency** 
      (measure by side-by-side video)
- [ ] Pressure varies visibly with S Pen pressure in Krita
- [ ] Tilt affects brush size in Krita (enable tilt-to-size)
- [ ] Touching the screen with fingers does **nothing** (palm rejection works)
- [ ] Unplugging the USB cable triggers auto-reconnect
- [ ] Rotating the tablet while connected still maps correctly

---

## Known Gotchas (Copilot: handle these in code)

1. **`CreateSyntheticPointerDevice` fails on Win 7/8** → check and print a 
   clear error. Require Windows 10 1709+.
2. **`InjectSyntheticPointerInput` needs a fresh `POINTER_FLAG_NEW` on the 
   first event after idle** — track connection state and reset flags.
3. **`pressure` must be `u32` in `POINTER_PEN_INFO`** — scale 0..4096 → 0..1024.
4. **`tiltX`/`tiltY` are `i32` in degrees, range -90..90** — clamp them.
5. **The `pointerId` can stay 0** since we only have one stylus.
6. **Nagle's algorithm must be disabled** on the Android TCP socket 
   (`socket.tcpNoDelay = true` or `setTcpNoDelay(true)`).
7. **Do not use `SendInput` with `INPUT_POINTER`** — the modern API 
   (`InjectSyntheticPointerInput`) is what works reliably for pen input.
8. **Historical points on Android** are essential — `getHistoricalX/Y/Pressure` 
   for each index from 0 to `historySize-1`. Without this, drawing feels choppy.
9. **Byte order** is little-endian on both sides — Java's `ByteBuffer` and 
   Rust's `u16::from_le_bytes` handle this.
10. **Android: use `getAxisValue(AXIS_TILT, pointerIndex)`** — the overload 
    with `pointerIndex` is critical since we may receive multiple pointers 
    (even if we filter to stylus only).
11. **Don't swallow `ACTION_HOVER_*`** if you want the cursor to show a 
    "pen in range" indicator on the PC — but also don't move the cursor on 
    pure hover if you don't want to. User can configure this.
12. **`adb reverse` must be re-run** after unplugging the USB cable. The 
    server should detect connection drops and print a warning telling the 
    user to re-run the setup script.

---

## Acceptance Criteria for MVP

A user with a Samsung tablet and Windows 10 PC should be able to:
1. Enable USB Debugging, plug in the USB cable
2. Run `scripts/run-all.ps1`
3. Open the RustyPen app on the tablet, tap "Start"
4. Open Krita on the PC, pick a pressure-sensitive brush
5. Draw on the tablet → see the stroke on the PC with **working pressure**
6. Write on a PDF in Edge/Xournal++ → works like a real Wacom tablet

**Not required for MVP (leave for V2):**
- Custom UI for mapping configuration (use config.toml)
- Tray icon
- Auto-launch
- Kernel-mode HID driver (use `InjectSyntheticPointerInput` for now)
- Rotation auto-detection (send screen_width/height every event, let server 
  recompute)
- Filtering/smoothing (raw events only)

---

## README.md

Write a clear README with:
- What it is (1 paragraph)
- Prerequisites (Android Studio for app, Rust toolchain for server, 
  ADB platform-tools)
- Build instructions for both components
- Run instructions (with screenshots placeholder)
- Troubleshooting (USB Debugging not enabled, adb not found, device not 
  showing in adb devices, pen not drawing in specific apps)
- How the protocol works (link to the spec above)
- License: MIT
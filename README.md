# S-Pen-Server

**S Pen → desktop pen input bridge over USB (ADB)**

S-Pen-Server streams Samsung S Pen and Android stylus input from a tablet to a Windows or Linux PC over USB, injecting real pressure- and tilt-aware pen events into any pen-aware application. It is designed as an open-source alternative to commercial solutions like VirtualTablet's USB mode.

---

## Features

- **Pressure sensitivity** — 0–4096 levels from S Pen
- **Tilt detection** — cartesian tilt mapped from spherical coordinates
- **Low latency** — TCP with Nagle's algorithm disabled over ADB reverse tunnel
- **Windows + Linux hosts** — synthetic pointer injection (Windows) or a uinput virtual tablet device (Linux)
- **Multi-monitor support** — select which monitor receives pen input; real monitors are enumerated on Hyprland and on Windows
- **Aspect-ratio preservation** — or stretch to fill the selected monitor
- **One Euro smoothing** — configurable low-pass filter for jitter reduction without lag
- **Hover cursor** — synthetic pen cursor follows the stylus in real time
- **Palm rejection** — only stylus events are forwarded; finger touches pass through

## Architecture

```
┌─────────────────────┐   ADB reverse    ┌──────────────────┐   InjectSynthetic  ┌──────────┐
│  Android Tablet     │   tcp:47474      │  Desktop Server  │   PointerInput /   │ Desktop  │
│  (S Pen stylus)     │ ──────────────▶ │  (Rust binary)   │   uinput tablet    │ Apps     │
│                     │                  │                  │                    │          │
└─────────────────────┘                  └──────────────────┘                    └──────────┘
```

1. **Android app** captures S Pen events via `MotionEvent`, filters for stylus only, and streams 24-byte packets over TCP to localhost:47474.
2. **ADB reverse tunnel** routes `localhost:47474` on the tablet to `localhost:47474` on the PC host over USB.
3. **Rust server** parses each packet, maps tablet coordinates to the selected monitor, applies optional smoothing, and injects synthetic pen input — via `InjectSyntheticPointerInput` on Windows or a libinput-visible uinput virtual tablet device on Linux.

## Prerequisites

| Component | Requirement |
|-----------|-------------|
| **Windows** | Windows 10 version 1709 or newer (required for `InjectSyntheticPointerInput`) |
| **Linux** | libinput-based session (X11 XI2 or Wayland) and access to `/dev/uinput` |
| **Android** | Android 8.0 (API 26) or newer |
| **Rust toolchain** | Rust 1.74+ (plus the `x86_64-pc-windows-msvc` target for Windows builds) |
| **Android Studio** | For building the Android app (or command-line Gradle) |
| **ADB** | Android SDK Platform-Tools on `PATH` |
| **USB cable** | USB 2.0/3.0 for low-latency connection |

## Installation & Build

### 1. Server

Windows:

```powershell
cd rustypen\server
rustup target add x86_64-pc-windows-msvc
cargo build --release --target x86_64-pc-windows-msvc
```

The binary is at `rustypen\server\target\x86_64-pc-windows-msvc\release\s-pen-server.exe`.

Linux:

```sh
cd rustypen/server
cargo build --release
```

The binary is at `rustypen/server/target/release/s-pen-server`. The server needs read/write access to `/dev/uinput` — run it as root once, or add a udev rule (`KERNEL=="uinput", MODE="0660", GROUP="input"` plus your user in the `input` group).

### 2. Android App

Open `rustypen/android` in Android Studio, let Gradle sync, then build and install on your tablet:

```sh
cd rustypen/android
./gradlew :app:assembleDebug :app:installDebug
```

Or use Android Studio's Run button.

### 3. Setup ADB Tunnel

Windows:

```powershell
rustypen\scripts\run-all.ps1
```

This script checks for `adb`, lists connected devices, sets up the reverse tunnel on port 47474, and starts the server.

Linux:

```sh
adb reverse tcp:47474 tcp:47474
cd rustypen/server && ./target/release/s-pen-server
```

## Usage

1. Enable **USB Debugging** on your tablet (Settings → Developer options).
2. Connect the tablet via USB and approve the RSA prompt.
3. Start the server (`rustypen\scripts\run-all.ps1` on Windows, `adb reverse` + the binary on Linux).
4. Open **SPenServer** on the tablet and tap **Start**.
5. Select your target monitor from the floating settings popup (gear icon). On Linux, real monitors are listed when running under Hyprland; on other compositors there is a single "S-Pen-Server virtual display" entry covering the `[mapping]` rectangle.
6. Focus a pen-aware application on the PC (Krita, Xournal++, OneNote, Edge PDF annotation, etc.) and draw on the tablet.

### Configuration

The server creates the config automatically — `%APPDATA%\RustyPen\config.toml` on Windows, `$XDG_CONFIG_HOME/RustyPen/config.toml` (default `~/.config/RustyPen/config.toml`) on Linux:

```toml
[mapping]
desktop_x = 0
desktop_y = 0
desktop_w = 1920
desktop_h = 1080
preserve_aspect = true

[smoothing]
enabled = true
min_cutoff = 15.0
beta = 0.0005
```

- **`[mapping]`** — Rectangle on the desktop to map tablet coordinates into. The default uses the selected monitor's bounds. Set `preserve_aspect = false` to stretch the tablet image to fill the monitor completely.
- **`[smoothing]`** — One Euro filter parameters. Higher `min_cutoff` reduces lag but increases jitter. Lower `beta` makes the filter less responsive to fast movements. Set `enabled = false` for raw input.

## Wire Protocol

Fixed 24-byte little-endian packets:

| Offset | Size | Field            | Type  | Description                          |
|--------|------|------------------|-------|--------------------------------------|
| 0      | 2    | magic            | u16   | `0x5053` ('SP')                      |
| 2      | 1    | version          | u8    | `1`                                  |
| 3      | 1    | event_type       | u8    | `1` = pen event                      |
| 4      | 4    | timestamp_ms     | u32   | Milliseconds since app start         |
| 8      | 2    | x                | u16   | Tablet X coordinate (0..width)       |
| 10     | 2    | y                | u16   | Tablet Y coordinate (0..height)      |
| 12     | 2    | pressure         | u16   | S Pen pressure (0–4096)              |
| 14     | 1    | tilt_x           | i8    | Tilt X in degrees (-90 to 90)        |
| 15     | 1    | tilt_y           | i8    | Tilt Y in degrees (-90 to 90)        |
| 16     | 1    | buttons          | u8    | Bit flags (primary/secondary stylus) |
| 17     | 1    | pointer_flags    | u8    | in_range/contact/down/up bits        |
| 18     | 2    | screen_width     | u16   | Tablet display width in pixels       |
| 20     | 2    | screen_height    | u16   | Tablet display height in pixels      |
| 22     | 2    | monitor_id + mode| u16   | Lower 15 bits = monitor ID, high bit = stretch mode |

On connection, the server sends one newline-terminated JSON message with the available monitors. The Android app reads this before sending events.

## Troubleshooting

| Problem | Solution |
|---------|----------|
| **`adb` not found** | Add Android SDK Platform-Tools to your `PATH`. |
| **Device not showing in `adb devices`** | Enable USB debugging, unlock the tablet, approve the RSA prompt. Try a different USB cable/port. |
| **App shows "Disconnected"** | Confirm the server is running and `adb reverse tcp:47474 tcp:47474` succeeded. Re-run `run-all.ps1`. |
| **Pen does not draw in an app** | Enable Windows Ink or pen support in that app. Ensure it accepts pen input (not mouse-only). |
| **Fingers draw on screen** | The app should ignore finger touches. If not, check that `getToolType()` filtering is working in `PenView`. |
| **Drawing lags behind hand movement** | Increase `min_cutoff` in `[smoothing]` or set `enabled = false`. Ensure USB cable is connected (not Wi-Fi). |
| **Cursor offset on multi-monitor setup** | Select the correct monitor in the app's settings popup. Restart the server after changing monitor configuration. |
| **Server fails to create synthetic device** | Windows: requires Windows 10 version 1709 or newer. Linux: needs access to `/dev/uinput` (root or the udev rule above). |

## Limitations

- **USB only** — Wi-Fi latency is typically too high for comfortable drawing (>20ms). The ADB reverse tunnel over USB provides <10ms latency.
- **Windows 10 1709+ required** — Uses `InjectSyntheticPointerInput` API, not available on Windows 7/8.
- **Linux monitor enumeration is Hyprland-only** — Under Hyprland the server enumerates real monitors via `hyprctl monitors all`. Other Wayland compositors and X11 fall back to a single "S-Pen-Server virtual display" covering the `[mapping]` rectangle.
- **Single stylus** — Only one pen input stream is supported per connection.
- **No rotation auto-detection** — The app sends screen dimensions with every event, but the server does not automatically swap width/height on rotation. Reconnect after rotating the tablet for best results.
- **Monitor names are device paths** — The monitor selector shows Windows device names (e.g., `\\.\DISPLAY1`) rather than manufacturer/model names.
- **No tray icon or auto-start** — The server must be launched manually each session.
- **Android foreground service** — The app requires a foreground notification ("SPenServer connected") to keep the TCP connection alive in the background.

## Supported Applications

Both backends inject at the system pointer/tablet layer, so they work with any application that accepts pen input:

- [Krita](https://krita.org/) — Digital painting (recommended)
- [Xournal++](https://xournalpp.github.io/) — Handwritten notes (also on Linux)
- Microsoft OneNote — Notes and drawing
- Edge PDF annotation — PDF markup
- Adobe Photoshop / Illustrator — With pen input enabled
- Windows Ink Workspace — Built-in sketching
- GNOME drawing apps on Linux via libinput tablet events (e.g. Rnote, drawing, Krita)

## TODO

- [ ] **Pen-typed font sharpness** — Text typed with the pen looks pixelated rather than crisp.
- [ ] **Monitor enumeration for other compositors** — Hyprland has native enumeration via `hyprctl`; other Wayland compositors (and X11) fall back to the single `[mapping]` virtual display.
- [ ] **Permanent udev rule** — Ship/install a `99-rustypen.rules` udev rule so `/dev/uinput` works without root or manual setup.

## License

MIT License — see [LICENSE](LICENSE) file.

## Credits

Developed by **[devM7MD](https://github.com/devM7MD)**.

Built with:
- **Rust** + `tokio` for the low-latency server
- **Windows Pointer Input API** (`InjectSyntheticPointerInput`) for pen injection
- **evdev / uinput** for the Linux virtual tablet backend
- **Kotlin** + Android SDK for the stylus capture app
- **One Euro Filter** for adaptive smoothing

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

For issues and feature requests, open an issue on GitHub.
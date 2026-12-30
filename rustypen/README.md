# S-Pen-Server

S-Pen-Server is an open-source USB bridge that sends Samsung S Pen and Android stylus input from a tablet to Windows or Linux pen-aware applications with pressure and tilt support.

## Prerequisites

- **Windows** 10 1709 or newer, or **Linux** with libinput (X11 or Wayland)
- Android 8 or newer
- Android Studio (to build/install the app)
- Rust toolchain (plus the `x86_64-pc-windows-msvc` target when building the Windows binary)
- Android SDK Platform-Tools (`adb`)
- USB debugging enabled on the Android tablet

## Build the server

Windows:

```powershell
cd rustypen\server
rustup target add x86_64-pc-windows-msvc
cargo build --release --target x86_64-pc-windows-msvc
```

The server binary is written to `target\x86_64-pc-windows-msvc\release\s-pen-server.exe`.

Linux:

```sh
cd rustypen/server
cargo build --release
```

The server binary is written to `target/release/s-pen-server`.

### Linux: uinput permissions

The Linux backend creates a virtual tablet device through `/dev/uinput`. Either run the server once as root, or install a udev rule and log out/in:

```
# /etc/udev/rules.d/99-rustypen.rules
KERNEL=="uinput", MODE="0660", GROUP="input"
```

```sh
sudo usermod -aG input $USER   # then log out and back in
```

## Build and install the Android app

Open `rustypen\android` in Android Studio, allow Gradle to sync, then build and install `app` on the tablet.

## Run

1. Connect the tablet with USB and approve debugging.
2. Rebuild the server and Android app after updates; the monitor picker requires both current versions.
3. Windows: run `rustypen\scripts\run-all.ps1`. Linux: `adb reverse tcp:47474 tcp:47474`, then `./s-pen-server`.
4. Open **SPenServer** on the tablet and tap **Start**.
5. Choose the target PC monitor from the selector. On Linux, real monitors are listed when running under Hyprland; other compositors show a single "S-Pen-Server virtual display" entry covering the `[mapping]` rectangle.
6. Focus Krita, Xournal++, Edge PDF annotation, or another pen-aware app on the PC, then draw on the tablet.

The server defaults to port `47474`. Re-run `setup-adb.ps1` whenever the USB cable is disconnected and reconnected.
SPenServer opens in landscape. The mapping preserves the tablet's aspect ratio within the selected monitor, so the pen keeps the same scale horizontally and vertically; unused edges may remain when the display aspect ratios differ.

The monitor selector is populated by the server at connection time. On Windows it displays Windows monitor device names (such as `\\.\DISPLAY1`) and resolutions; on Linux it lists the monitors detected by Hyprland, falling back to a single virtual display from `[mapping]` elsewhere. Restart the server after changing the connected monitor setup.

SPenServer's white screen is an input capture surface, not a local drawing canvas. The PC drawing app must be focused to receive the injected pen input.

## Configuration

The server creates the config file automatically — `%APPDATA%\RustyPen\config.toml` on Windows, `$XDG_CONFIG_HOME/RustyPen/config.toml` (defaulting to `~/.config/RustyPen/config.toml`) on Linux:

```toml
[mapping]
desktop_x = 0
desktop_y = 0
desktop_w = 1920
desktop_h = 1080
```

The tablet's current width and height are sent with every pen event, so display rotation is handled dynamically.

## Troubleshooting

- **`adb` not found:** Add Android SDK Platform-Tools to `PATH`.
- **No device:** Enable USB debugging, unlock the tablet, and approve the RSA prompt.
- **Unauthorized device:** Revoke USB debugging authorizations and reconnect.
- **App shows Disconnected:** Confirm the server is running and `adb reverse tcp:47474 tcp:47474` succeeded.
- **Pen does not draw in an app:** Enable Windows Ink or pen support in that app, and confirm it is not configured for mouse-only input.
- **Fingers do not draw:** The app intentionally ignores all touches whose tool type is not a stylus.
- **Linux: `Permission denied` on `/dev/uinput`:** Run the server as root once, or add the udev rule above and log out/in.
- **Linux: no pressure or tilt:** Make sure the drawing app accepts tablet tool events through libinput (X11 XI2 or Wayland tablet protocol), not a mouse-emulation mode.

## Protocol

The server and Android app both encode/decode a fixed 24-byte little-endian event packet (`rustypen/server/src/protocol.rs` and `PenProtocol.kt` — keep them in sync). On connection, the server first sends one newline-terminated JSON message describing the available monitors. The selected monitor ID is carried in the final 16-bit field of each event packet.

## License

MIT License

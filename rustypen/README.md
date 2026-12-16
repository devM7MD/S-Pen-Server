# RustyPen

RustyPen is an open-source USB bridge that sends Samsung S Pen and Android stylus input from a tablet to Windows pen-aware applications with pressure and tilt support.

## Prerequisites

- Windows 10 1709 or newer
- Android 8 or newer
- Android Studio (to build/install the app)
- Rust toolchain with the `x86_64-pc-windows-msvc` target
- Android SDK Platform-Tools (`adb`)
- USB debugging enabled on the Android tablet

## Build the server

```powershell
cd rustypen\server
rustup target add x86_64-pc-windows-msvc
cargo build --release --target x86_64-pc-windows-msvc
```

The server binary is written to `target\x86_64-pc-windows-msvc\release\rustypen-server.exe`.

## Build and install the Android app

Open `rustypen\android` in Android Studio, allow Gradle to sync, then build and install `app` on the tablet.

## Run

1. Connect the tablet with USB and approve debugging.
2. Rebuild the server and Android app after updates; the monitor picker requires both current versions.
3. Run `rustypen\scripts\run-all.ps1`.
4. Open RustyPen on the tablet and tap **Start**.
5. Choose the target PC monitor from the selector.
6. Focus Krita, Xournal++, Edge PDF annotation, or another pen-aware app on Windows, then draw on the tablet.

The server defaults to port `47474`. Re-run `setup-adb.ps1` whenever the USB cable is disconnected and reconnected.
RustyPen opens in landscape. The mapping preserves the tablet's aspect ratio within the selected monitor, so the pen keeps the same scale horizontally and vertically; unused edges may remain when the display aspect ratios differ.

The monitor selector is populated by the Windows server at connection time. It displays Windows monitor device names (such as `\\.\DISPLAY1`) and resolutions. Restart the server after changing the connected monitor setup.

RustyPen's white screen is an input capture surface, not a local drawing canvas. The Windows drawing app must be focused to receive the injected pen input.

## Configuration

The server creates `%APPDATA%\RustyPen\config.toml` automatically:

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

## Protocol

The fixed 24-byte little-endian event packets are documented in `PROMPT.md`. On connection, the server first sends one newline-terminated JSON message describing the available monitors. The selected monitor ID is carried in the final 16-bit field of each event packet.

## License

MIT License

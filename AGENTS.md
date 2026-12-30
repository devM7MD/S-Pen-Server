# AGENTS.md

S Pen → desktop (Windows/Linux) pen input bridge over USB/ADB. Project name "S-Pen-Server", phone app "SPenServer" (user-visible); internal names kept: package `com.rustypen.app`, config dir `RustyPen`. Deliverables at the repo root:

- `server/` — Rust (tokio) TCP server that injects synthetic pen input: `InjectSyntheticPointerInput` on Windows, a uinput virtual tablet device (libinput-visible) on Linux. Crate/binary: `s-pen-server`.
- `android/` — Kotlin app (package `com.rustypen.app`) that captures stylus events and streams 24-byte packets over TCP.
- `desktop/` — Rust egui/eframe control panel (crate `s-pen-desktop`): start/stop the server as a child process, monitor selector, mapping + smoothing editors, live logs, config save. OneUI design tokens, system + manual theme cycle.
- `docs/` — static GitHub Pages site (OneUI theme, ES5, no build step) at https://devm7md.github.io/S-Pen-Server/.
- `scripts/` — PowerShell helpers (`run-all.ps1`, `setup-adb.ps1`); Windows only. Linux runs `adb reverse` + the binary by hand.

Cargo **workspace** at the root: `members = ["server", "desktop"]`, resolver 2; `[profile.release]` (lto, strip) lives in the root `Cargo.toml`.

## Commands

Server (from repo root, workspace):

```sh
cargo build -p s-pen-server --release --target x86_64-pc-windows-msvc   # deploy target (built on Windows)
cargo build -p s-pen-server --release                                  # Linux binary: target/release/s-pen-server
cargo build -p s-pen-desktop                                           # control panel: target/release/s-pen-desktop
cargo test -p s-pen-server                                             # works on any host; platform deps are cfg-gated
cargo check -p s-pen-server --target x86_64-pc-windows-msvc            # verify Windows backend from Linux (needs `rustup target add`)
```

This host has distro cargo/rustc (Kali, `/usr/bin`) with **only the Linux target**; `~/.cargo/bin` has a rustup toolchain (stable, both `x86_64-unknown-linux-gnu` and `x86_64-pc-windows-msvc`, installed with `--no-modify-path`). Use `~/.cargo/bin/cargo` when the Windows target matters.

Binary lands at `target/x86_64-pc-windows-msvc/release/s-pen-server.exe` (`run-all.ps1` falls back to `target/release/`).

Server CLI: `s-pen-server [--port 47474] [--config <path>] [--verbose]` (verbose sets tracing filter to debug).

Android (from `android/`): `./gradlew :app:assembleDebug` (+ `:app:installDebug`). compileSdk/targetSdk 35, minSdk 26, Java/Kotlin target 17.

Runtime (Windows): `scripts/run-all.ps1` runs `setup-adb.ps1` (adb device check + `adb reverse tcp:47474 tcp:47474`) then starts the server. Re-run `setup-adb.ps1` after every USB reconnect — the reverse tunnel does not survive disconnects. Same `adb reverse` on Linux.

Releases: push a `v*` tag → `.github/workflows/release.yml` builds server (linux + windows), desktop (linux + windows) and the debug APK, then `gh release create` with assets `s-pen-server-linux`, `s-pen-server-windows.exe`, `spenserver-desktop-linux`, `spenserver-desktop-windows.exe`, `SPenServer.apk`. The release job has no checkout — `gh` needs `--repo "$GITHUB_REPOSITORY"`.

## Protocol (duplicated in two files — keep in sync)

`server/src/protocol.rs` and `android/.../PenProtocol.kt` encode/decode the same fixed 24-byte little-endian packet (magic `0x5053`, version 1). A change on one side without the other breaks the bridge.

- Last u16 (offset 22): lower 15 bits = monitor ID, high bit `0x8000` = stretch mode (set when `preserve_aspect == false`).
- Pressure is 0–4096 on the wire; Windows scales to 0–1024, Linux to 0–1023.
- Handshake: on connect the server sends one newline-terminated JSON message (`{"type":"monitors",...}`) with the monitor list; the Android client reads this line before sending any events.

## Non-obvious behavior

- **Backend split** (`pen.rs`): `PenFrame` (one mapped sample) + `PenBackend` trait (`monitors`, `begin_connection`, `end_connection`, `inject`, `inject_hover_if_idle`) + shared `PenInjector` (smoothing, mapping, monitor override, flags → frame). `win_pen.rs` = `WindowsPenBackend`, `linux_pen.rs` = `LinuxPenBackend`; `create_backend()` dispatches on cfg.
- **Mapping default override** (`pen.rs`): if the config mapping is exactly `0,0,1920,1080` it is silently replaced with the selected monitor's bounds at runtime. A user-configured 1920×1080 at origin cannot be expressed.
- **Linux backend** (`linux_pen.rs`): monitors come from `hyprctl -j monitors all` when `HYPRLAND_INSTANCE_SIGNATURE` is set (JSON width/height are mode pixels — divide by scale for logical size; x/y are already logical), otherwise one virtual monitor (id 0, "RustyPen virtual display") derived from `[mapping]`. `desktop` = union bounding box of all monitors; `to_abs()` normalizes against that union. ABS axes declare resolution (3277 units/10 mm) or libinput rejects the tablet. Emits `BTN_TOOL_PEN`/`BTN_TOUCH`/`BTN_STYLUS(2)` + `ABS_X/Y/PRESSURE/TILT_X/Y` + `BTN_TOOL_*` in one `emit()` per sample (kernel appends SYN_REPORT). ABS X/Y use the standard 0..32767 tablet range because libinput stretches the tablet area over the whole logical desktop. Barrel buttons are only injected on Linux.
- **uinput permissions**: `/dev/uinput` is root:root 0600 by default — root, or udev rule `KERNEL=="uinput", MODE="0660", GROUP="input"` + user in `input` group.
- **Config** auto-creates at `%APPDATA%\RustyPen\config.toml` (Windows) or `$XDG_CONFIG_HOME/RustyPen/config.toml` / `~/.config/RustyPen/config.toml` (Linux). `[mapping]` + `[smoothing]`, One Euro filter, defaults `enabled=true, min_cutoff=15.0, beta=0.0005`. Override path with `--config`. The desktop app duplicates the config types in `desktop/src/config.rs` (server is binary-only) with an extra `port` field — keep serde shapes in sync.
- **Desktop** looks for the server binary next to itself (`s-pen-server`(.exe) or the release asset name) or in the dev layout `../server/target/{release,debug}/`. Theme: both OneUI palettes applied via `ctx.set_style_of/set_visuals_of(Theme, …)`; `ctx.system_theme()` returns None under winit/Hyprland, so dark-mode detection reads `ctx.global_style().visuals.dark_mode` instead. egui 0.38: `ui.horizontal_top` eats all remaining vertical space — use `ui.horizontal` for headers.
- **Hover keepalive**: the server re-injects the last position every 50 ms while the pen is in range but idle (Linux skips it while in contact). AOSP delivers stylus hover via `View.onHoverEvent`, not `dispatchTouchEvent` — `PenView.kt` overrides `onHoverEvent` (plain `View` returns false unless clickable).
- `Cargo.lock` is gitignored (no lockfile in the repo).

## Source map

- `server/src/`: `main.rs` (TCP accept loop, connection handling), `protocol.rs` (packet parse), `pen.rs` (shared injector + `PenBackend` trait), `win_pen.rs` (Windows synthetic device, injection, monitor enumeration), `linux_pen.rs` (uinput virtual tablet), `mapping.rs` (normalized tablet → desktop coords, aspect preservation), `smoothing.rs` (One Euro filter), `config.rs` (load/validate/save).
- `desktop/src/`: `main.rs` (eframe entry), `app.rs` (state + OneUI layout), `theme.rs` (OneUI tokens → egui visuals/style), `process.rs` (server child-process management + log drain), `config.rs` (duplicated config types + port).
- `android/.../com/rustypen/app/`: `PenProtocol.kt` (packet encode), `PenTcpClient.kt` (reconnecting socket, handshake, monitor JSON parsing), `PenView.kt` (MotionEvent capture, stylus-only filtering), `PenService.kt` (foreground service), `MainActivity.kt` (UI + monitor selector).
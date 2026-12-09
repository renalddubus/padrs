# Padrs

[Français](README.md) · **English**

Turns an old tablet (an iPad 2 running iOS 9.3.5) into a macropad and widget dashboard for a Windows PC, in the spirit of dustyPad. The server is written in Rust; the tablet only needs Safari.

## Installation

1. Unzip `padrs-win64.zip`, then run:
   ```powershell
   powershell -ExecutionPolicy Bypass -File install.ps1
   ```
   Padrs is copied to `%LOCALAPPDATA%\Programs\Padrs`, a Start menu shortcut is created and the app starts (icon in the notification area).
2. Click the icon: the menu shows the address, the QR code and the 6-digit pairing code. You can enable "Start with Windows" there and create the firewall rule (private network, requires administrator rights).
3. Uninstall with `uninstall.ps1` (`-SupprimerReglages` also deletes `%APPDATA%\Padrs`).

## Pairing the tablet

1. PC and tablet must be on the same local network.
2. In Safari, open `http://padrs.local:7341` (or the IP address shown in the menu).
3. Enter the 6-digit code. It is single-use and changes every 5 minutes.
4. Share → "Add to Home Screen" to open it full screen. In Settings → Display & Brightness, set "Auto-Lock" to Never.

## Editor

Notification area menu → "Éditeur": visual editor (pages, grid, icons, Teams/Zoom/Slack/Meet presets, settings). It only listens on `127.0.0.1` (port + 1). Changes are pushed to the tablet.

## Security

- The tablet only sends cell identifiers; actions (shortcuts, scripts, URLs) stay on the PC and are never sent to it.
- 32-byte token, stored hashed (SHA-256) in `devices.json`. Each device can be revoked from the menu.
- Single-use pairing code, 5 attempts per minute per IP, then a 5-minute lockout.
- The server only accepts private (local network) IP addresses.

## Known limitations

- Not tested on a real iPad 2 (the client is ES5 and verified in a modern browser).
- No MSI: portable archive and install scripts.
- Screenshots are saved to `Pictures\Padrs`.
- "Do Not Disturb" opens the Windows notification settings.

## Development

```powershell
cargo test --workspace
cargo run -p padrs-app -- --headless      # server without UI
node tests/e2e.mjs <code>                 # end-to-end tests (server running)
powershell -File scripts\package.ps1      # dist\padrs-win64.zip
```

Environment: `PADRS_DIR` changes the data folder (default `%APPDATA%\Padrs`). Options: `--headless`, `--allow-multiple`, `--show-menu`.

Layout: `crates/padrs-core` (config, devices, protocol), `padrs-win` (Windows API), `padrs-server` (HTTP/WebSocket, mDNS, editor), `padrs-app` (tray and WebView2 menu), `client/` (tablet, ES5), `editor/`, `tests/`, `scripts/`.

Icons: Tabler Icons (MIT), see `client/icons/LICENSE-tabler.txt`. License: MIT.

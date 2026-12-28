# Changelog

## 2.2.1 - Window frame maintenance

- Restore the custom Luma frame reliably after playback and prevent legacy non-client painting while browsing or editing settings.

## 2.2.0 - Server activity

- Live now-playing view with user, device, playback method, pause state and progress.
- Embedded Jellyfin administrator dashboard with normal server authentication.
- Fixed update checks and installer URLs after the GitHub repository rename.

## 2.1.1 — Windows installer

- Traditional machine-wide installation wizard with an installation directory, optional desktop icon and Finish page.
- Default installation directory is Program Files\Luma; personal settings and session data remain in AppData.
- Verified playback and WebView2 components installed during setup, not on first launch.
- Upgrade from the older per-user MSI by uninstalling it first; personal data is retained.

## 2.1.0 — Standalone Edition

- Managed first-run mpv and WebView2 provisioning, with verified pinned downloads and repair from Settings.
- Negotiated Direct Play, Direct Stream and HLS transcoding startup fallback via Jellyfin.
- GitHub stable release checks from Settings, without automatic executable downloads.
- Production playback no longer searches the Jellyfin Media Player installation.

## 2.0.3 — Publication preparation

- Removed the private Seerr server default; users configure their own URL.
- Added feedback when Seerr is not configured and support for clearing its URL.
- Added project documentation, Windows CI build, issue templates and public-safe screenshots.

## 2.0.2

- Normal maximisation respects the monitor's work area.
- Restored windows request subtle native Windows 11 rounded corners.
- Fullscreen playback remains distinct from maximisation.

## 2.0.1

- Fixed duplicate window controls.
- Added context menu actions for Continue Watching, watched state and episode queues.

## 2.0.0

- Redesigned cinematic browsing and native playback controls.
- Added themes, reduced-motion options, previews, recommendations and contextual playback details.
- Introduced the per-user MSI installer.

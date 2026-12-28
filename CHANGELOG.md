# Changelog

## 2.5.0 - Fynvi

- Luma is now Fynvi, with a new wordmark, app icon, installer branding and updated docs.
- Floating playback header with transparent background, shadowed title and episode text, and fading Back arrow.
- Existing Luma installation identity and profile remain compatible; new installs use Fynvi directories.

## 2.4.0 - Flow

- Immediate, time-based smooth scrolling with responsive direction changes, less work during scrolling, cached fonts and artwork scaling.
- Responsive, shorter Home hero with softer gradients, labelled spotlight thumbnails, smaller preview indicators and consistent card radii.
- Hero crossfades and artwork loading fades that respect reduced motion; Explore navigation and Refresh library (F5).
- Fading top-left playback overlay with series, season, episode and title information, alongside Back.
- In-app picture-in-picture preserves the playing video while browsing, with pause, return and close controls. The separate compact window remains available.

## 2.3.0 - Foundations

- Responsive navigation and cancellation during slow server requests; outdated results can no longer replace the current page.
- Clear expired-session recovery, connection testing and actionable retry states.
- Bounded playback progress reporting with final stop reporting and a warning when syncing fails.
- HTTPS by default for bare addresses, explicit HTTP, IPv6 and additional hostname support; optional Windows system proxy for Jellyfin API requests.
- Keyboard focus and navigation improvements, with lower idle and minimised render timer frequency.
- Aligned home hero content, a centred primary action, labelled More info and clearer finish-time wording.
- Local, opt-in diagnostic export using allowlisted event codes without account, media or endpoint details.
- Release builds remap local build paths and installer packaging checks the executable for embedded local paths.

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

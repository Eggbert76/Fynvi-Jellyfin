<div align="center">

# L U M A

**A cinematic desktop experience for your Jellyfin library.**

Native Windows client · Rust · Integrated playback

[**Download for Windows**](https://github.com/Eggbert76/Luma/releases/latest) · [User guide](USER-GUIDE.md) · [Changelog](CHANGELOG.md)

[![Windows build](https://github.com/Eggbert76/Luma/actions/workflows/windows.yml/badge.svg)](https://github.com/Eggbert76/Luma/actions/workflows/windows.yml)
[![Release](https://img.shields.io/github/v/release/Eggbert76/Luma)](https://github.com/Eggbert76/Luma/releases/latest)
[![Licence: GPL-3.0](https://img.shields.io/badge/licence-GPL--3.0-blue.svg)](LICENSE)

</div>

![Luma home with fictional demonstration data and original placeholder artwork](docs/paired1440.png)

Luma brings a responsive, cinematic library and an integrated desktop player to a self-hosted Jellyfin server. It is an independent project, not affiliated with Jellyfin.

## Experience Luma

- Muted inline video previews, title metadata, recently added media and recommendations.
- Movies, series, search, favourites, local watchlist, Continue Watching and episode browsing.
- Integrated libmpv playback, Direct Play, subtitle and audio selection, timeline previews where available, volume controls, next-episode countdown and estimated finish time.
- Fullscreen with auto-hiding controls, compact always-on-top player, controller navigation and Windows taskbar controls.
- Five themes, reduced motion, GPU presentation where supported, optional Seerr integration and Discord Rich Presence.

![Luma playback controls](docs/play1440.png)

Screenshots use fictional demonstration data and original placeholder artwork. No films, television episodes or recordings are distributed.

## Install

1. Install [Jellyfin Media Player](https://github.com/jellyfin/jellyfin-media-player/releases) or provide a compatible x64 libmpv-2.dll next to Luma.
2. Download the latest [Windows x64 MSI](https://github.com/Eggbert76/Luma/releases/latest), run it and launch Luma from Start.
3. Enter your Jellyfin server URL and sign in to your account.

**Requirements:** Windows 10 or 11 x64, a working Jellyfin server and a compatible libmpv runtime. Optional embedded web views require WebView2 Runtime and a compatible x64 loader. Native corner rounding requires Windows 11.

The MSI is not Authenticode-signed, so Windows may show a publisher or reputation warning. Luma currently uses Direct Play without an automatic transcoding fallback. Some subtitle formats and HDR configurations may require additional work.

## Building from source

Install stable Rust targeting x86_64-pc-windows-msvc, Visual Studio C++ Build Tools and the Windows SDK.

From PowerShell:

    cargo build --release --locked
    .\target\release\Luma.exe

To create the MSI:

    .\installer.ps1

On a Windows desktop with the playback and WebView2 runtimes installed:

    cargo test --release --locked

The Windows workflow builds the application, compiles the test suite, runs runtime-independent checks and produces an unsigned installer artifact.

## Project

[User guide](USER-GUIDE.md) · [Changelog](CHANGELOG.md) · [Report a bug or suggest a feature](https://github.com/Eggbert76/Luma/issues/new/choose) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

Luma is licensed under the [GNU General Public License v3.0](LICENSE) (GPL-3.0-only). See [third-party notices](THIRD-PARTY-NOTICES.txt) for the locked dependencies. Jellyfin, mpv and WebView2 are separate projects and remain under their own terms. Luma does not provide media or a hosted server.

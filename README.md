# Elsewhere

A personal web browser for Windows 11, written in Rust. It draws its own window, tabs, menus and glass; pages run on WebView2, the Chromium engine that comes with Windows and is kept up to date by it.

It is a modified version of [Sonari](https://github.com/trymakos/sonari) 1.0.6 by trymakos, built on [Mako](https://github.com/trymakos/mako). The first commit is their code as it was; every commit after it is a change made here from December 2026 on. The code still says Sonari inside.

## Build

On Windows with Rust and the Visual Studio C++ build tools:

```powershell
cargo build --release -p sonari-bin
```

The program is `target\release\elsewhere.exe`. Every push to `main` is also built, opened and tested on Windows by GitHub Actions.

## Updates

Off for now: `shell/platform-windows/src/sonari/update-key.txt` has no key, so no release is trusted or looked for.

## License

[GPL-3.0-only](LICENSE), as Sonari and Mako.

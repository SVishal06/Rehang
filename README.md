# Rehang

A wallpaper library for Windows. Browse paintings, illustrations and photographs, see each one at your screen's real shape, and hang it with one click.

![The library, with the picture on the desktop now shown across the top](docs/library.jpg)

## What it does

- **Shows what is on your desktop,** and lets you change it or undo the change.
- **Sorts pictures by meaning,** such as "A light left on" or "Under a big sky". Search by title, artist or mood.
- **Previews honestly.** Fill, fit, stretch or centre, full screen if you like, with a note when a picture is smaller than your screen.
- **Finds new pictures.** It checks GitHub collections on a schedule, and you can add any public repository of your own.
- **Credits the makers.** Every picture names its artist where one is known, and says so where nobody is.
- **Stays out of the way.** It can wait in the tray, start with Windows, and update itself.

| Preview | Credits |
| --- | --- |
| ![A painting in the preview, with its artist, licence and source](docs/preview.jpg) | ![Painters listed beside their pictures](docs/credits.jpg) |

These screenshots show only public-domain and openly licensed pictures.

## Install

For 64-bit Windows. Made and tested on Windows 11; Windows 10 should work but has not been tried.

1. Download `Rehang_…_x64-setup.exe` from the [latest release](https://github.com/SVishal06/Rehang/releases/latest).
2. Run it. Windows may warn that the publisher is unknown, because the installer has no paid Windows certificate. Choose **More info**, then **Run anyway**.
3. The first start downloads 71 pictures, so give it a few minutes on a slow connection.

Later versions install themselves while the window is closed. With the window open, Rehang waits and shows "Restart to update".

### Where your pictures are kept

In `%APPDATA%\rehang\library`. To keep everything in one place instead, make a folder named `data` beside `rehang.exe`, and the app saves its library and cache there.

### What it connects to

Rehang itself talks only to GitHub: to look for pictures, download them, and check for new versions of the app. There is no account, and the app collects nothing about you.

### Keyboard

| Key | Does |
| --- | --- |
| `Ctrl` `F` or `/` | Search |
| `←` `→` | Previous and next picture |
| `F` | Preview full screen |
| `Esc` | Go back |

## Credits and licences

The pictures belong to the people who made them. Open **Credits** in the app for the full list. Of the 74 in the catalogue:

| Pictures | Licence | According to |
| --- | --- | --- |
| 13 paintings | Public domain or CC0 | [daily-art-gallery](https://github.com/xsnj-9527/daily-art-gallery) |
| 4 photographs | CC0 or Pexels | [elementary's copyright file](https://github.com/elementary/wallpapers/blob/deb-packaging/debian/copyright) |
| 57 others | No open licence found | The rights stay with their artists. Keep these to your own desktop, and ask the artist before any other use |

Three of the 57 are never downloaded: one is a stock photograph, and two have no known source. An MIT licence on a wallpaper repository usually covers its code, not the pictures.

**Made one of these?** [Open an issue](https://github.com/SVishal06/Rehang/issues) to have it credited properly or removed.

The code has no licence yet, so all rights to it are reserved for now.

## Build it yourself

You need [Node](https://nodejs.org), [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
npm install
npm run dev        # run it while working on it
npm run typecheck
npm test           # Rust tests: library, sync, pictures
npm run dist       # installer in src-tauri/target/release/bundle/nsis
```

`src-tauri/target` grows to several GB. It is safe to delete once you have copied the installer out. `npm run dist:personal` packs extra pictures from two folders beside this one; don't share an installer made that way.

### How it is put together

Rust and [Tauri 2](https://tauri.app) behind, React and plain CSS in front.

| Where | What |
| --- | --- |
| `src-tauri/src/lib.rs` | Window, tray, and the commands the interface calls |
| `src-tauri/src/sync.rs`, `github.rs` | Checking collections, and downloading safely: each file is checked against its original hash |
| `src-tauri/src/library.rs`, `picture.rs` | Pictures on disk, thumbnails, colour |
| `src-tauri/src/desktop.rs` | Reading and changing the Windows wallpaper |
| `src-tauri/src/update.rs` | Installing new versions of the app |
| `src-tauri/src/catalog.json` | The hand-picked pictures: titles, notes, artists, licences and sources |
| `src/renderer` | The interface |
| `src/shared/types.ts` | The types both sides share, mirroring `model.rs` |

### Publishing a version

Raise the number with `npm version patch`, commit, and push to `main`. `.github/workflows/release.yml` tests every push; when the version is new it also builds, signs and publishes it.

It needs one repository secret, `TAURI_SIGNING_PRIVATE_KEY`. A fork needs its own key (`npx tauri signer generate`), with the public half and its own address in `tauri.conf.json`.

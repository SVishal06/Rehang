# Rehang

A wallpaper library for Windows, written in Rust with Tauri. Browse, preview at your screen's real shape, set with one click, and get new pictures from GitHub.

Needs Node, Rust (rustup.rs) and the Visual Studio C++ build tools.

    npm install
    npm run dev       # run while working on it
    npm test          # Rust tests: library, sync, images
    npm run dist      # build the installer into src-tauri/target/release/bundle/nsis

The pictures are not in this repository. The app downloads 71 of them from the repositories they were found in the first time it runs, and checks each one against its original hash.

The build folder `src-tauri/target` grows to several GB. It is safe to delete once you have copied the installer out.

In `src-tauri/src`:

- `lib.rs`: window, tray and the commands the interface calls
- `sync.rs`, `github.rs`: checking the sources and downloading safely
- `library.rs`, `picture.rs`: pictures on disk, thumbnails, colour
- `desktop.rs`: reading and changing the Windows wallpaper
- `update.rs`: installing new versions of the app itself
- `catalog.json`: the hand-picked pictures, with titles, notes and where each came from

The interface is React, in `src/renderer`. `src/shared/types.ts` mirrors `model.rs`.

The library lives in `%APPDATA%\rehang\library`. To keep everything in one place instead, make a folder named `data` beside `rehang.exe`: the app then saves its library and cache there.

## Updates and releases

The app updates itself. It looks at this repository's latest release whenever it looks for wallpapers, downloads a newer version, checks its signature, and installs it while the window is closed. With the window open it waits, and shows "Restart to update".

To publish a version, raise the number and push to `main`:

    npm version patch

`.github/workflows/release.yml` tests every push. When the version is new, it also builds, signs and publishes it. That needs one repository secret, `TAURI_SIGNING_PRIVATE_KEY`. A fork needs its own key (`npx tauri signer generate`), with the public half and its own address in `tauri.conf.json`.

## Credits and licences

The app names the maker of every picture where one is known, says so plainly where nobody is, and links each one to where it was found. Open Credits in the sidebar for the full list. The data is in `catalog.json` (`artist`, `license`, `original`, `page`).

Of the 74 pictures in the catalog:

- 13 paintings are public domain or CC0, according to [daily-art-gallery](https://github.com/xsnj-9527/daily-art-gallery).
- 4 photographs are CC0 or under the Pexels licence, according to [elementary's copyright file](https://github.com/elementary/wallpapers/blob/deb-packaging/debian/copyright).
- 57 have no open licence that could be found. The rights stay with their artists: fine on your own desktop, but not to redistribute. Three of these are never downloaded, because one is a stock photograph and two have no known source.

An MIT licence on a wallpaper repo usually covers its code, not the pictures.

`npm run dist:personal` packs extra pictures from two folders beside this one. Don't share an installer made that way.

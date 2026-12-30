# Selenium

A simple app for sorting and editing photos on Windows, macOS and Linux. Not related to the Selenium browser testing tool.

## Download

Get it from the [latest release](https://github.com/yeeboein/selenium/releases/latest).

| Your computer | File | How to open it |
| --- | --- | --- |
| Windows 10 or 11 | `Selenium-Windows.exe` | Double-click it. If Windows shows a blue warning, choose **More info**, then **Run anyway**. |
| Mac (macOS 13 or newer) | `Selenium-macOS.dmg` | Open it and drag Selenium into Applications. The first time, macOS will block it: open **System Settings > Privacy & Security**, scroll down and choose **Open Anyway**. |
| Ubuntu, Debian, Mint | `Selenium-Linux.deb` | Double-click it, or run `sudo apt install ./Selenium-Linux.deb`. |
| Fedora | `Selenium-Linux.rpm` | Double-click it, or run `sudo dnf install ./Selenium-Linux.rpm`. |
| Other Linux | `Selenium-Linux.AppImage` | Allow it to run as a program in its properties, then double-click it. |

The warnings appear because the app is not signed with a paid Windows or Apple certificate. The Linux files are for 64-bit Intel and AMD computers.

HEIC and camera RAW photos can be sorted but not edited. On Linux, whether they show depends on what your system can open.

## Sorting

- Pick a folder and swipe through it like flashcards: right to keep, left to remove, up to go back one.
- Photos you keep go in the main stack. The rest go in the separation stack. You can go through either stack again before anything happens.
- Then send the separation stack to the Recycle Bin (the Trash on Mac and Linux) or move it to another folder.
- On USB sticks and memory cards the Recycle Bin is not used, so photos can be moved onto the computer instead. Deleting for good asks twice.

## Editing

- **Auto**: picks a style that suits the photo, with hundreds more to try and favorite.
- **Light, Color, Detail**: sliders with plain explanations and a reset button on each one. There is a rescue slider for photos that came out too bright.
- **Object**: finds the main thing in the photo, or marks what you paint over. Change it on its own, or bring a white plane out of a white sky.
- **Fix and Crop**: remove spots, blur things, crop, turn and straighten.
- **Final**: see the finished photo, with a line to drag between the original and your edit.
- **Guides**: short lessons for planes, family photos, buildings, nature and more.

Replacing or moving a photo sends the original to the Recycle Bin or Trash. On a USB stick or memory card, a backup is kept in `Pictures\Originals kept by Selenium`.

## Build it

You need [Rust](https://rustup.rs). On Linux you also need the [Tauri libraries](https://tauri.app/start/prerequisites/#linux).

```
cargo build --release
```

The app is then in `target/release`. `npx @tauri-apps/cli build` makes the Mac and Linux installers.

## Tests

```
cargo test --release --lib
```

The Windows app tests need [Node.js](https://nodejs.org) and Python with Pillow (`pip install pillow`). They only use made-up photos.

```
npm install
node tests/run.mjs target/release/Selenium.exe sort test-output
```

Swap `sort` for `edit`, `usb`, `object`, `parity`, `speed` or `guide` to run the others.

`tests/smoke.mjs` uses the app from the inside, so it works on all three systems. It needs a build made with `--features smoke`. GitHub runs it on Windows, macOS and Linux after every change.

## How it is made

Rust and [Tauri](https://tauri.app), with a plain HTML, CSS and JavaScript interface. The live preview runs on the graphics card, and full-size photos are handled in Rust.

The font is Instrument Sans, under the SIL Open Font License (`ui/fonts/LICENSE.txt`).

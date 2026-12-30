# Selenium

A simple Windows app for sorting and editing photos. Not related to the Selenium browser testing tool.

## Sorting

- Pick a folder and swipe through it like flashcards: right to keep, left to remove, up to go back one.
- Photos you keep go in the main stack. The rest go in the separation stack. You can go through either stack again before anything happens.
- Then send the separation stack to the Recycle Bin or move it to another folder.
- USB sticks and memory cards have no Recycle Bin, so photos can be moved onto the PC instead. Deleting for good asks twice.

## Editing

- **Auto**: picks a style that suits the photo, with hundreds more to try and favorite.
- **Light, Color, Detail**: sliders with plain explanations and a reset button on each one. There is a rescue slider for photos that came out too bright.
- **Object**: finds the main thing in the photo, or marks what you paint over. Change it on its own, or bring a white plane out of a white sky.
- **Fix and Crop**: remove spots, blur things, crop, turn and straighten.
- **Final**: see the finished photo, with a line to drag between the original and your edit.
- **Guides**: short lessons for planes, family photos, buildings, nature and more.

Replacing or moving a photo sends the original to the Recycle Bin. On a drive without one, a backup is kept in `Pictures\Originals kept by Selenium`.

## Build it

You need Windows 10 or 11 and [Rust](https://rustup.rs).

```
cargo build --release
```

The app is then at `target\release\Selenium.exe`.

## Tests

```
cargo test --release --lib
```

The app tests need [Node.js](https://nodejs.org) and Python with Pillow (`pip install pillow`). They only use made-up photos.

```
npm install
node tests/run.mjs target/release/Selenium.exe sort test-output
```

Swap `sort` for `edit`, `usb`, `object`, `parity`, `speed` or `guide` to run the others.

## How it is made

Rust and [Tauri](https://tauri.app), with a plain HTML, CSS and JavaScript interface. The live preview runs on the graphics card, and full-size photos are handled in Rust.

The font is Instrument Sans, under the SIL Open Font License (`ui/fonts/LICENSE.txt`).

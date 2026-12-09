# Releasing

Checklist for a new version. Replace `X.Y.Z` with the version, for example `1.0.1`.

## 1. Prepare

- [ ] All changes are on `main` and CI is green.
- [ ] Bump `version` in `Cargo.toml`, then run `cargo build` so `Cargo.lock` follows.
- [ ] Add a `## X.Y.Z - YYYY-MM-DD` section at the top of `CHANGELOG.md` (Added / Changed / Fixed).
- [ ] Run the checks:
  ```
  cargo fmt --check
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```

## 2. Build

```
cargo build --release
target\release\StickerMaker.exe --test
```

`--test` must end with `ALL OK`.

**Icon:** the exe must carry `assets/app.ico` as its file icon (Explorer, taskbar). If your build doesn't embed it, set it afterwards with a resource tool, for example rcedit:

```
rcedit target\release\StickerMaker.exe --set-icon assets\app.ico
```

Start the exe once and check that the window and the taskbar show the icon. Then try one real sticker in the game.

## 3. Licence list

If dependencies changed (any change in `Cargo.lock`), make the licence list again:

```
python tools/third_party_licenses.py
```

The script writes `THIRD-PARTY-LICENSES.txt` from `cargo metadata` and the licence files of the downloaded crates. It covers every crate compiled into the Windows exe, egui's bundled fonts, the credits and the Capcom note. Commit the file if it changed.

## 4. Release zip

Make `MHW-StickerMaker-vX.Y.Z.zip` with these files:

| File | From |
|---|---|
| `StickerMaker.exe` | `target\release\StickerMaker.exe` (with the icon) |
| `README.txt` | short: what it does, the 4 steps, the SmartScreen note, a link to the repo |
| `LICENSE.txt` | `LICENSE` |
| `THIRD-PARTY-LICENSES.txt` | `THIRD-PARTY-LICENSES.txt` |

Unzip it into an empty folder and run `StickerMaker.exe --test` from there.

## 5. Publish on GitHub

1. Commit and push the version bump, CHANGELOG and licences. Wait for CI to pass.
2. Open **Releases → Draft a new release**.
3. Tag: `vX.Y.Z` (create the tag), target `main`.
4. Title: `MHW Chat Sticker Maker X.Y.Z`.
5. Description: the CHANGELOG section, then:
   > **Download** MHW-StickerMaker-vX.Y.Z.zip, unzip it and run StickerMaker.exe (Windows 10/11).
   >
   > Windows may show "Windows protected your PC" because the exe isn't signed: click **More info → Run anyway**.
   >
   > Not affiliated with Capcom. Sticker textures © Capcom.
6. Attach the zip and press **Publish release**.

## 6. After

- [ ] Download the zip from the release page once and check that it opens.
- [ ] Close the issues the release fixes.

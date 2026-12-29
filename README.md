<p><img src="docs/icon.png" width="96" height="96" alt=""></p>

# DROPPER

**English** | [Українська](README.uk.md)

Files between iPhone or Android and your computer. Point the phone’s camera at the QR code, and photos, videos and documents travel over your own Wi-Fi. There is nothing to install on the phone.

### [Download DROPPER-Setup.exe](https://logo-ua.github.io/dropper/download/DROPPER-Setup.exe)

Version 2.2.0, 4.4 MB. Windows 10 and 11, 64-bit.<br>
Website with a live demo: **[logo-ua.github.io/dropper](https://logo-ua.github.io/dropper/)**

[![DROPPER: files between your phone and Windows](docs/shots/scan-en.webp)](https://logo-ua.github.io/dropper/)

## Installing

1. **Open DROPPER-Setup.exe.** Windows may say that it does not know the publisher, because the installer has no paid signature. Press “More info”, then “Run anyway”.
2. **Press Install.** Choose a language and press the one big button. Windows will ask for administrator rights: the installer adds a firewall rule that lets in only devices of your own network.
3. **Point the camera at the code.** Open DROPPER and scan the code with the phone. If the phone asks about the local network, allow it.

If the browser refuses to keep an `.exe` file, take [the same installer in a ZIP archive](https://logo-ua.github.io/dropper/download/DROPPER-Setup.zip).

## What it can do

- **No app on the phone.** The page works in the browser of an iPhone or Android. Put it on the Home Screen, and next time you will not need the code.
- **Whole folders.** A folder from the computer arrives on the phone as one ZIP archive.
- **A lost connection.** If it breaks while the phone is sending, the file goes on from where it stopped.
- **Only those you let in.** The address in the code is secret. Replace the code, and phones with the old one lose access.
- **Straight from Explorer.** Right-click a file and choose “Send to”, then DROPPER.
- **Open source.** The code is published under the MIT License.

## What goes online

Files go straight from one device to the other and never leave your network. There is no cloud and no account. Inside the network the connection is not encrypted, so use DROPPER at home rather than on public Wi-Fi.

Made by [Gamer Centre](https://logo.ua). News: [t.me/Gamer_Centre](https://t.me/Gamer_Centre).

iPhone is a trademark of Apple Inc., Android is a trademark of Google LLC. DROPPER is not affiliated with them.

## Source code

DROPPER is a small web server inside the home network. The phone opens its page from the QR code, so no app is needed there. The window on the computer is a Svelte page inside Microsoft Edge WebView2, the rest is Rust and Tauri 2.

The program used to be called “Крапля” (Kraplia), then FLIQ, so `kraplia` and `app.kraplia` still turn up inside. These are old internal names, and the settings of existing users depend on them.

### Building

It is built on Linux, straight for Windows. Checked on Ubuntu 24.04 with Rust 1.100, Node.js 22 and NSIS 3.09. Rust is installed with [rustup](https://rustup.rs), Node.js comes from [nodejs.org](https://nodejs.org). On a Windows computer the same should work in Ubuntu 24.04 inside WSL, but this has not been tried yet.

```sh
sudo apt install g++-mingw-w64-x86-64-posix nsis
rustup target add x86_64-pc-windows-gnu

(cd ui && npm ci && npm run build)       # both pages: for the window and for the phone
(cd src-tauri && cargo build --release --target x86_64-pc-windows-gnu --features tauri/custom-protocol)
setup/pack.sh                            # DROPPER-Setup.exe and DROPPER-Setup.zip
```

The finished program is `src-tauri/target/x86_64-pc-windows-gnu/release/dropper.exe`. It needs `WebView2Loader.dll` next to it; Cargo puts it there by itself.

The window can also be seen without the program: `cd ui && npx vite --mode demo`, then `http://localhost:5198/?lang=en&scene=receiving` (the scenes are listed in `ui/src/desktop/mock.ts`). The page of the phone is shown by the real server without a window:

```sh
LANGUAGE_CODE=en cargo run --manifest-path core/Cargo.toml --example serve -- <folder for received files> [files for the phone…]
```

### What is where

| Folder | What is in it |
|---|---|
| `ui/src/desktop` | the window on the computer; `mock.ts` holds made-up scenes for the browser |
| `ui/src/phone` | the page the phone opens: `outbox.svelte.ts` sends files, `link.svelte.ts` keeps the connection |
| `ui/src/shared`, `ui/src/dash` | what both pages share; the look shared by all Gamer Centre programs |
| `ui/public-phone` | the icon and the description of the page for the phone’s Home Screen |
| `core/src` | the server without a window: `server.rs` is what the phone talks to, `hub.rs` is what is on the way now, `net.rs` is the address the phone can see, `zip.rs` sends a folder as an archive |
| `src-tauri/src` | the program: the window, the icon next to the clock, notifications; `firewall.rs` is the firewall rule |
| `setup` | the installer, shared by all the programs: the script `setup.nsi`, the part of DROPPER in `apps/dropper.nsh`, the window `gc.dll` (code in `gc.cpp`) |
| `native` | what draws the window of the installer: colours, shapes, font |
| `tools/licenses.py` | gathers the licences of third-party parts into `src-tauri/windows/licenses.txt` |

The page of the phone gets into the program while `core` is being built, so `npm run build` always comes first.

### Changing things

- Words in five languages: `ui/src/desktop/words.ts` (the window), `ui/src/phone/words.ts` (the phone), `src-tauri/src/words.rs` and `core/src/words.rs`.
- Colours: `ui/src/dash/theme.css` and `ui/src/phone/theme.css`. Icon: `src-tauri/icons` and `ui/public-phone`.
- Version number: `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `ui/package.json`, `setup/pack.sh`.
- Words, colours, marks and the installer are made for all the programs at once by the `dash` folder of a separate archive, `DASH-source.zip`, which is not part of this repository.

### Checks

On Linux they need a few more packages:

```sh
sudo apt install g++ libwebkit2gtk-4.1-dev librsvg2-dev libayatana-appindicator3-dev libxdo-dev

cargo test --manifest-path core/Cargo.toml         # the phone sends and takes files, the connection breaks and comes back
cargo test --manifest-path src-tauri/Cargo.toml
```

### Where it lives on a computer

- Program: `C:\Program Files\DROPPER`. The installer asks for administrator rights because it adds a firewall rule that lets devices of the home network reach DROPPER
- Settings: `%LOCALAPPDATA%\app.kraplia`
- Language: `HKCU\Software\Gamer Centre\DROPPER`, value `Language` (`en`, `uk`, `ru`, `ro`, `he`); without it the program speaks English

### Third-party parts

Their licences are gathered in [`src-tauri/windows/licenses.txt`](src-tauri/windows/licenses.txt): Tauri, axum and other Rust libraries, uqr, the fonts Exo 2 and Rubik, Phosphor icons, Svelte.

### Licence

The code of DROPPER is under the [MIT License](LICENSE): you may use it, change it and pass it on, as long as that text stays with it. Third-party parts keep their own licences, listed above.

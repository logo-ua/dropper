<p><img src="docs/icon.png" width="96" height="96" alt=""></p>

# DROPPER

[English](README.md) | **Українська**

Файли між iPhone чи Android і комп’ютером. Наведіть камеру телефона на QR-код, і фото, відео та документи підуть через ваш власний Wi-Fi. На телефон нічого встановлювати не треба.

### [Завантажити DROPPER-Setup.exe](https://logo-ua.github.io/dropper/download/DROPPER-Setup.exe)

Версія 2.2.0, 4,4 МБ. Windows 10 і 11, 64-розрядна.<br>
Сайт із живим показом: **[logo-ua.github.io/dropper](https://logo-ua.github.io/dropper/uk/)**

[![DROPPER: файли між телефоном і Windows](docs/shots/scan-uk.webp)](https://logo-ua.github.io/dropper/uk/)

## Встановлення

1. **Відкрийте DROPPER-Setup.exe.** Windows може сказати, що не знає видавця, бо інсталятор не має платного підпису. Натисніть «Докладніше», а тоді підтвердьте запуск.
2. **Натисніть «Встановити».** Оберіть мову й натисніть одну велику кнопку. Windows попросить прав адміністратора: інсталятор додає правило брандмауера, яке впускає лише пристрої вашої мережі.
3. **Наведіть камеру на код.** Відкрийте DROPPER і наведіть камеру телефона на код. Якщо телефон запитає про локальну мережу, дозвольте.

Якщо браузер не хоче зберігати файл `.exe`, візьміть [той самий інсталятор в архіві ZIP](https://logo-ua.github.io/dropper/download/DROPPER-Setup.zip).

## Що вміє

- **Без застосунку на телефоні.** Сторінка працює в браузері iPhone чи Android. Винесіть її на початковий екран, і наступного разу код не знадобиться.
- **Цілі папки.** Папка з комп’ютера прийде на телефон одним архівом ZIP.
- **Урвався зв’язок.** Якщо зв’язок зник, поки телефон надсилає файл, передача продовжиться з того самого місця.
- **Лише ті, кого ви впустили.** Адреса в коді таємна. Замініть код, і телефони зі старим втратять доступ.
- **Просто з Провідника.** Клацніть файл правою кнопкою, оберіть «Надіслати», а тоді DROPPER.
- **Відкритий код.** Код опубліковано за ліцензією MIT.

## Що йде в мережу

Файли йдуть напряму з пристрою на пристрій і не виходять за межі вашої мережі. Ні хмари, ні облікового запису. Усередині мережі з’єднання не шифрується, тож користуйтеся DROPPER удома, а не в публічному Wi-Fi.

Зробив [Gamer Centre](https://logo.ua). Новини: [t.me/Gamer_Centre](https://t.me/Gamer_Centre).

iPhone є торговельною маркою Apple Inc., Android є торговельною маркою Google LLC. DROPPER із ними не пов’язаний.

## Вихідний код

Файли між iPhone/Android і комп’ютером з Windows 10 чи 11 (64-розрядною). Раніше програма називалася «Крапля», потім FLIQ, тому всередині досі трапляються `kraplia` і `app.kraplia`: це давні внутрішні назви, від них залежать налаштування користувачів.

DROPPER – невеликий вебсервер у домашній мережі. Телефон відкриває його сторінку за QR-кодом, застосунок на телефоні не потрібен. Вікно на комп’ютері – сторінка на Svelte у Microsoft Edge WebView2, решта – Rust і Tauri 2.

### Як зібрати

Збирається на Linux одразу для Windows. Перевірено на Ubuntu 24.04 з Rust 1.100, Node.js 22 і NSIS 3.09. Rust ставить [rustup](https://rustup.rs), Node.js береться з [nodejs.org](https://nodejs.org). На комп’ютері з Windows те саме має працювати в Ubuntu 24.04 усередині WSL, але там ще не пробували.

```sh
sudo apt install g++-mingw-w64-x86-64-posix nsis
rustup target add x86_64-pc-windows-gnu

(cd ui && npm ci && npm run build)       # обидві сторінки: для вікна й для телефона
(cd src-tauri && cargo build --release --target x86_64-pc-windows-gnu --features tauri/custom-protocol)
setup/pack.sh                            # DROPPER-Setup.exe і DROPPER-Setup.zip
```

Готова програма лежить у `src-tauri/target/x86_64-pc-windows-gnu/release/dropper.exe`. Поруч має бути `WebView2Loader.dll`: Cargo кладе його туди сам.

Вікно можна дивитися й без програми: `cd ui && npx vite --mode demo`, далі `http://localhost:5198/?lang=uk&scene=receiving` (сцени перелічено в `ui/src/desktop/mock.ts`). Сторінку телефона показує справжній сервер без вікна:

```sh
LANGUAGE_CODE=uk cargo run --manifest-path core/Cargo.toml --example serve -- <папка для отриманих> [файли для телефона…]
```

### Що де лежить

| Папка | Що в ній |
|---|---|
| `ui/src/desktop` | вікно на комп’ютері; `mock.ts` – вигадані сцени для браузера |
| `ui/src/phone` | сторінка, яку відкриває телефон: `outbox.svelte.ts` надсилає файли, `link.svelte.ts` тримає зв’язок |
| `ui/src/shared`, `ui/src/dash` | спільне для обох сторінок; спільний вигляд усіх програм Gamer Centre |
| `ui/public-phone` | іконка й опис сторінки для початкового екрана телефона |
| `core/src` | сервер без вікна: `server.rs` – з чим говорить телефон, `hub.rs` – що зараз у дорозі, `net.rs` – яка адреса видна телефонові, `zip.rs` – папка їде архівом |
| `src-tauri/src` | програма: вікно, значок біля годинника, сповіщення; `firewall.rs` – правило брандмауера |
| `setup` | інсталятор, спільний для всіх програм: сценарій `setup.nsi`, частина DROPPER у `apps/dropper.nsh`, вікно `gc.dll` (код у `gc.cpp`) |
| `native` | художник вікна інсталятора: кольори, форми, шрифт |
| `tools/licenses.py` | збирає ліцензії чужих частин у `src-tauri/windows/licenses.txt` |

Сторінка телефона потрапляє всередину програми під час збирання `core`, тому спершу завжди `npm run build`.

### Як змінювати

- Слова п’ятьма мовами: `ui/src/desktop/words.ts` (вікно), `ui/src/phone/words.ts` (телефон), `src-tauri/src/words.rs` і `core/src/words.rs`.
- Кольори: `ui/src/dash/theme.css` і `ui/src/phone/theme.css`. Іконка: `src-tauri/icons` та `ui/public-phone`.
- Номер версії: `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `ui/package.json`, `setup/pack.sh`.
- Слова, кольори, знаки й інсталятор для всіх програм разом робить папка `dash` з окремого архіву `DASH-source.zip`.

### Перевірки

На Linux вони потребують ще кількох пакетів:

```sh
sudo apt install g++ libwebkit2gtk-4.1-dev librsvg2-dev libayatana-appindicator3-dev libxdo-dev

cargo test --manifest-path core/Cargo.toml         # телефон надсилає й забирає файли, зв’язок уривається й повертається
cargo test --manifest-path src-tauri/Cargo.toml
```

### Де програма лежить на комп’ютері

- Програма: `C:\Program Files\DROPPER`. Інсталятор просить прав адміністратора, бо додає правило брандмауера: пропускати до DROPPER пристрої домашньої мережі
- Налаштування: `%LOCALAPPDATA%\app.kraplia`
- Мова: `HKCU\Software\Gamer Centre\DROPPER`, значення `Language` (`en`, `uk`, `ru`, `ro`, `he`); без нього програма говорить англійською

### Чужі частини

Їхні ліцензії зібрано в `src-tauri/windows/licenses.txt`: Tauri, axum та інші бібліотеки Rust, uqr, шрифти Exo 2 і Rubik, значки Phosphor, Svelte.

### Ліцензія

Код DROPPER опубліковано за [ліцензією MIT](LICENSE): його можна використовувати, змінювати й поширювати, якщо зберегти текст ліцензії. Чужі частини лишаються під своїми ліцензіями, їх названо вище.

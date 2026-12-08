<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" alt="" />

# رتّب · Rattib

**Keeps your Downloads folder organized by itself — macOS & Windows**
**بيرتّب فولدر الـ Downloads لوحده — على الماك والويندوز**

[⬇️ Download / تحميل](../../releases/latest)

<img src="docs/screenshot.png" alt="Rattib main window" width="860" />

</div>

---

## English

Rattib sorts everything in your Downloads folder into folders **inside Downloads itself**: PDFs with PDFs, images with images, PSDs with PSDs, similar formats together, and loose folders in their own `Folders` folder.

### Features
- **19 categories** built for designers and everyone else: PDFs, Images, RAW Photos, Photoshop (PSD/PSB), Vector (AI/EPS/SVG), Design Files, Brushes & Presets, Fonts, Videos, Audio, Archives, Installers (`.dmg`, `.exe`, `.msi`…), Documents, Presentations, Spreadsheets, 3D & HDRI, Code, Folders, Other.
- **Preview before anything moves** — search it, filter by category, and click a file to skip it (it stays where it is, also for auto-organize).
- **Undo** the last organize at any time. Nothing is ever deleted or overwritten — duplicate names get “(2)”, “(3)”…
- **Auto-organize** new downloads. It waits until a download has finished (`.crdownload`, `.part`, … are left alone).
- Optional **split by format** (`Images/PNG`, `Images/JPG`) and **a folder per month** (`Images/2026-12`).
- **Custom rules**: send any extension to any category (e.g. `txt → Code`).
- Lives in the **menu bar / system tray**, can **start at login**, and sends a notification after auto-organizing.
- Arabic and English interface. Works on any folder, not just Downloads.

### Install
**macOS** — download the `.dmg` from [Releases](../../releases/latest) and drag Rattib to Applications.
The app isn't signed with an Apple Developer ID yet, so the first time: right-click Rattib → **Open** → **Open**. If macOS says the app “is damaged”, run:
```bash
xattr -dr com.apple.quarantine /Applications/Rattib.app
```
On first run macOS asks for permission to access Downloads — click **Allow**.

**Windows** — download `Rattib_x.y.z_x64-setup.exe` from [Releases](../../releases/latest) and run it. If SmartScreen shows “Windows protected your PC”, click **More info → Run anyway**.

---

## العربي

رتّب بيقسّم كل حاجة في الـ Downloads لفولدرات **جوه الـ Downloads نفسه**: الـ PDF لوحدها، الصور لوحدها، الـ PSD لوحدها، الصيغ اللي شبه بعض مع بعض، والفولدرات في فولدر `Folders`.

### المميزات
- **19 نوع** معمولين للديزاينرز ولأي حد: PDF، صور، RAW، فوتوشوب، فيكتور (AI/EPS/SVG)، خطوط، براشات وأكشنز، فيديوهات، صوتيات، ملفات مضغوطة، برامج (`.dmg` و`.exe`)، مستندات، عروض، جداول، 3D و HDRI، أكواد، فولدرات، وحاجات تانية.
- **معاينة قبل أي نقل**: تقدر تدوّر، وتفلتر بالنوع، وتدوس على أي ملف عشان تتخطاه ويفضل مكانه.
- **تراجع** عن آخر ترتيب في أي وقت. مفيش أي ملف بيتمسح أو يتكتب فوقه، والأسامي المتكررة بياخدوا رقم.
- **ترتيب تلقائي** لأي حاجة جديدة تنزل، وبيستنى لحد ما التحميل يخلص.
- تقسيم اختياري **حسب الصيغة** (`Images/PNG`) أو **حسب الشهر** (`Images/2026-12`).
- **قواعد مخصّصة**: ابعت أي امتداد لأي نوع.
- بيفضل في **شريط القوائم / الـ tray**، ويقدر يفتح مع تشغيل الجهاز، ويبعت إشعار بعد الترتيب التلقائي.
- واجهة عربي وإنجليزي.

### التثبيت
**ماك**: نزّل ملف `.dmg` من [Releases](../../releases/latest) واسحب رتّب لـ Applications. أول مرة: كليك يمين ← **Open** ← **Open**. ولو قالك إن الـ app «damaged» شغّل الأمر اللي فوق في الـ Terminal.

**ويندوز**: نزّل `Rattib_x.y.z_x64-setup.exe` وشغّله. لو ظهرت رسالة SmartScreen دوس **More info ← Run anyway**.

---

## Build from source
Requires [Rust](https://rustup.rs) and [Node.js](https://nodejs.org).
```bash
npm install
npm run dev      # run the app
npm run build    # build installers into src-tauri/target/release/bundle
cargo test --manifest-path src-tauri/Cargo.toml   # organizer tests
```
Releases are built by GitHub Actions: push a tag like `v1.0.1` and the macOS (universal) and Windows installers appear on the Releases page.

Built with [Tauri](https://tauri.app). Fonts: Inter and Space Mono (SIL Open Font License).

## License
[MIT](LICENSE)

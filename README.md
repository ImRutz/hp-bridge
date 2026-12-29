<div align="center">

<img src="assets/icon.png" alt="HPBridge" width="112" />

# HPBridge Desktop

**HP Android ↔ PC dalam satu aplikasi desktop native.**
Rust + egui · tanpa browser · tanpa server · tanpa internet.

[![Download](https://img.shields.io/badge/download-v1.0.0%20portable-2ea44f?logo=github)](https://github.com/ImRutz/hp-bridge/releases/latest)
[![Tests](https://img.shields.io/badge/tests-38%20passed-2ea44f)](#pengujian)
[![Rust](https://img.shields.io/badge/Rust-1.100-000000?logo=rust&logoColor=white)](Cargo.toml)
[![egui](https://img.shields.io/badge/egui-0.38-1f6feb)](Cargo.toml)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0078d4?logo=windows&logoColor=white)](#menjalankan)
[![License](https://img.shields.io/badge/license-MIT-2ea44f)](LICENSE)

Notifikasi · Layar · **Remote kontrol ±30 fps** · Berkas · Cadangan foto · Clipboard · Catatan

</div>

![Ringkasan](docs/screenshots/home.png)

## Kenapa HPBridge?

- **Native dan ringan** — satu `hp-bridge.exe` ±10 MB, bukan Electron atau tab browser. Semua operasi berat (`adb`, streaming layar, backup) jalan di thread latar sehingga UI tidak pernah membeku.
- **Remote HP yang benar-benar terasa lokal** — `screenrecord` H.264 di HP → didekode `ffmpeg` → MJPEG hingga **30 fps**. Klik = tap, geser = swipe, tahan = long-press, scroll mouse = gulir, plus tombol Back/Home/Recents/Power/Volume dan ketik teks dari keyboard PC.
- **Hidup bersama layar mati dan layar kunci** — saat HP tidur aplikasi menawarkan tombol **Bangunkan Layar**; saat lockscreen aman muncul peringatan alih-alih pratinjau hitam misterius.
- **Mode demo lengkap** — tanpa HP tersambung, seluruh 10 halaman bisa dicoba dengan perangkat simulasi (Xiaomi 15 Demo): notifikasi sintetis, berkas virtual, 5 foto contoh, clipboard.
- **Privasi total** — nol telemetri, nol server; data tersimpan atomik di `store.json` lokal dan hanya berbicara dengan `adb` milikmu sendiri.
- **Teruji di perangkat nyata** — Infinix HOT 20S (Android 12 / XOS) lewat USB debugging dan nirkabel `adb tcpip 5555`, termasuk riset performa `screencap` vs `screenrecord` yang terdokumentasi di bawah.

## Fitur

| Halaman | Yang bisa dilakukan |
| --- | --- |
| **Ringkasan** | Kartu perangkat aktif (model, baterai + suhu, penyimpanan, Android, koneksi), 4 aksi cepat, pratinjau layar HP, notifikasi terbaru, dan catatan cepat. |
| **Notifikasi** | Cermin notifikasi HP (`dumpsys notification`): filter Semua / Aktif / Diabaikan, chip per aplikasi, pencarian, abaikan aplikasi (bisukan), hapus notifikasi (mode demo), hapus semua riwayat. Notifikasi baru memunculkan toast (kecuali aplikasi yang diabaikan). |
| **Layar HP** | Tangkapan layar langsung dari HP (`screencap`), tombol **Ambil Ulang**, dan **Simpan PNG** ke PC. |
| **Remote HP** | Siaran layar langsung + kendali penuh dari PC. **Siaran cepat (H.264)**: `adb exec-out screenrecord` direkam encoder hardware HP lalu didekode `ffmpeg` bawaan → hingga **30 fps** (angka fps rendah saat layar diam karena Android hanya mengirim frame ketika isi layar berubah; naik saat ada gerakan). Fallback otomatis ke `screencap -p` (±1–2 fps) bila ffmpeg tidak ada / screenrecord gagal. Kendali: **klik = tap**, **geser = swipe**, **tahan ≥ 0,5 dtk = tekan lama**, **scroll mouse = gulir**; tombol **Kembali / Home / Recents / Power / Volume ±**; kolom **Ketik ke HP** (+ Enter); **Hentikan Live / Mulai Live**. **Saat layar HP mati**, Remote HP tetap bisa diakses: tampil tombol **Bangunkan Layar** (kirim `KEYCODE_WAKEUP` lewat adb — atau tombol Power) untuk menyalakan layar HP dari jauh; stream langsung mulai sendiri begitu layar menyala. Kunci PIN/pola dibuka dari pratinjau (ketuk angka PIN lalu Enter) atau di HP. Koordinat sentuh dipetakan ke resolusi asli HP (mis. 1080×2460) walau frame dikirim 540×1230. Butuh perangkat fisik (mode demo hanya layar contoh). |
| **Berkas** | Penjelajah `/sdcard`: buka folder (breadcrumb), **Unduh** berkas ke folder `downloads` di PC, **Unggah** berkas dari PC (nama otomatis dirapikan bila bentrok), **Folder baru**, dan hapus berkas/folder (dengan konfirmasi). |
| **Cadangan Foto** | Salin foto dari `DCIM/Camera` dan `Pictures/Screenshots` ke folder cadangan di PC. Hanya foto baru (nama + ukuran) yang disalin; galeri menampilkan thumbnail, ukuran, dan waktu. Mendukung **backup otomatis** berkala dan folder cadangan kustom. |
| **Clipboard** | Lihat isi clipboard HP, **Ambil dari HP** ke riwayat, **Kirim ke HP** dari PC, salin ulang, kirim ulang, dan bersihkan riwayat (maks. 100 item, tanpa duplikat berurutan). |
| **Catatan** | Catatan cepat lokal: simpan, sematkan (pin) di atas, hapus. Tersimpan permanen di `store.json`. |
| **Perangkat** | Daftar perangkat `adb`, sambung lewat Wi-Fi (`IP:port`), putuskan perangkat Wi-Fi, output perintah `adb`, langkah setup USB debugging, serta sakelar mode demo. |
| **Pengaturan** | Ubah folder cadangan, buka folder, backup otomatis + interval, lokasi data aplikasi, dan info aplikasi. |

### Mode demo

Tanpa HP tersambung, aplikasi otomatis memakai **Xiaomi 15 (Demo)** — perangkat simulasi lengkap: 6 notifikasi (plus notifikasi sintetis yang datang tiap ±45 detik), layar contoh, sistem berkas virtual, 5 foto contoh, dan clipboard. Semua fitur bisa dicoba tanpa perangkat. Mode ini bisa dipaksa lewat `--demo` atau sakelar di halaman **Perangkat**.

### Tampilan

| | |
| --- | --- |
| ![Notifikasi](docs/screenshots/notifications.png) | ![Layar HP](docs/screenshots/screen.png) |
| ![Berkas](docs/screenshots/files.png) | ![Cadangan Foto](docs/screenshots/photos.png) |
| ![Clipboard](docs/screenshots/clipboard.png) | ![Catatan](docs/screenshots/notes.png) |
| ![Remote HP](docs/screenshots/remote.png) | ![Perangkat](docs/screenshots/device.png) |
| ![Pengaturan](docs/screenshots/settings.png) | |

## Menjalankan

### Biner siap pakai

Unduh dari **[Releases](https://github.com/ImRutz/hp-bridge/releases/latest)**:

- `hp-bridge-v1.0.0-windows-x64-portable.zip` (±47 MB) — **disarankan**, sudah berisi `hp-bridge.exe` + `adb.exe` + `ffmpeg.exe` + NOTICE. Ekstrak lalu jalankan `hp-bridge.exe`.
- `hp-bridge.exe` (±10 MB) — hanya executable; ambil tools lewat skrip di bawah atau letakkan manual.
- `SHA256SUMS.txt` — checksum SHA-256.

Atau bangun sendiri:

```powershell
cargo build --release
.\target\release\hp-bridge.exe
```

`hp-bridge.exe` (±10 MB) berdiri sendiri. `adb.exe` dan `ffmpeg.exe` **tidak ikut di-commit** (ukurannya besar), jadi ambil sekali dengan skrip:

```powershell
powershell -ExecutionPolicy Bypass -File tools\get-tools.ps1
```

Skrip itu mengunduh Android SDK Platform-Tools resmi dari Google ke `tools\platform-tools` dan build `ffmpeg essentials` dari gyan.dev ke `tools\ffmpeg`. Bisa juga letakkan manual: aplikasi mencari `adb.exe` di folder `platform-tools` sebelah exe, folder `tools\platform-tools` (termasuk induk folder saat dijalankan dari `target\release`), variabel lingkungan `ADB_PATH`, atau `PATH`.

`ffmpeg.exe` (build `ffmpeg 9.1 essentials` dari gyan.dev, GPL v3 — lihat `tools\ffmpeg\NOTICE.txt`) untuk siaran cepat Remote HP. Dicari di folder `ffmpeg` / `tools\ffmpeg` (termasuk induk folder), variabel `FFMPEG_PATH`, atau `PATH`; lisensi & versinya ada di `tools\ffmpeg\NOTICE.txt`. Tanpa ffmpeg, Remote HP tetap jalan memakai fallback `screencap` (±1–2 fps).

### Dari source

- Rust stable (edisi 2021, diuji pada rustc 1.100 / Windows x86_64 MSVC)
- Tanpa tools sekalipun aplikasi tetap kompilasi dan bisa dijelajahi dalam **mode demo** (`--demo`).
- `cargo run --release` — dependensi: `eframe`/`egui` 0.38 (renderer glow), `serde`/`serde_json`, `image`, `rfd` (dialog berkas native), `chrono`.

### Opsi baris perintah

```
hp-bridge [--demo] [--page <slug>] [--data-dir <folder>] [--size 1280x820] [--pos 40,40] [--maximized]
```

- `--demo` — paksa perangkat simulasi
- `--page` — halaman awal: `home`, `notifications`, `screen`, `remote`, `files`, `photos`, `clipboard`, `notes`, `device`, `settings`
- `--data-dir` — folder data (default `%APPDATA%\HPBridge\data`; bisa juga lewat env `HPBRIDGE_DATA_DIR`)

## Memakai HP Android asli

1. Di HP: **Setelan → Tentang HP** → ketuk **Nomor Bentukan** 7x untuk mengaktifkan **Opsi Pengembang**.
2. Aktifkan **Debugging USB**, sambungkan kabel data, lalu pilih **Izinkan** untuk sidik jari RSA komputer.
3. Aplikasi mendeteksi perangkat dalam ±4 detik (atau tekan **Segarkan**). Semua fitur langsung memakai perangkat fisik, bukan demo.
4. Tanpa kabel: di halaman **Perangkat** isi IP + port (default `5555`) lalu **Sambungkan** — atau jalankan `adb tcpip 5555` sekali saat masih tersambung USB.

Catatan kompatibilitas: pembacaan/penulisan clipboard lewat adb (`cmd clipboard get-text` / `set-text`) hanya didukung sebagian ROM; jika tidak didukung, aplikasi menampilkan pesan yang jelas dan fitur lain tetap berjalan. Format keluaran `dumpsys notification` dan `ls -l` bisa berbeda antar merek HP; parser sudah menangani variasi umum (tanggal ISO toybox, `ClipData`, `android.bigText`, teks notifikasi multi-baris, dsb.).

### Teruji dengan perangkat nyata

- **Infinix HOT 20S (X6827, Android 12 / XOS)** — diuji 28 Des 2026 lewat USB debugging dan **debugging nirkabel Wi-Fi** (`adb tcpip 5555`): deteksi perangkat, model, baterai (level + suhu + status pengisian), penyimpanan (`df -k /data`), sinkronisasi notifikasi (termasuk teks multi-baris ala Gmail/Telegram yang di `dumpsys` tercetak mentah dengan newline), tangkapan layar (`screencap -p`), daftar berkas `/sdcard` format toybox.
- **Remote HP** diuji langsung di perangkat yang sama lewat Wi-Fi: tap & swipe & tombol Power (layar HP benar-benar mati/nyala) & kirim teks — semuanya diteruskan sebagai `input tap / swipe / keyevent / text`, terverifikasi lewat `dumpsys` di HP (mis. tap tombol Home di pratinjau → aplikasi foreground pindah dari Play Store ke launcher). **Siaran cepat H.264**: `screenrecord` 540×1230@6 Mbps + ffmpeg → 30–60 frame/detik saat layar bergerak (UI membatasi 30 fps), latensi frame pertama ±0,3 dtk; layar diam = frame jarang (Android tidak meng-encode frame identik). Kenapa `screencap` lambat: di HP ini `screencap -p` ke file butuh **1,8 dtk** (kompresi PNG 1080×2460 di CPU HP), sedangkan transfer Wi-Fi 2,4 MB hanya ±0,3 dtk (7,8 MB/s) — jadi encode PNG di HP-lah bottleneck 1–2 fps.
- **Layar HP mati / terkunci (bug ditemukan & diperbaiki 28 Des 2026)**: `screenrecord` yang dimulai saat layar mati tetap meng-encode gambar hitam walau layar kemudian dinyalakan — dulu pratinjau bisa "beku hitam" sampai 160 dtk. Sekarang stream memantau status layar (`dumpsys power` → `mWakefulness=`): selama layar mati pipeline **tidak dijalankan** (hemat baterai HP, UI menampilkan petunjuk "Layar HP mati — nyalakan layar HP"), dan begitu layar menyala pipeline dimulai ulang otomatis (±1 dtk) lalu frame muncul. Bila layar dimatikan di tengah siaran, monitor mengakhiri pipeline dan menunggu layar menyala lagi. Ada juga watchdog: layar menyala tapi tidak ada data ≥ 9 dtk → pipeline di-restart.
- **Bangunkan dari jauh**: saat layar mati, kartu pratinjau menampilkan tombol **Bangunkan Layar** (`input keyevent 224`) — teruji di Infinix: klik tombol saat HP tidur → `mWakefulness` jadi `Awake` dan pratinjau menampilkan lockscreen ±3,7 dtk kemudian. Jangan menambahkan `wm dismiss-keyguard` setelah wake: di HP XOS ini perintah itu membuat tampilan yang direkam `screenrecord` menjadi hitam total walau status tetap `Awake` (sudah diuji: tanpa dismiss → frame asli brightness normal; dengan dismiss → semua frame hitam). PIN/pola tetap harus dibuka sendiri oleh pengguna — aplikasi tidak melewati kunci layar.
- **Layar PIN/pola dilindungi Android (secure window)**: jika pengguna swipe-up di pratinjau saat lockscreen tampil, HP menampilkan layar PIN/Pola; Android memblokir tangkapan layar atas layar itu — `screenrecord` merekam **hitam** dan `screencap` gagal (file 0 byte; terverifikasi 28 Des 2026 di Infinix: `dumpsys window` menunjukkan `mDreamingLockscreen=true`, file screencap 0 byte). Aplikasi memantau keyguard (`mDreamingLockscreen=` dari `dumpsys window`, digabung dalam satu panggilan probe dengan `mWakefulness=`) dan menampilkan peringatan kuning **di atas pratinjau**: "Layar kunci HP tampil. PIN/pola dilindungi Android: swipe-up di sini memunculkan layar PIN yang terekam hitam. Buka kunci langsung di HP…". Setelah HP dibuka kuncinya di HP, keyguard hilang → peringatan hilang dan stream kembali menampilkan layar HP. Catatan: lockscreen HP ini auto-sleep ±9–10 dtk setelah layar menyala bila tidak ada interaksi.
- Saat aplikasi ditutup normal, `on_exit` menghentikan stream dan mematikan proses anak (`adb` + `ffmpeg`); `exec-out screencap -p` sesekali kosong/terpotong di Wi-Fi, jadi fallback mencoba ulang sampai 3 kali dan hanya menerima PNG lengkap (chunk `IEND`).
- Keterbatasan ROM ini: `cmd clipboard` tidak diimplementasikan (`No shell command implementation.`), sehingga halaman **Clipboard** menampilkan pesan bahwa baca/kirim clipboard lewat adb tidak tersedia — fitur lain berjalan normal.
- Batasan Remote pada perangkat terkunci: `input …` berjalan di atas lockscreen. Layar terkunci yang memakai PIN/pola tidak bisa dibuka lewat API publik Android (harus dibuka manual di HP); setelah terbuka, tap/swipe/ketik bekerja penuh. `input text` hanya mendukung karakter ASCII (emoji/aksara non-ASCII diabaikan — ketik langsung di HP untuk itu).

## Data & privasi

Semua data tersimpan lokal di folder data (default `%APPDATA%\HPBridge\data`):

```
data/
├─ store.json            # notifikasi, aplikasi diabaikan, clipboard, catatan, indeks cadangan, pengaturan
├─ backups/photos/       # foto hasil cadangan (bisa dipindah lewat Pengaturan)
├─ downloads/            # berkas yang diunduh dari HP
└─ store.json.tmp        # penulisan sementara (atomik: tulis lalu rename)
```

Tidak ada telemetri dan tidak ada koneksi jaringan selain yang dilakukan `adb` ke perangkat milikmu sendiri.

## Arsitektur

```
src/
├─ main.rs        # entry point, parsing CLI, opsi jendela (ikon, ukuran)
├─ app.rs         # state UI, event loop worker, toast, modal, tema
├─ app/pages.rs   # render 10 halaman + sidebar + topbar (+ Remote: preview live, gesture→tap/swipe, tombol, ketik)
├─ stream.rs      # siaran Remote HP: screenrecord H.264 → ffmpeg → frame MJPEG (fallback screencap -p), pemecah JPEG, cari ffmpeg
├─ theme.rs       # palet warna, font Jakarta + JetBrains Mono, gaya widget
├─ widgets.rs     # tombol, input, toggle, pill, progress bar, ikon garis 24px (digambar manual)
├─ worker.rs      # thread latar: terima Job, kirim Event; poll berkala + auto-backup; meneruskan RemoteStream ke stream.rs (demo tetap in-worker)
├─ core.rs        # otak backend: deteksi perangkat, operasi HP, backup, snapshot untuk UI
├─ real.rs        # backend adb (info, notifikasi, screenshot+retry, ls, cat, push, clipboard, input tap/swipe/key/text)
├─ demo.rs        # perangkat simulasi (FS virtual, notifikasi, clipboard, aset demo)
├─ adb.rs         # pencarian adb.exe + pembungkus perintah dengan timeout
├─ notify.rs      # parser dumpsys notification + katalog nama/warna aplikasi
├─ store.rs       # penyimpanan JSON atomik + logika sinkron notifikasi/riwayat
├─ util.rs        # format waktu/ukuran, runner perintah anti-hang, nama unik
└─ device.rs      # tipe bersama (DeviceInfo, FileEntry, path helpers)
assets/           # ikon aplikasi, font (TTF), demo/screen.png + 5 foto demo
tools/            # gen_demo_assets.py, platform-tools/adb.exe, ffmpeg/ffmpeg.exe, skrip QA Windows
```

- **UI tidak pernah memblokir**: semua operasi adb/disk berjalan di thread `hpb-worker`; UI mengirim `Job` dan membaca `Snapshot`/`Event` lewat channel. Perintah adb dibungkus timeout sehingga tidak bisa menggantung selamanya.
- **Tanpa jendela konsol**: semua proses anak (`adb.exe` untuk perintah biasa maupun stream `screenrecord`, dan `ffmpeg.exe`) dijalankan dengan `CREATE_NO_WINDOW` (`util::hide_window`) — tidak ada jendela cmd hitam yang muncul/berkedip saat aplikasi GUI berjalan.
- **Notifikasi** di-sync tiap beberapa detik: notifikasi baru dicatat + di-toast, yang hilang dari HP ditandai "Sudah hilang" (riwayat tetap disimpan, maks. 400).
- **Cadangan foto** idempoten: indeks `phone_path + size` mencegah salinan ganda; nama berkas di PC dijamin unik.

## Pengujian

```powershell
cargo test          # 38 unit test: parser dumpsys (termasuk teks multi-baris), ls, battery, df, wm size, store, backup, clipboard, sanitasi input teks/remote, klasifikasi tap/swipe/long-press, validasi PNG lengkap, target skala + pemecah frame MJPEG stream, demo FS, dll.
```

Skrip QA visual (Windows, butuh desktop interaktif):

```powershell
# potret satu halaman (mode demo, data dir sementara)
powershell -File tools\qa_shot.ps1 -Page notifications -Out "$env:TEMP\notif.png"

# kendalikan jendela asli dengan klik/keyboard sintetis lalu potret tiap langkah
powershell -File tools\qa_drive.ps1 -Page home -Fresh -ActionList 'wait:4500|click:143,435|wait:800|click:1187,208|wait:3000|shot:galeri'

# tanpa -Demo, qa_drive/qa_shot memakai perangkat fisik yang tersambung (auto: demo bila tidak ada)
powershell -File tools\qa_drive.ps1 -Release -Page remote -ActionList 'wait:4500|drag:459,800,459,330,16,22|wait:2000|shot:remote-swipe'
```

Aksi `qa_drive.ps1`: `wait:<ms>`, `click:<x>,<y>`, `drag:<x1>,<y1>,<x2>,<y2>[,langkah[,jeda_ms]]`, `sendkeys:<teks>`, `key:<kode>`, `shot:<nama>`, `paste:<teks>`.

## Lisensi

Kode proyek: **MIT** — lihat [LICENSE](LICENSE). `tools/platform-tools` berisi `adb` dari Android SDK Platform-Tools (Apache 2.0, lihat `NOTICE.txt` di folder tersebut); `tools/ffmpeg` berisi `ffmpeg 9.1 essentials` dari gyan.dev (GPL v3, lihat `tools/ffmpeg/NOTICE.txt`). Keduanya diunduh pengguna lewat `tools/get-tools.ps1` dan tidak di-commit ke repositori ini.

Terima kasih untuk proyek-proyek hebat yang membuat ini mungkin: [egui/eframe](https://github.com/emilk/egui), [Android Platform Tools](https://developer.android.com/tools/releases/platform-tools), dan [FFmpeg](https://ffmpeg.org/).

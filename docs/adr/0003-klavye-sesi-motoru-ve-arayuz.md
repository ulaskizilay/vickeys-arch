# ADR-0003: Klavye Sesi Motoru ve Masaustu Arayuzu

- **Durum:** Kabul edildi
- **Tarih:** 2026-12-13
- **Ilgili:** ADR-0001, ADR-0002

## Baglam
Kullanicilar HP Victus/OMEN klavyelerinde yalnizca RGB aydinlatma degil, Mechvibes benzeri global tus sesleri de istiyor. Mevcut proje saf Rust ve `vickeys` CLI + `vickeys-daemon` uzerine kurulu; Electron/JS katmani eklemek kurulum boyutunu ve bakim yukunu artirir. Arch Linux'ta hem X11 hem Wayland oturumlarinda calisan, dusuk gecikmeli bir cozum gerekiyor. Ayrica ses paketleri icin Mechvibes ekosistemiyle uyumluluk bekleniyor.

## Degerlendirilen Secenekler
1. **Mechvibes'in kendisini (Electron/JS) yeniden kullanmak** — Hazir ses paketleri ve arayuz. Artilari: hizli baslangic. Eksileri: Node/Chromium bagimliligi, yuksek bellek kullanimi, Rust projesine yabanci ikinci bir teknoloji yigini, global tus yakalama icin ek izin katmani.
2. **Saf Rust: `cpal` + `evdev` + `egui`/`eframe`** — Ses cikisi cpal, global tus yakalama evdev (`/dev/input/event*`), arayuz eframe. Artilari: tek dil, kucuk ikili dosyalar, dogrudan ALSA/PipeWire, ayni workspace ve test duzeni. Eksileri: evdev icin `input` grubu, OGG cozumu icin ek kutuphane.
3. **Yalnizca arka plan servisi, arayuz yok** — En az bagimlilik. Eksileri: paket secimi, cihaz secimi ve izin sorunlarini kullaniciya anlatacak bir yuz yok; mevcut CLI'a ses komutlari sikisir.

## Karar
Secenek 2 secildi. Yeni iki crate eklendi:

- `vickeys-sound`: `synth` (prosedurel switch sentezi), `soundpack` (Mechvibes V2 `config.json` + OGG/WAV dilimleme, V1 `defines` icin en iyi caba), `audio` (cpal, onceden ayrilmis sesli mikser), `listener` (evdev taramasi ve izin hatalari), `settings` (`~/.config/vickeys/sound.toml`) ve `vickeys-soundd` ikilisi.
- `vickeys-ui`: eframe/egui tabanli `vickeys-ui` ikilisi; Ses, Aydinlatma, Klavye ve Hakkinda sekmeleri.

Ses paketleri cihaz ornekleme hizinda onceden render edilir; ses geri cagrimi ayirma (allocation) yapmaz, sabit sesli (voice) havuzu kullanir. Dahili paketler dosya gerektirmeyen deterministik sentezdir (Blue/Brown/Red/Topre), boylece ikili dosyalar kucuk kalir. Mechvibes V2 paketleri tek kayit dosyasini milisaniye `timing` araliklariyla dilimler; yalnizca OGG (lewton) ve WAV cozulur, digerleri acik hata ile reddedilir.

Arayuz ile `vickeys-soundd` ayni `sound.toml` dosyasini paylasir. Arayuz, `$XDG_RUNTIME_DIR/vickeys-soundd.pid` uzerinden servisi algilar ve servis etkinken kendi sesini kapatir; servis hot-reload ile paket/ses/parlaklik degisikliklerini uygular. Cikis aygiti ve haric tutulan klavye listesi degisiklikleri icin yeniden baslatma gerekir.

## Sonuclar
- **Olumlu:** Tek dil ve tek build sistemi; ses motoru donanim olmadan test edilebilir (`audio` mikseri ve `synth` birim testleri). Mechvibes paketleri dogrudan kullanilabilir. Arayuz hem X11 hem Wayland'de calisir.
- **Olumsuz / odunlesimler:** evdev icin `input` grubu zorunlu; OGG disi formatlar (MP3/FLAC) desteklenmez. eframe/glow ikili boyutunu ve GPU bagimliliklarini artirir. Prosedurel sentez, gercek kayit kadar "gercek" hissettirmeyebilir; kullanici kendi Mechvibes paketini yukleyebilir.
- **Riskler ve takip edilmesi gerekenler:** PipeWire/PulseAudio varsayilan aygit degisimleri cpal akisini bozabilir; arayuz yeniden baslatma onerir. Kernel otomatik tekrari (`value == 2`) yok sayilir; aksi halde tus sesi makineli tufek gibi olur. Ileride FLAC destegi ve profil basina ses paketi eslemesi eklenebilir.

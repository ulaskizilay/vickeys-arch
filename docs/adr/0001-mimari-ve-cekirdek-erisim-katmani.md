# ADR-0001: Mimari ve Cekirdek Erisim Katmani

- **Durum:** Kabul edildi
- **Tarih:** 2026-12-13
- **Ilgili:** HP Victus 16-r1xxx (board 8C99), HP WMI 0x20009 (four-zone RGB)

## Baglam
HP Victus (orn. 16-r1xxx, anakart 8C99) ve OMEN dizustu bilgisayarlarin 4 bolgeli RGB klavye aydinlatmasi Windows'ta OMEN Gaming Hub uzerinden HP WMI BIOS arayuzu (`5FB7F034-2C63-45E9-BE91-3D44E2C707E4`, komut `0x20009`) ile yonetilir. Ana hat Linux cekirdegindeki `hp-wmi` surucusu bu modellerin tamaminda `/sys/devices/platform/hp-wmi/` altinda `fourzone` veya `rgb_zones` sysfs dugumlerini acmamaktadir.

Projenin harici ucuncu parti DKMS paketlerine bagimli olmadan, Arch Linux ve CachyOS basta olmak uzere tum Arch tabanli dagitimlarda (ve sysfs acik olan diger Linux dagitimlarinda) calismasi gerekmektedir.

## Degerlendirilen Secenekler
1. **Harici bir DKMS paketine (`hp-omen-linux-module` vb.) bagimli olmak** — Kurulumu zorlastirir, baska projelerin bakimina ve cakisabilecek modullere bagimlilik yaratir.
2. **Sadece userspace'ten `/dev/port` veya dogrudan EC I/O yapmak** — Secure Boot, kernel lockdown ve donanim guvenligi acisindan kirilgan ve tehlikelidir.
3. **Rust userspace + kendi bagimsiz DKMS WMI koprusu + coklu backend soyutlamasi** — Userspace tamamen Rust ile yazilir (`vickeys-core`, `vickeys`, `vickeys-daemon`). Donanim erisimi bir `KeyboardBackend` trait'i arkasina alinir:
   - `vickeys-dkms` kendi bagimsiz C cekirdek modulunu saglar (Linux cekirdek modulu API'si C ve GPL-2.0-only gerektirir), `/sys/class/vickeys/kbd_rgb/` altinda temiz bir sysfs arayuzu acar.
   - Ayni zamanda upstream `hp-wmi` veya standart `/sys/class/leds/` sysfs dugumleri mevcutsa bunlari da otomatik algilar.
   - Test ve onizleme icin bellek-ici (mock) backend saglar.

## Karar
Secenek 3 secilmistir. Cunku Linux cekirdek alaninda WMI BIOS cagrilarini guvenli yapmanin tek resmi yolu cekirdek modulu (`wmi_evaluate_method`) kullanmaktir; kendi kucuk ve odakli `vickeys-dkms` modulumuzu saglamak harici paket bagimliligini tamamen ortadan kaldirir, `KeyboardBackend` soyutlamasi ise userspace mantiginin donanimdan bagimsiz test edilmesini ve farkli dagitimlarda calismasini saglar.

## Sonuclar
- **Olumlu:** Harici surucu bagimliligi yok; SOLID (Dependency Inversion) geregi cekirdek katmani ile animasyon/CLI mantigi tamamen ayrilir.
- **Olumsuz / odunlesimler:** Cekirdek modulu Linux geregi `GPL-2.0-only` lisansli ayri bir `dkms/` alt dizininde yer alir; userspace `MIT` lisanslidir.
- **Riskler ve takip edilmesi gerekenler:** Farkli HP Victus/OMEN BIOS surumlerinde WMI `0x20009` tampon formati degisebilir; bu nedenle DKMS modulu guvenli uzunluk ve hata kontrolleriyle yazilmalidir.

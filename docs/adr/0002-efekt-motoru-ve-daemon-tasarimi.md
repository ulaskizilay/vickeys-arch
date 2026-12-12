# ADR-0002: Efekt Motoru ve Daemon Tasarimi

- **Durum:** Kabul edildi
- **Tarih:** 2026-12-13
- **Ilgili:** ADR-0001

## Baglam
HP Victus 4 bolgeli RGB donanimi sabit 4 bolge (Left, Center, Right, WASD) icin RGB renk degeri ve global parlaklik alir; OMEN Gaming Hub'daki Wave, Radial, Breathing ve Spectrum gibi dinamik efektler donanima surekli renk kareleri gonderilerek saglanir.

## Degerlendirilen Secenekler
1. **CLI'in kendisinin sonsuz dongude kalmasi** — Kullanici terminali kapattiginda efekt durur, oturum acilisinda otomatik baslamaz.
2. **Ayri `vickeys-daemon` + systemd servisi + Unix soket/durum dosyasi** — `vickeys` CLI komutu yapilandirmayi yazar ve daemon'a bildirir; `vickeys-daemon` sabit kare hizinda (varsayilan 30 FPS, ayarlanabilir) saf matematiksel efekt motorundan 4 bolge rengini hesaplayip yalnizca degisim oldugunda donanima yazar.

## Karar
Secenek 2 secilmistir. Efekt hesaplamasi (`EffectEngine`) zaman `t` ve parlaklik parametresine bagli saf (pure) bir fonksiyon olarak `vickeys-core` icinde tutulur. Daemon yalnizca zamanlama ve donanim yazma dongusunu yonetir.

## Sonuclar
- **Olumlu:** Efektlerin tamami donanim gerektirmeden deterministik birim testlerle dogrulanabilir; CPU tuketimi dusuk kalir.
- **Olumsuz / odunlesimler:** Daemon + CLI arasinda durum senkronizasyonu (XDG config/runtime dizini ve sinyal/soket) gerektirir.
- **Riskler ve takip edilmesi gerekenler:** Yuksek FPS degerleri WMI ACPI cagrilari uzerinde gereksiz yuk olusturabilir; kare hizi ust siniri (orn. 60 Hz) ve degismeyen kareleri atlama (dirty check) uygulanmalidir.

# Katkı Rehberi

WolfTeam Nexus'a katkıda bulunmak istediğin için teşekkürler! 🐺

## Altın kural

Her değişiklikten önce şunu sor:

> **"Bu özellik gerçekten WolfTeam oyuncusunun günlük deneyimini iyileştiriyor mu?"**

İyileştirmiyorsa ekleme. Kod kalitesi, performans ve kullanıcı deneyimi her
zaman yeni özelliklerden önce gelir.

## Geliştirme ortamı

```bash
cargo run            # uygulamayı başlat
cargo test           # tüm testler
cargo fmt --all      # biçimlendirme
cargo clippy --all-targets   # lint (pedantic açık, uyarı bırakma)
```

Linux'ta pencere açmak için X11 veya Wayland gerekir. Verileri gerçek
kurulumundan ayırmak için:

```bash
WOLFTEAM_NEXUS_HOME=/tmp/nexus-dev cargo run
```

## Kod kuralları

- `cargo fmt` ve `cargo clippy --all-targets` uyarısız geçmeli (CI `-D warnings` ile çalışır).
- `unsafe` yasak (`#![forbid(unsafe_code)]` lint'i açık).
- Hata yönetimi: kütüphane katmanında `thiserror` ile tipli hatalar, uygulama
  sınırında `anyhow`. `unwrap()` yalnızca testlerde.
- UI thread'i asla bloklanmaz: I/O her zaman `Spawner::spawn` ile yapılır.
- İş mantığı saf fonksiyonlarda olur ve test edilir; `view.rs` dosyaları
  yalnızca çizim ve girdi yönetimi yapar.
- Kullanıcıya görünen her metin `i18n::t("anahtar")` ile gelir ve hem
  `assets/locales/tr.toml` hem `en.toml` dosyasına eklenir. Testler eksik
  anahtarları yakalar.

## Katalog verisine katkı

Silah, harita, kurt, karakter, mod, etkinlik, yama notu ve rehberler
`assets/data/*.json` dosyalarındadır. Silah, harita, karakter ve etkinlik
değerleri hâlâ **örnek veridir**; oyunla karşılaştırıp düzeltmek en değerli
katkılardan biridir.

### Rehber eklerken

- Rehberler `assets/data/guides.json` içindedir. Her rehberin en az bir
  kaynağı olmalı (`sources`); testler kaynaksız rehberi ve geçersiz
  bağlantıları reddeder.
- Kaynak metni **kopyalamayın**; bilgiyi kendi cümlelerinizle özetleyin ve
  kaynağın bağlantısını ve tarihini ekleyin.
- Hile, hesap paylaşımı veya bilinmeyen sitelerden dosya indirmeyi öneren
  içerik eklemeyin.
- Kural listesi gibi tavsiye olmayan bölümleri `"reference": true` ile
  işaretleyin; bunlar "Günün İpucu"nda gösterilmez.

1. İlgili JSON dosyasını düzenle (şema için `src/models/catalog.rs`).
2. Doğruladığın dosyada `meta.verified` değerini `true` yap ve `meta.note`
   alanına kaynağı yaz, `meta.revision` değerini artır.
3. `cargo test` çalıştır — `embedded_catalog_is_valid` testi yinelenen
   kimlikleri ve geçersiz silah referanslarını yakalar.

Değişikliği uygulamayı yeniden derlemeden denemek için dosyayı veri
klasöründeki `catalog/` dizinine kopyalayabilirsin (yolu Ayarlar → Hakkında
bölümünde görünür).

## Yeni bir modül eklemek

1. `src/modules/<modül>/` altında `mod.rs`, saf mantık dosyaları ve `view.rs` oluştur.
2. Kalıcı veri gerekiyorsa `migrations/` altına yeni bir SQL dosyası ve
   `src/database/repositories.rs` içine bir repository ekle.
3. Sayfayı `src/app/route.rs` ve `src/app/mod.rs` içine bağla.
4. Test yaz, dokümante et, `CHANGELOG.md` dosyasını güncelle.

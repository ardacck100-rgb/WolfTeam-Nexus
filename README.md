<div align="center">

# 🐺 WolfTeam Nexus

**WolfTeam oyuncuları için hızlı, hafif ve native masaüstü yardımcı uygulaması.**

Rust · egui · SQLite — Windows, Linux ve macOS için tek kod tabanı.

![Dashboard](docs/screenshots/dashboard.png)

</div>

> WolfTeam Nexus topluluk tarafından geliştirilen, açık kaynaklı bağımsız bir
> projedir; resmi bir Softnyx ürünü değildir ve oyunla bağlantısı yoktur.

## Özellikler

| Modül | Neler var? |
|---|---|
| **Dashboard** | Günün ipucu, K/D, headshot, kazanma oranı, son aim skoru, son maç, haftalık gelişim grafiği, son haberler, etkinlikler, son güncelleme, hızlı aksiyonlar |
| **WolfTeam Companion** | Kaynaklı **rehberler** (başlangıç, kurtlar, çatışma, lag/performans, hesap güvenliği), silah veritabanı (arama, kategori filtresi, sıralama, favoriler, **karşılaştırma modu**), haritalar (doğma noktaları, sniper ve yakın çatışma bölgeleri, önerilen silahlar, ipuçları), kurtlar, karakterler, oyun modları, RSS haberleri, etkinlik takvimi, yama notları |
| **Aim Trainer** | Reaction, Flick, Tracking, Precision, Speed Challenge, Endless ve Custom modları · skor, kombo, isabet, tepki süresi, kişisel rekor · haftalık/aylık gelişim grafikleri |
| **Stats** | Doğrulamalı manuel maç girişi · K/D, HS%, ortalamalar, kazanma oranı, toplam süre, en çok kullanılan silah, en başarılı harita/mod · çizgi, bar, pasta, radar grafikleri · günlük/haftalık/aylık görünüm · hedef sistemi (100 kill, K/D 2.00, HS %50 …) |
| **Profil** | Nick, sunucu, favori silah/kurt, hakkımda, avatar ve kapak resmi, verilerinden kazanılan **rozetler** |
| **Sosyal** | Çevrimdışı rehber / build / not / video linki kütüphanesi; arkadaşlar, sohbet, klanlar ve turnuvalar için sunucu yol haritası |
| **Global Arama** | `Ctrl+K` ile silah, harita, kurt, karakter, mod, etkinlik, yama notu, rehber ve sayfalar arasında arama |
| **Ayarlar** | Koyu / Gece (siyah) / Açık tema, turuncu / kırmızı vurgu, Türkçe / English, arayüz ölçeği, animasyonlar, RSS kaynakları, SQLite & JSON dışa aktarma, JSON içe aktarma, önbellek temizleme |

<table>
<tr>
<td><img src="docs/screenshots/companion.png" alt="Companion"></td>
<td><img src="docs/screenshots/stats.png" alt="Stats"></td>
</tr>
<tr>
<td align="center">Silah veritabanı ve karşılaştırma</td>
<td align="center">İstatistikler ve grafikler</td>
</tr>
<tr>
<td><img src="docs/screenshots/aim.png" alt="Aim Trainer"></td>
<td></td>
</tr>
<tr>
<td align="center">Aim Trainer modları ve kişisel rekorlar</td>
<td></td>
</tr>
</table>

### Katalog verisi hakkında

Katalog verileri `assets/data/*.json` dosyalarından gelir:

- **Rehberler, kurtlar ve oyun modları** Joygame forumu (resmi duyurular
  dahil) ve topluluk kaynaklarından derlenmiştir. Metinler kaynaklardan
  kopyalanmamış, kendi cümlelerimizle özetlenmiştir; her sayfanın altında
  tarihli kaynak bağlantıları bulunur. Oyun güncellemeleriyle değişmiş
  olabilirler.
- **Silah değerleri, haritalar, karakterler, etkinlikler ve yama notları
  hâlâ örnek veridir** ve oyunla doğrulanmamıştır; uygulama bunu açıkça gösterir. Doğru verilerle
katkıda bulunmak için [CONTRIBUTING.md](CONTRIBUTING.md) dosyasına bakın.
Kendi düzeltmelerinizi derleme yapmadan denemek için JSON dosyasını veri
klasörünüzdeki `catalog/` dizinine koymanız yeterlidir.

## Kurulum

### Windows (hazır sürüm)

1. `WolfTeam-Nexus-windows-x64.zip` dosyasını indirin
   ([Releases](https://github.com/ardacck100-rgb/WolfTeam-Nexus/releases) sayfası
   veya Actions → **Release** iş akışının çıktısı).
2. Zip'i bir klasöre çıkarın ve `WolfTeam-Nexus.exe` dosyasını çalıştırın.
   Kurulum gerekmez; Windows 10 / 11 (64-bit) desteklenir.

Uygulama imzalı olmadığı için Windows SmartScreen ilk açılışta
"Windows kişisel bilgisayarınızı korudu" uyarısı gösterebilir:
**Ek bilgi → Yine de çalıştır** ile açabilirsiniz.

Yeni bir Windows paketi üretmek için `v*` biçiminde bir etiket (ör. `v0.1.0`)
push etmek veya GitHub'da Actions → **Release** → *Run workflow* demek yeterlidir.

Linux'tan Windows için çapraz derleme:

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
```

### Kaynaktan derleme

[Rust](https://rustup.rs) (stable, 1.88+) gerekir.

```bash
git clone https://github.com/ardacck100-rgb/WolfTeam-Nexus.git
cd WolfTeam-Nexus
cargo run --release
```

Linux'ta X11 veya Wayland oturumu ile `libxkbcommon-x11` / `libxkbcommon`
kütüphaneleri gerekir (çoğu masaüstü dağıtımında hazır gelir).

### Komut satırı

```bash
wolfteam-nexus --page aim      # doğrudan Aim Trainer ile aç
wolfteam-nexus --help
```

Sayfa adları: `dashboard`, `companion`, `aim`, `social`, `stats`, `profile`, `settings`.

`WOLFTEAM_NEXUS_HOME=/bir/klasör` ortam değişkeni tüm verileri (ayarlar,
veritabanı, önbellek) tek bir klasöre taşır — taşınabilir kurulum için idealdir.

### Kısayollar

| Kısayol | İşlev |
|---|---|
| `Ctrl+1` … `Ctrl+7` | Sayfalar arasında geçiş |
| `Ctrl+K` | Global arama |
| `↑` `↓` `Enter` | Arama sonuçlarında gezinme |
| `Esc` | Antrenmanı bitir / aramayı kapat |
| `Enter` (sonuç ekranı) | Antrenmanı tekrar oyna |

## Verileriniz

Her şey yerel olarak saklanır; hesap veya internet bağlantısı gerekmez
(haberler hariç).

| Platform | Konum |
|---|---|
| Linux | `~/.config/wolfteam-nexus/config.toml`, `~/.local/share/wolfteam-nexus/` |
| Windows | `%APPDATA%\WolfTeam Nexus\wolfteam-nexus\` |
| macOS | `~/Library/Application Support/io.github.WolfTeam-Nexus.wolfteam-nexus/` |

Tam yollar uygulamada **Ayarlar › Hakkında** bölümünde gösterilir.
Yedekleme için **Ayarlar › Veri ve Yedekleme** bölümünden SQLite veya JSON
olarak dışa aktarabilirsiniz; JSON içe aktarma mevcut verilerle birleştirilir
ve aynı dosyayı iki kez içe aktarmak kayıtları çoğaltmaz.

## Geliştirme

```bash
cargo test                    # tüm testler (SQLite dahil)
cargo clippy --all-targets    # pedantic lint, uyarısız
cargo fmt --all
```

- Mimari: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- Katkı rehberi: [CONTRIBUTING.md](CONTRIBUTING.md)
- Sürüm notları: [CHANGELOG.md](CHANGELOG.md)

## Yol haritası

- Nexus sunucusu: arkadaşlar, DM / grup sohbeti, çevrimiçi durumu, klanlar, turnuvalar
- OCR ile maç sonu ekranından otomatik istatistik girişi
- Discord Rich Presence ve Discord bot entegrasyonu
- AI koç (yerel LLM veya API)
- Maç geçmişi analizi ve build öneri sistemi
- Eklenti sistemi ve tema mağazası

Her özellik şu soruyla değerlendirilir: *"Bu gerçekten WolfTeam oyuncusunun
günlük deneyimini iyileştiriyor mu?"*

## Lisans

[MIT](LICENSE)

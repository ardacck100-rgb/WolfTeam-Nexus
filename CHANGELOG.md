# Changelog

Biçim [Keep a Changelog](https://keepachangelog.com/tr/1.1.0/) standardını,
sürümleme [SemVer](https://semver.org/lang/tr/) kurallarını izler.

## [Yayımlanmadı]

### Eklendi
- **Rehberler:** Companion'a yeni "Rehberler" sekmesi. Beş rehber var:
  yeni başlayanlar, kurt seçimi, insan/keskin nişancı taktikleri, lag ve
  performans çözümleri, hesap güvenliği ve ban sebepleri. Joygame forumu
  (resmi duyurular dahil) ve topluluk kaynaklarından kendi cümlelerimizle
  özetlendi; her rehberin altında tarihli kaynak bağlantıları var.
  Rehberler aranabilir ve kategoriye göre filtrelenebilir.
- **Günün İpucu:** Dashboard'da her gün rehberlerden farklı bir ipucu.
- **Gerçek kurt verileri:** dokuz kurdun can, yedek can (YP), SP maliyeti ve
  özel yetenekleri; örnek veriler yerine birden çok kaynakta tutarlı
  değerler.
- **Gerçek oyun modları:** İşgal, Yıkım, S2 Yıkımı, Uyku Modu, Kurt Avı,
  Ölüm Oyunu ve Bıçak Modu; kurallar, kazanma şartı ve taktikler.
- Kurt, mod ve rehber sayfalarında "Kaynaklar" kartı.

### Düzeltildi
- Uzun liste başlıkları artık komşu panele taşmıyor; "…" ile kısaltılıp
  tam metin ipucunda gösteriliyor.

- Windows sürümü: gömülü uygulama ikonu ve sürüm bilgisi (`build.rs`),
  pencere/görev çubuğu ikonu, Linux'tan MinGW ile çapraz derleme desteği ve
  etiketlerde Windows zip paketi üreten `Release` iş akışı.

## [0.1.0] — 2026-11-30

İlk sürüm: uygulamanın temeli ve çevrimdışı çalışan tüm çekirdek modüller.

### Eklendi
- **Uygulama kabuğu:** egui/eframe tabanlı native arayüz, kenar çubuğu
  navigasyonu, fade + slide sayfa geçişleri, animasyonlu hover efektleri,
  bildirim (toast) sistemi, Ctrl+1…7 ve Ctrl+K kısayolları.
- **Dashboard:** K/D, headshot, kazanma oranı, son aim skoru, son maç,
  haftalık gelişim grafiği, son haberler, etkinlikler, son güncelleme.
- **WolfTeam Companion:** silah veritabanı (arama, kategori filtresi,
  sıralama, favoriler, karşılaştırma modu), haritalar, kurtlar, karakterler,
  oyun modları, RSS haberleri (SQLite önbellekli), etkinlik takvimi, yama notları.
  Katalog JSON tabanlıdır ve kullanıcı veri klasöründen geçersiz kılınabilir.
- **Aim Trainer:** Reaction, Flick, Tracking, Precision, Speed, Endless ve
  Custom modları; skor, kombo, isabet, tepki süresi, kişisel rekor; haftalık /
  aylık gelişim grafikleri ve en iyi skorlar.
- **Stats:** doğrulamalı manuel maç girişi, K/D, HS%, ortalamalar, kazanma
  oranı, toplam süre, en çok kullanılan silah, en başarılı harita / mod;
  çizgi, bar, pasta ve radar grafikleri; günlük / haftalık / aylık görünüm;
  sayfalı maç geçmişi; hedef sistemi.
- **Profil:** nick, sunucu, favori silah / kurt, hakkımda, avatar ve kapak
  resmi (arka planda yüklenen, boyutu sınırlı görüntü önbelleği), rozetler.
- **Sosyal (çevrimdışı):** yerel rehber / build / not / video linki kütüphanesi
  ve sunucu özellikleri için yol haritası.
- **Ayarlar:** Koyu / Gece / Açık tema, turuncu / kırmızı vurgu, Türkçe /
  English, arayüz ölçeği, animasyon anahtarı, RSS kaynak yönetimi, SQLite ve
  JSON dışa aktarma, JSON içe aktarma (birleştirme, tekrarsız), önbellek temizleme.
- **Altyapı:** SQLx + gömülü migration'lar, Tokio görev köprüsü, oran sınırlı
  ve boyut sınırlı HTTP istemcisi, TOML konfigürasyon, tracing logları,
  GitHub Actions CI (Linux / Windows / macOS).

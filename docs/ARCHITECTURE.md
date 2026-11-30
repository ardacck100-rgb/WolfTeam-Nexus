# Mimari

WolfTeam Nexus; **özellik bazlı** (feature-based) klasörleme, **Clean
Architecture** katmanları ve **MVVM benzeri** sayfa yapısı ile yazılmıştır.
Hedef, her modülün bağımsız geliştirilip test edilebilmesi ve UI thread'inin
asla bloklanmamasıdır.

## Klasör yapısı

```
src/
├── main.rs              Giriş noktası: log, config, Tokio runtime, DB, pencere
├── lib.rs               Modül ağacı (testler ve olası başka ikili dosyalar için)
├── app/                 Uygulama kabuğu
│   ├── mod.rs           NexusApp: kenar çubuğu, üst bar, yönlendirme, geçişler
│   ├── context.rs       AppContext — bağımlılık kökü (composition root)
│   ├── route.rs         Sayfalar, kısayollar, --page adları
│   ├── task.rs          Spawner / Pending<T>: UI ⇄ Tokio köprüsü
│   └── toast.rs         Bildirimler
├── modules/             Her özellik ayrı modül
│   ├── dashboard/
│   ├── companion/       catalog.rs (JSON yükleme), filter.rs (saf arama/
│   │                    filtre/karşılaştırma), news.rs (RSS servisi), view.rs
│   ├── aim_trainer/     engine.rs (deterministik oyun motoru), progress.rs, view.rs
│   ├── stats/           calc.rs (saf istatistik), form.rs (doğrulama), view.rs
│   ├── profile/         badges.rs (rozet kuralları), view.rs
│   ├── social/          view.rs (çevrimdışı kütüphane)
│   ├── search/          index.rs (saf arama), view.rs (Ctrl+K kutusu)
│   └── settings/
├── models/              Saf domain tipleri (I/O ve UI yok)
├── database/            SQLx havuzu, migration'lar, repository'ler, yedekleme
├── network/             HTTP istemcisi, oran sınırlayıcı, RSS ayrıştırma
├── config/              config.toml ve platform dizinleri
├── theme/               Palet ve egui stili
├── i18n/                Gömülü TOML çevirileri, t("anahtar")
├── ui/                  Ortak widget'lar, grafikler, animasyon, resim önbelleği
└── utils/               Doğrulama ve biçimlendirme
assets/
├── data/                Katalog JSON dosyaları (binary'ye gömülür)
└── locales/             tr.toml, en.toml
migrations/              SQL şema migration'ları (binary'ye gömülür)
```

## Katmanlar ve bağımlılık yönü

```
view.rs (sunum)  ──►  saf mantık (calc, filter, engine, form)  ──►  models
     │                                                               ▲
     └──►  AppContext  ──►  database / network / config  ────────────┘
```

- **models** hiçbir şeye bağımlı değildir.
- **Saf mantık** dosyaları yalnızca `models` kullanır; saat ve rastgelelik
  parametre olarak verilir (ör. `AimSession::update(now, ..)`, seed'li RNG).
  Bu sayede tamamen deterministik testler yazılır.
- **Altyapı** (`database`, `network`, `config`) domain tiplerini üretir/tüketir.
- **view.rs** dosyaları yalnızca çizim yapar ve kullanıcı girdisini saf
  mantık ya da servis çağrılarına çevirir.

## Bağımlılık enjeksiyonu

`AppContext` tek bağımlılık köküdür: veritabanı, HTTP istemcisi, katalog,
ayarlar, palet, bildirimler, resim önbelleği ve haber akışı burada bulunur.
Sayfalar `&mut AppContext` alır ve hiçbir altyapıyı kendileri kurmaz.
Bir uygulamayı değiştirmek (ör. farklı bir HTTP istemcisi ya da test
veritabanı) yalnızca `main.rs` / `NexusApp::new` dosyalarını etkiler.

Repository'ler `Database::matches()` gibi metotlarla elde edilir ve ucuzca
klonlanır. Testler gerçek SQL'i çalıştıran bellek içi bir SQLite
(`Database::in_memory`) kullanır.

## Asenkron model

egui anlık modlu (immediate mode) bir GUI'dir: her karede tüm arayüz yeniden
tanımlanır. Bu yüzden:

1. Sayfa I/O gerektiren işi `ctx.spawner.spawn(async move { .. })` ile Tokio'ya verir.
2. Dönen `Pending<T>` sayfa durumunda saklanır ve her karede `take_result` ile yoklanır.
3. Görev bittiğinde `request_repaint()` çağrılır; boşta CPU kullanımı sıfırdır
   (yalnızca animasyon ve antrenman sırasında sürekli çizim yapılır).

### Veri tazeliği: revizyon sayaçları

`AppContext::revisions` her veri kümesi için artan bir sayaç tutar
(`matches`, `aim`, `goals`, …). Bir sayfa veriyi yüklerken sayacın değerini
saklar; değer değişince yeniden yükler. Yazma işlemleri **tamamlandıktan
sonra** sayacı artırır, böylece hiçbir sayfa yarım kalmış bir anlık görüntü
okumaz. Bu, bir olay veri yoluna göre çok daha basit ve izlenebilir bir yöntemdir.

## Kalıcılık

- SQLite (WAL modu), SQLx ile; şema `migrations/` altındadır ve başlangıçta
  otomatik uygulanır. Yeni şema değişikliği = yeni migration dosyası.
- Zaman damgaları UTC olarak saklanır, kullanıcıya yerel saatle gösterilir.
- Veritabanı açılamazsa uygulama bellek içi veritabanıyla açılır ve kullanıcıyı
  uyarır (veri kaybını önlemek için dışa aktarma önerir).
- JSON yedekleri sürümlüdür (`format_version`); içe aktarma tek bir işlem
  (transaction) içinde ve tekrarsız birleştirme ile yapılır.

## Ağ ve güvenlik

- Tüm istekler `HttpClient` üzerinden geçer: yalnızca `http(s)` URL'leri,
  zaman aşımları, en fazla 5 yönlendirme, 4 MB yanıt sınırı, host başına oran
  sınırlama (2 sn).
- Haberler SQLite'ta önbelleklenir; ağa yalnızca önbellek bayatladığında
  (varsayılan 30 dk) veya kullanıcı istediğinde gidilir. Eski kayıtlar 30
  günde temizlenir.
- RSS içeriği düz metne çevrilir (HTML gösterilmez); güvensiz bağlantılar
  (`javascript:` vb.) atılır.
- Kullanıcı girdileri `utils::validation` ile doğrulanır: sayı sınırları,
  metin uzunlukları, kontrol karakterleri, URL şeması, tarih/süre biçimleri.
  SQL her zaman parametre bağlamalı (bind) çalışır.
- Yerel resimler arka planda çözülür, 20 MB üstü dosyalar reddedilir ve 512 px'e
  küçültülür.
- `unsafe` kod yasaktır (`forbid(unsafe_code)`).

## Performans ilkeleri

- Native render (glow/OpenGL), reaktif yeniden çizim, 2 Tokio worker thread'i.
- Katalog başlangıçta bir kez yüklenir ve `Arc` ile paylaşılır.
- Uzun listeler sayfalıdır (maç geçmişi), resimler ve haberler tembel yüklenir.
- Aim Trainer tıklamayı "basma" anında işler ve antrenman sırasında sayfa
  geçiş animasyonlarını ve kenar çubuğunu devre dışı bırakır.

## Sosyal modül için planlanan sunucu mimarisi

Gerçek zamanlı sosyal özellikler (arkadaşlar, DM, grup sohbeti, çevrimiçi
durumu, klanlar, turnuvalar) bir sunucu gerektirir. Planlanan tasarım:

- **Kimlik doğrulama:** OAuth 2.0 / PKCE veya e-posta + parola (Argon2id ile
  sunucu tarafında karma). Kısa ömürlü erişim token'ı + yenileme token'ı.
- **Token saklama:** işletim sistemi anahtar zinciri (Windows Credential
  Manager, macOS Keychain, Secret Service); token'lar asla düz metin dosyada
  tutulmaz.
- **Taşıma:** REST (HTTPS) + gerçek zamanlı olaylar için WebSocket (TLS).
- **İstemci tarafı:** `modules/social` altında bir `SocialBackend` trait'i ve
  mevcut çevrimdışı kütüphanenin sunucuya "yayınla" akışı.

Bu tasarım, sunucu geliştirilene kadar kod tabanına ölü kod olarak
eklenmemiştir.

## Yeni özellik kontrol listesi

1. Saf mantığı ayrı bir dosyaya yaz ve test et.
2. Gerekiyorsa migration + repository ekle.
3. `view.rs` içinde sun; I/O için `Spawner` kullan, yazmalardan sonra
   ilgili revizyonu artır.
4. Metinleri `tr.toml` ve `en.toml` dosyalarına ekle.
5. `cargo fmt`, `cargo clippy --all-targets`, `cargo test`.

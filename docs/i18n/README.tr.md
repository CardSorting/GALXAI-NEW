<!-- [LAYER: UI] -->
# GALXAI: Seçici Çıkarım Yeniden Kullanımı ve Kapasite Araştırmaları

[English](../../README.md) · [Diğer diller](../../README.md)

> Bu sayfa proje özetini, mevcut kapsamı, temel araştırma bulgularını ve hızlı başlangıcı çevirir. Ayrıntılı teknik belgeler şimdilik ağırlıklı olarak İngilizcedir.

## Amaç

Tamamlanmış bir çıkarım sonucunu güvenle yeniden kullanmanın yinelenen sağlayıcı isteklerini ne zaman azaltabileceğini, farklı isteklerin tamamlanmasına ne zaman yardımcı olabileceğini ve ek maliyetini ne zaman karşılayabileceğini; ayrıca ne zaman doğrudan çalıştırmanın (Direct) daha iyi olduğunu araştırmak. GALXAI, Rust ile hazırlanmış bir demo ve çevrimdışı araştırma çalışma alanıdır; dağıtılmış bir üretim hizmeti değildir.

## Mevcut kapsam

- Tenant, shard, pool, run, kuyruk, olay ve sonuç modelleri yerel olarak çalışır.
- Sağlayıcı yanıtları yerel olarak üretilir; harici model API'leri çağrılmaz.
- Ledger, kuyruk, olay akışı ve nesne deposu süreç belleğindedir; yeniden başlatmada kalıcı değildir.
- Raporlar sentetik veya normalleştirilmiş girdiler kullanır; üretim telemetrisi ya da gerçek tasarruf değildir.

## Koşullu bir bulgu

Commission 13'ün seed 42 kullanan, sağlayıcı kapasitesiyle sınırlı sentetik bir örneğinde 40 tekrarlanan hedef isteği ve 40 benzersiz rakip istek modellenmiş bir kapasite havuzunu paylaşır:

- Direct, rakip isteklerin 7/40'ını ve toplam 15/80 isteği tamamladı.
- Selective GALX, rakip isteklerin 39/40'ını ve toplam 79/80 isteği tamamladı; modellenen GALX maliyeti $0.003080 idi.
- Full GALX de 79/80 isteği tamamladı; modellenen maliyeti $0.006160 idi.

Rakip isteklerin tamamlanması 7'den 39'a çıktı; ancak örnek gecikme, hata/zaman aşımı ve sağlayıcı kullanım eşiklerini karşılamadı. Bu, model içindeki kapasite yeniden tahsisidir; üretimde ölçülmüş verim değildir. Commission 13'te gerçekleşen tasarruf **$0** olarak raporlanır. Ayrı bir Commission 7 yüksek-churn örneğinde Direct'in modellenen maliyeti Full GALX'ten düşüktü.

Yöntem ve sınırlar için [strateji çalışması kılavuzuna](../knowledgebase/06-execution-strategies-and-candidate-study.md), [nihai iddia doğrulamasına](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md) ve [Commission 7 bulgularına](../COMMISSION-7-RESEARCH-FINDINGS.md) bakın.

## Hızlı başlangıç

Rust stable ve Node.js 20 veya üzeri gerekir. Yerel demo ve çalışmalar için sağlayıcı kimlik bilgileri ya da `npm install` gerekmez.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Sonraki adımlar için [Başlangıç Kılavuzu](../GETTING_STARTED.md) ve [Belgeler Portalı](../README.md) sayfalarına bakın.

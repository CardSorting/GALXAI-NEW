<!-- [LAYER: UI] -->
# GALXAI: Studi Penggunaan Ulang Inferensi Selektif dan Kapasitas

[English](../../README.md) · [Bahasa lain](../../README.md)

> Halaman ini menerjemahkan ringkasan proyek, cakupan implementasi saat ini, temuan utama, dan panduan mulai cepat. Referensi teknis terperinci saat ini terutama tersedia dalam bahasa Inggris.

## Tujuan

Mengetahui kapan hasil inferensi yang sudah selesai dapat digunakan kembali dengan aman untuk mengurangi permintaan provider yang berulang, membantu menyelesaikan permintaan lain, dan sepadan dengan biaya tambahannya—serta kapan permintaan sebaiknya dijalankan langsung (Direct). GALXAI adalah demo Rust dan workspace riset offline, bukan layanan produksi yang sudah diterapkan.

## Cakupan saat ini

- Model tenant, shard, pool, run, antrean, event, dan hasil berjalan secara lokal.
- Respons provider dibuat secara lokal; tidak ada panggilan ke API model eksternal.
- Ledger, antrean, aliran event, dan penyimpanan objek berada di memori proses; tidak bertahan setelah proses dimulai ulang.
- Laporan menggunakan input sintetis atau yang dinormalisasi, bukan telemetri produksi atau penghematan nyata.

## Satu temuan bersyarat

Dalam satu kasus sintetis Commission 13 dengan seed 42 dan batas kapasitas provider, 40 permintaan target berulang dan 40 permintaan pesaing unik berbagi pool kapasitas yang dimodelkan:

- Direct menyelesaikan 7/40 permintaan pesaing dan 15/80 secara keseluruhan.
- Selective GALX menyelesaikan 39/40 permintaan pesaing dan 79/80 secara keseluruhan; biaya GALX yang dimodelkan adalah $0.003080.
- Full GALX juga menyelesaikan 79/80; biaya yang dimodelkan adalah $0.006160.

Penyelesaian permintaan pesaing naik dari 7 menjadi 39, tetapi kasus ini gagal memenuhi batas latensi, kegagalan/tenggat, dan utilisasi provider. Ini adalah realokasi kapasitas di dalam model, bukan throughput produksi. Commission 13 mencatat **$0 penghematan terealisasi**. Dalam kasus high-churn Commission 7 yang terpisah, biaya Direct yang dimodelkan lebih rendah daripada Full GALX.

Baca [panduan studi strategi](../knowledgebase/06-execution-strategies-and-candidate-study.md), [validasi klaim akhir](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md), dan [temuan riset Commission 7](../COMMISSION-7-RESEARCH-FINDINGS.md) untuk metode dan batasan.

## Mulai cepat

Perlu Rust stable dan Node.js 20 atau lebih baru. Demo dan studi lokal tidak memerlukan kredensial provider atau `npm install`.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Lihat [panduan memulai](../GETTING_STARTED.md) dan [portal dokumentasi](../README.md) untuk langkah berikutnya.

<!-- [LAYER: UI] -->
# GALXAI：選擇性推論重用與容量研究

[English](../../README.md) · [其他語言](../../README.md)

> 本頁翻譯專案簡介、目前實作範圍、主要研究結果與快速開始。詳細技術文件目前主要以英文撰寫。

## 目標

研究在什麼情況下安全重用已完成的推論結果，可以減少重複的模型供應商請求、協助完成其他不同請求，並值得額外成本；以及何時應直接執行（Direct）。GALXAI 是 Rust 示範程式與離線研究工作區，並非已部署的正式服務。

## 目前範圍

- 本機執行租戶、分片、池、工作、佇列、事件與結果模型。
- 供應商回應由本機產生，不會呼叫外部模型 API。
- 帳本、佇列、事件串流與物件儲存位於程序記憶體，重新啟動後不會保留。
- 報告使用合成或正規化輸入，不代表正式環境遙測或實際節省。

## 一項有條件的研究結果

在 Commission 13 的 seed 42 合成、供應商容量受限案例中，40 個重複目標請求與 40 個冷啟動唯一競爭請求共用一個模擬容量池：

- Direct 完成 7/40 個競爭請求，總計完成 15/80。
- Selective GALX 完成 39/40 個競爭請求，總計完成 79/80；模擬 GALX 費用為 $0.003080。
- Full GALX 同樣完成 79/80；模擬費用為 $0.006160。

競爭請求的完成數從 7 增至 39，但此案例未通過延遲、失敗/逾時與供應商使用率門檻。這是模型中的容量重新分配，不是正式環境的實測吞吐量。Commission 13 記錄的**實際節省為 $0**。另一個 Commission 7 高 churn 案例中，Direct 的模擬成本低於 Full GALX。

方法與限制請參閱[策略研究指南](../knowledgebase/06-execution-strategies-and-candidate-study.md)、[最終主張驗證](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md)及[Commission 7 研究結果](../COMMISSION-7-RESEARCH-FINDINGS.md)。

## 快速開始

需要 Rust stable 與 Node.js 20 或更新版本。本機示範與研究不需要供應商憑證，也不需要 `npm install`。

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

更多步驟請參閱[入門指南](../GETTING_STARTED.md)與[文件入口](../README.md)。

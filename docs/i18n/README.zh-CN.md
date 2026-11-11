<!-- [LAYER: UI] -->
# GALXAI：选择性推理复用与容量研究

[English](../../README.md) · [其他语言](../../README.md)

> 本页翻译了项目简介、当前范围、主要研究结果和快速开始。详细技术文档目前以英文为主。

## 项目目标

研究在什么情况下安全复用已完成的推理结果能够减少重复的模型提供方请求、帮助完成更多不同请求，并值得其额外开销；以及何时应直接执行（Direct）。GALXAI 是一个 Rust 演示程序和离线研究工作区，不是已部署的生产服务。

## 当前范围

- 本地运行租户、分片、池、执行记录、队列、事件和结果模型。
- 使用本地生成的提供方响应；不会调用真实模型 API。
- 账本、队列、事件流和对象存储均在进程内存中；不提供进程重启后的持久性。
- 研究报告使用合成或规范化输入，不代表生产遥测或真实节省。

## 一个有条件的研究结果

在 Commission 13 的一个匹配、seed 42、提供方受限的合成场景中，40 个重复目标请求与 40 个冷启动唯一竞争请求共享一个模拟容量池：

- Direct 完成 7/40 个竞争请求，整体完成 15/80。
- Selective GALX 完成 39/40 个竞争请求，整体完成 79/80；模拟 GALX 费用为 $0.003080。
- Full GALX 同样完成 79/80，模拟费用为 $0.006160。

竞争请求的完成数从 7 增至 39，但该场景未通过延迟、失败/超时和提供方利用率门槛。这是模型中的容量重新分配，不是生产吞吐量。Commission 13 记录的实际节省为 **$0**。另一个 Commission 7 高 churn 对照场景中，Direct 的模拟成本低于 Full GALX。

详细方法与限制见[策略研究指南](../knowledgebase/06-execution-strategies-and-candidate-study.md)、[最终主张验证](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md)和[Commission 7 研究结果](../COMMISSION-7-RESEARCH-FINDINGS.md)。

## 快速开始

需要 Rust stable 和 Node.js 20 或更新版本。运行本地演示和研究不需要提供方凭据，也不需要执行 `npm install`。

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

完整流程见[入门指南](../GETTING_STARTED.md)，文档索引见[文档门户](../README.md)。

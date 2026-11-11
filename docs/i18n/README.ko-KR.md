<!-- [LAYER: UI] -->
# GALXAI: 선택적 추론 재사용 및 용량 연구

[English](../../README.md) · [다른 언어](../../README.md)

> 이 페이지는 프로젝트 개요, 현재 구현 범위, 주요 연구 결과, 빠른 시작을 번역합니다. 자세한 기술 문서는 현재 대부분 영어로 제공됩니다.

## 목표

완료된 추론 결과를 안전하게 재사용해 중복 모델 제공자 요청을 줄이고, 다른 요청을 더 많이 완료하며, 추가 비용을 정당화할 수 있는 조건을 알아봅니다. 어떤 요청은 직접 실행(Direct)하는 편이 나은지도 연구합니다. GALXAI는 Rust 데모와 오프라인 연구 워크스페이스이며, 배포된 프로덕션 서비스가 아닙니다.

## 현재 범위

- 테넌트, 샤드, 풀, 실행, 큐, 이벤트, 결과 모델을 로컬에서 실행합니다.
- 제공자 응답은 로컬에서 생성하며 외부 모델 API를 호출하지 않습니다.
- 원장, 큐, 이벤트 스트림, 객체 저장소는 프로세스 메모리에 있으며 재시작 후 유지되지 않습니다.
- 연구 보고서는 합성 또는 정규화된 입력을 사용하며 프로덕션 측정이나 실제 절감액이 아닙니다.

## 조건부 연구 결과

Commission 13의 seed 42 합성 사례 중 제공자 용량이 제한된 비교에서 반복 대상 요청 40건과 고유 경쟁 요청 40건이 하나의 모델 용량 풀을 공유했습니다.

- Direct는 경쟁 요청 7/40건, 전체 15/80건을 완료했습니다.
- Selective GALX는 경쟁 요청 39/40건, 전체 79/80건을 완료했습니다. 모델상 GALX 비용은 $0.003080입니다.
- Full GALX도 전체 79/80건을 완료했으며 모델상 비용은 $0.006160입니다.

경쟁 요청 완료 수는 7건에서 39건으로 늘었지만, 이 사례는 지연 시간, 실패/기한 초과, 제공자 이용률 기준을 통과하지 못했습니다. 이는 모델 안에서의 용량 재배분이며 프로덕션 처리량이 아닙니다. Commission 13의 실제 절감액은 **$0**입니다. 별도의 Commission 7 고 churn 사례에서는 Direct의 모델 비용이 Full GALX보다 낮았습니다.

방법과 한계는 [전략 연구 가이드](../knowledgebase/06-execution-strategies-and-candidate-study.md), [최종 주장 검증](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md), [Commission 7 연구 결과](../COMMISSION-7-RESEARCH-FINDINGS.md)를 참고하세요.

## 빠른 시작

Rust stable과 Node.js 20 이상이 필요합니다. 로컬 데모와 연구에는 제공자 자격 증명이나 `npm install`이 필요하지 않습니다.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

자세한 절차는 [시작 안내](../GETTING_STARTED.md), 문서 목록은 [문서 포털](../README.md)을 참고하세요.

<!-- [LAYER: UI] -->
# GALXAI: Nghiên cứu tái sử dụng suy luận có chọn lọc và năng lực xử lý

[English](../../README.md) · [Ngôn ngữ khác](../../README.md)

> Trang này dịch phần giới thiệu, phạm vi hiện tại, kết quả nghiên cứu chính và hướng dẫn bắt đầu nhanh. Tài liệu kỹ thuật chi tiết hiện chủ yếu bằng tiếng Anh.

## Mục tiêu

Tìm hiểu khi nào có thể tái sử dụng an toàn kết quả suy luận đã hoàn tất để giảm yêu cầu trùng lặp tới nhà cung cấp mô hình, giúp hoàn tất thêm các yêu cầu khác và bù được chi phí phát sinh; đồng thời xác định khi nào nên chạy trực tiếp (Direct). GALXAI là bản trình diễn Rust và không gian nghiên cứu ngoại tuyến, không phải dịch vụ sản xuất đã triển khai.

## Phạm vi hiện tại

- Mô hình chạy cục bộ cho tenant, shard, pool, lượt chạy, hàng đợi, sự kiện và kết quả.
- Phản hồi nhà cung cấp được tạo cục bộ; không gọi API mô hình bên ngoài.
- Ledger, hàng đợi, luồng sự kiện và kho đối tượng nằm trong bộ nhớ tiến trình; không tồn tại sau khi khởi động lại.
- Báo cáo dùng dữ liệu tổng hợp hoặc đã chuẩn hóa, không phải số liệu sản xuất hay khoản tiết kiệm thực tế.

## Một kết quả có điều kiện

Trong một trường hợp tổng hợp của Commission 13 (seed 42, giới hạn bởi nhà cung cấp), 40 yêu cầu mục tiêu lặp lại và 40 yêu cầu cạnh tranh mới dùng chung một nhóm năng lực mô phỏng:

- Direct hoàn tất 7/40 yêu cầu cạnh tranh và 15/80 yêu cầu tổng cộng.
- Selective GALX hoàn tất 39/40 yêu cầu cạnh tranh và 79/80 tổng cộng; chi phí GALX mô phỏng là $0.003080.
- Full GALX cũng hoàn tất 79/80; chi phí mô phỏng là $0.006160.

Số yêu cầu cạnh tranh hoàn tất tăng từ 7 lên 39, nhưng trường hợp này không đạt các ngưỡng về độ trễ, lỗi/hết hạn và mức sử dụng nhà cung cấp. Đây là việc phân bổ lại năng lực trong mô hình, không phải thông lượng sản xuất. Commission 13 ghi nhận **$0 tiết kiệm thực tế**. Trong một trường hợp high-churn khác của Commission 7, Direct có chi phí mô phỏng thấp hơn Full GALX.

Xem [hướng dẫn nghiên cứu chiến lược](../knowledgebase/06-execution-strategies-and-candidate-study.md), [xác thực tuyên bố cuối](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md) và [kết quả nghiên cứu Commission 7](../COMMISSION-7-RESEARCH-FINDINGS.md) để biết phương pháp và giới hạn.

## Bắt đầu nhanh

Cần Rust stable và Node.js 20 trở lên. Không cần thông tin xác thực nhà cung cấp hoặc `npm install` để chạy bản demo và nghiên cứu cục bộ.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Xem [hướng dẫn bắt đầu](../GETTING_STARTED.md) và [cổng tài liệu](../README.md) để biết thêm.

# Quy ước IPC & Sinh Type TypeScript (`P1-T07`)

Tài liệu này quy định chuẩn giao tiếp giữa **Rust backend (`src-tauri`)** và **Svelte 5 frontend (`ui`)**.

## 1. Cấu trúc module lệnh
- Mọi Tauri command nằm trong `src-tauri/src/commands/<feature>.rs` và được đăng ký tại `src-tauri/src/lib.rs`.
- Tên command sử dụng **`snake_case`** (ví dụ: `get_settings`, `update_settings`, `list_tasks`, `cancel_task`).
- Tên Tauri event sử dụng **`kebab-case`** (ví dụ: `settings-changed`).

## 2. Mô hình trả về & Xử lý lỗi
- **Mọi** Tauri command bắt buộc trả về `Result<T, AppError>` (`qf_core::AppError`).
- Frontend không gọi `invoke()` trực tiếp mà luôn đi qua wrapper `invokeCommand` trong `ui/src/lib/ipc/client.ts` để chuẩn hóa lỗi thành `IpcError` (`AppError`).

## 3. Quy tắc bảo mật qua IPC
- **Không bao giờ** gửi secret (mật khẩu MySQL, mật khẩu SSH, passphrase SSH key, master password) từ backend lên UI sau khi đã lưu. UI chỉ nhận `has_password: bool` hoặc `secret_mode`.
- `AppError.detail` phải đi qua bộ lọc redaction của `qf-core` trước khi serialize qua IPC.

## 4. Dữ liệu lớn & Tiến trình
- Dữ liệu lớn (result rows, export/import progress, schema streaming) **không** trả về một cục qua `invoke` mà sử dụng `tauri::ipc::Channel<T>` (ví dụ `TauriChannelSink` cho `TaskEvent`) hoặc cơ chế phân trang (`limit`/`offset` hoặc keyset).
- Event tiến trình qua `Channel` được throttle ở mức **≤ 10 lần/giây** (`PROGRESS_THROTTLE_INTERVAL = 100ms`).

## 5. Sinh TypeScript Bindings (`ts-rs`)
- Mọi DTO đi qua IPC phải gắn `#[derive(Serialize, Deserialize, TS)]` và `#[ts(export)]`.
- Biến môi trường `TS_RS_EXPORT_DIR` được cấu hình sẵn trong `.cargo/config.toml` trỏ tới `ui/src/lib/ipc/bindings/`.
- Chạy `cargo test --workspace` để tái sinh toàn bộ file `.ts` trong `ui/src/lib/ipc/bindings/`.
- CI job `ts-bindings` sẽ chạy `cargo test --workspace` và kiểm tra `git diff --exit-code ui/src/lib/ipc/bindings` để phát hiện lệch type giữa Rust và TypeScript.

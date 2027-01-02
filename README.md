# MOD X · H TEAM — Auto Ước Ngọc Rồng Băng v1.1.2

Công cụ **Auto Ước Ngọc Rồng Băng (NRB)** viết lại **100% Thuần Rust** (0 Unity · 0 .NET · 0 WebView2 · 0 trình duyệt), chạy trực tiếp từ **Windows Server 2012 R2 → Windows 11**.

## Thành phần gói phát hành
- `ModX_HTeam_AutoUocNRB.exe` — Bảng điều khiển QLTK Native Win32 (quản lý tài khoản, 7 điều ước, proxy, lịch sử, xếp lưới tab, dọn RAM, tự kiểm tra bản mới khi mở QLTK).
- `update.exe` — Trình cập nhật tự động thuần Rust Win32 (bấm trực tiếp hoặc mở tự động từ QLTK khi có bản mới, giữ nguyên 100% tài khoản/proxy/cài đặt trong `data/`).
- `game/nro-nrb-swarm.exe` — Engine Chạy Ẩn Rust Tokio IOCP (`~1 MB/acc`, `0% GPU`, cuốn chiếu đa luồng).
- `game/nro-nrb-client.exe` — Client Chạy Hiện 1-to-1 Pure Rust (`nro-game` + `cs-rt`, mượt 30 FPS ổn định, ~28 MB RAM, tự ẩn popup sự kiện & hiện HUD NRB gọn).
- `game/assets/` — Tài nguyên hình ảnh/font/bản đồ v250 gốc.
- `data/shared/vj^n^ritem1.rs` — Danh mục tra cứu ID vật phẩm gốc NRO.

## Tính năng chính
1. **Đủ 7 Điều Ước Ngọc Rồng Băng (Khóa Khớp Chặt 4 Lớp — Không Bấm Nhầm):**
   - **ĐƯ 1:** Đổi Chiêu 3 / Chiêu 4 Đệ tử (lọc AND/OR chính xác theo template skill).
   - **ĐƯ 2:** Đổi Nội Tại theo kỹ năng & mốc `%` mục tiêu (tự đọc, lưu bền & hiển thị **Nội Tại Nhận Được** ngay trên bảng QLTK Native Win32, Web, HUD cửa sổ game và Lịch sử/CSV).
   - **ĐƯ 3:** Cải trang Siêu Thần (`591 / 905 / 907 / 911`).
   - **ĐƯ 4:** Cải trang Black Gohan Rose (`883`).
   - **ĐƯ 5:** Đeo lưng Kẹo Noel (`1760`) — tự vứt bản HSD 90 ngày, **tuyệt đối bảo vệ & dừng Done khi ra bản Vĩnh Viễn**.
   - **ĐƯ 6 (tự ưu tiên):** Nhận `1.200 Hồng Ngọc` khi đủ `≥ 20 lần ước` và `≥ 60 tỷ Sức Mạnh`.
   - **ĐƯ 7:** Giảm `200 triệu Sức Mạnh` bản thân (yêu cầu `> 40 tỷ Sức Mạnh`, hỗ trợ đặt ngưỡng dừng theo tỉ SM).
2. **Dọn Hành Trang 3 Lớp & Khóa Bảo Vệ:** Bán Uron → Cất Rương Nhà → Vứt theo danh sách ID; tự động bỏ qua Túi NRB `[1958]` và Ngọc 1–7★ `[925–931]`.
3. **Vận Hành An Toàn 24/7 & Chống Lỗi Connect Super 3 Đổi IP:** Tự tra DNS tươi qua `1.1.1.1`/`8.8.8.8` (cache ngắn `<= 15s`, xóa cache tức thì khi lỗi & truyền thẳng IPv4 mới nhất qua Proxy, không dính cache DNS cũ của Proxy hay `server_extra.php` chết), Xmap về Đảo Kamê (`Map 5`), chọn khu vắng / khu cố định, né Boss chiến đấu, Anti-MKN 25s, mở không giới hạn cục bộ (tự dừng chuẩn khi server báo hết lượt ngày — hỗ trợ 60+/ngày), Proxy HTTP/SOCKS5 fail-closed và mã hóa mật khẩu cục bộ AES-256-GCM.

## Hướng dẫn sử dụng nhanh
1. Giải nén toàn bộ file `.zip` ra một thư mục riêng (ví dụ `C:\ModX_AutoUocNRB\`).
2. Mở `ModX_HTeam_AutoUocNRB.exe` (không hiện cửa sổ đen CMD, không cần cài thêm runtime).
3. Thêm hoặc nhập hàng loạt tài khoản (`user|pass|server`), bấm **Cấu hình NRB** để chọn Điều ước & bộ lọc dọn túi.
4. Chọn tài khoản rồi bấm **Chạy Ẩn (IOCP)** hoặc **Chạy Hiện (30 FPS)**.

## Tự biên dịch từ mã nguồn
```bat
build.bat
```
Yêu cầu Rust `1.77.2` (`x86_64-pc-windows-gnu`), MinGW64 `objdump`, Node.js (kiểm cú pháp JS) và workspace `../nro-client-rs`.

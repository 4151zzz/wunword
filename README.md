# WunWord · โปรแกรมจัดหน้าเล่มวิจัยและโครงงาน 5 บท

**WunWord** เป็นโปรแกรมเดสก์ท็อปแบบรวมครบในตัวเดียว (All-in-One) สำหรับจัดหน้าเล่มวิจัย วิทยานิพนธ์ และโครงงาน 5 บทภาษาไทย ทั้งสร้างโครงเล่มอัตโนมัติ แก้ไขเนื้อหา ตรวจรูปแบบ และส่งออก DOCX / PDF

## เครดิตและที่มาของซอร์สโค้ด (Credits & Attribution)
โปรเจกต์ **WunWord** พัฒนาต่อยอดจากซอร์สโค้ดโอเพนซอร์สต้นฉบับ (สัญญาอนุญาต MIT OR Apache-2.0):
- **KrubOffice / เขียนครับ (KhianKrub)** โดย Chanon Sarasuk — [github.com/chanonss/kruboffice-desktop](https://github.com/chanonss/kruboffice-desktop) · [kruboffice.app](https://kruboffice.app/)
- **WordCraft** โดย storytold — [github.com/storytold/wordcraft](https://github.com/storytold/wordcraft)

ดูรายละเอียดสัญญาอนุญาตและข้อความต้นฉบับเพิ่มเติมได้ที่ [ATTRIBUTION.md](ATTRIBUTION.md), [LICENSE-MIT](LICENSE-MIT) และ [LICENSE-APACHE](LICENSE-APACHE)

## ความสามารถหลัก (รวมอยู่ในตัวโปรแกรมเดียว)
- **ตัวช่วยสร้างเล่มอัตโนมัติ (Built-in Wizard) & แถบนำทาง 5 บท:** กดเปิดแถบ `Navigation Pane` → แท็บ **"เล่มวิจัย"** → **"ตัวช่วยสร้างเล่ม (Wizard)…"** เพื่อกรอกข้อมูลหน้าปก เลือกโปรไฟล์ หรือนำเข้า `.md` แล้วสร้างเล่มในตัวแก้ไขทันที
- **เทมเพลต & โปรไฟล์สถาบัน:** TH Sarabun New 16 pt, A4, ขอบซ้าย 1.5 นิ้ว, สลับโปรไฟล์ JSON (`standard-th`, `roman-front`, `compact-1in`)
- **Section & เลขหน้าอัตโนมัติ:** ปก/หน้าอนุมัติไม่แสดงเลขหน้า, ส่วนต้นใช้ `ก ข ค` (หรือ `i ii iii`), บทที่ 1–5 ใช้ `1 2 3` และซ่อนเลขหน้าแรกของทุกบท
- **หน้าปก & ส่วนต้น:** ปกนอก, ปกใน, หน้าอนุมัติ + ตารางลายเซ็นกรรมการ, บทคัดย่อ TH/EN, กิตติกรรมประกาศ
- **สารบัญ ตาราง ภาพ และสมการ:** สารบัญ, สารบัญตาราง, สารบัญภาพ, เลขตาราง/ภาพรันตามบท (`ตารางที่ 1.1`, `ภาพที่ 2.1`), ตารางซ้ำหัวตารางข้ามหน้า, สมการจัดกึ่งกลางพร้อมเลขสมการชิดขวา `(1.1)`
- **อ้างอิง & บรรณานุกรม:** นำเข้า BibTeX / RIS, APA 7 (เรียงไทยก่อนอังกฤษ) และ IEEE, ตรวจรายการอ้างอิงข้ามส่วน
- **ตัวตรวจรูปแบบ & แก้อัตโนมัติ:** ตรวจขอบกระดาษ ฟอนต์ ขนาด ย่อหน้า `keep_next` บรรทัดว่างเกิน สะกดคำ พร้อมปุ่มแก้ไขอัตโนมัติ
- **Import / Export:** นำเข้า Markdown แยกบทอัตโนมัติ และส่งออก `.docx` / `.pdf`

## การทดสอบและสร้างแพ็กเกจ Windows Portable (`wunword.exe`)
```powershell
# ทดสอบทั้งหมด
cargo test --lib
cd sources\khiankrub
cargo test -p wordcraft-engine --lib thesis
cargo test -p wordcraft-engine --test thesis_e2e
cargo test -p wordcraft-cli
cargo check -p wordcraft-ui-egui

# สร้าง WunWord Portable Bundle (dist\WunWord-windows-x64.zip)
cd ..\..
.\packaging\windows\build-thesis-bundle.ps1
```

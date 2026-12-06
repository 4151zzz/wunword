# ThesisLayout · โปรแกรมจัดหน้าเล่มวิจัยและโครงงาน 5 บท

**ThesisLayout** เป็นโปรแกรมเดสก์ท็อปสำหรับจัดหน้าเล่มวิจัย วิทยานิพนธ์ และโครงงาน 5 บทภาษาไทย (ต่อยอดจาก [KhianKrub / KrubOffice](https://kruboffice.app/))

## ความสามารถหลัก
- **เทมเพลต & โปรไฟล์สถาบัน (Phase 1):** TH Sarabun New 16 pt, A4, ขอบซ้าย 1.5 นิ้ว, สลับโปรไฟล์ JSON (`standard-th`, `roman-front`, `compact-1in`)
- **Section & เลขหน้าอัตโนมัติ (Phase 2):** ปก/หน้าอนุมัติไม่แสดงเลขหน้า, ส่วนต้นใช้ `ก ข ค` (หรือ `i ii iii`), บทที่ 1–5 ใช้ `1 2 3` และซ่อนเลขหน้าแรกของทุกบท
- **หน้าปก & ส่วนต้น (Phase 3):** สร้างปกนอก, ปกใน, หน้าอนุมัติ + ตารางลายเซ็นกรรมการ, บทคัดย่อ TH/EN, กิตติกรรมประกาศ จาก `ThesisMetadata`
- **สารบัญ ตาราง ภาพ และสมการ (Phase 4):** สารบัญ, สารบัญตาราง, สารบัญภาพ, เลขตาราง/ภาพรันตามบท (`ตารางที่ 1.1`, `ภาพที่ 2.1`), ตารางซ้ำหัวตารางข้ามหน้า, สมการจัดกึ่งกลางพร้อมเลขสมการชิดขวา `(1.1)`
- **อ้างอิง & บรรณานุกรม (Phase 5):** นำเข้า BibTeX / RIS, APA 7 (เรียงไทยก่อนอังกฤษ) และ IEEE, ตรวจรายการอ้างอิงข้ามส่วน
- **ตัวตรวจรูปแบบ (Phase 6):** ตรวจขอบกระดาษ ฟอนต์ ขนาด ย่อหน้า `keep_next` บรรทัดว่างเกิน สะกดคำ พร้อมปุ่มแก้ไขอัตโนมัติ
- **Import / Export (Phase 7):** นำเข้า Markdown (`import-md`) แยกบทอัตโนมัติ และส่งออก `.docx` / `.pdf`
- **UX & คู่มือ (Phase 8):** ตัวช่วยสร้างเล่ม 5 บทใน Start Center, แถบนำทาง "เล่มวิจัย" ในตัวแก้ไข, และ [THESIS-USER-GUIDE.md](THESIS-USER-GUIDE.md)

## การทดสอบและสร้างแพ็กเกจ (Phase 9)
```powershell
# ทดสอบ root launcher
cargo test --lib

# ทดสอบเอนจิน, E2E และ CLI
cd sources\khiankrub
cargo test -p wordcraft-engine --lib thesis
cargo test -p wordcraft-engine --test thesis_e2e
cargo test -p wordcraft-cli

# สร้าง Windows Portable Bundle
.\packaging\windows\build-thesis-bundle.ps1
```

## สัญญาอนุญาต
โอเพนซอร์สภายใต้สัญญาอนุญาต MIT หรือ Apache-2.0 (ดู [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE), [ATTRIBUTION.md](ATTRIBUTION.md))

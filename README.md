# Worklog

ระบบประเมินพนักงานด้วยหลักฐานงาน (ไม่มีคะแนน/อันดับ): พนักงานบันทึกงานพร้อม PDF → หัวหน้ายืนยัน/ปฏิเสธ → หัวหน้าและ HR เขียนสรุปโดยอ้างอิงงานที่ยืนยันแล้ว

- `backend/` Rust (axum + sqlx + Postgres) พอร์ต 8080
- `frontend/` Next.js พอร์ต 3000 (proxy `/api/*` ไปหา backend)

## ต้องมี
Rust (cargo), Node.js + npm, Docker (สำหรับ Postgres)

## 1) ฐานข้อมูล (Postgres)
```bash
docker run -d --name worklog-pg \
  -e POSTGRES_USER=worklog -e POSTGRES_PASSWORD=<รหัสผ่าน> -e POSTGRES_DB=worklog \
  -p 127.0.0.1:5433:5432 -v worklog-pgdata:/var/lib/postgresql postgres:18
docker exec worklog-pg psql -U worklog -c "create database worklog_test"   # สำหรับ cargo test
```
ครั้งต่อไปแค่ `docker start worklog-pg`

## 2) ตั้งค่า `.env` (ที่โฟลเดอร์ root, ไม่เข้า git)
คัดลอกจาก `.env.example` แล้วกรอก:
```
DATABASE_URL=postgres://worklog:<รหัสผ่าน>@127.0.0.1:5433/worklog
TEST_DATABASE_URL=postgres://worklog:<รหัสผ่าน>@127.0.0.1:5433/worklog_test
UPLOAD_DIR=/path/to/uploads        # โฟลเดอร์เก็บไฟล์ PDF (ต้องมีอยู่จริง)
```

## 3) รัน Backend
```bash
cd backend
cargo run --bin worklog        # 127.0.0.1:8080, migrate ฐานข้อมูลให้อัตโนมัติ
```
> bind แค่ 127.0.0.1 และต้องอยู่หลัง Next เท่านั้น ห้ามเปิดพอร์ต 8080 สู่อินเทอร์เน็ต

## 4) รัน Frontend
```bash
cd frontend
npm install
npm run build && npm start     # โหมด production ที่ http://localhost:3000
# หรือโหมดพัฒนา: npm run dev
```
ถ้า backend ไม่ได้อยู่ที่ `http://127.0.0.1:8080` ตั้ง `BACKEND_URL` ก่อนรัน
หลังแก้โค้ด frontend ต้อง `npm run build` แล้วรีสตาร์ท `npm start` ใหม่

## 5) สร้างผู้ใช้
ไม่มีหน้าสมัคร/หน้า admin สร้างผ่าน CLI:
```bash
cd backend
cargo run --bin manage -- add <username> <password> <ชื่อ> <employee|hr> [username หัวหน้า]
```
- หัวหน้า = ผู้ใช้ที่มีลูกน้องชี้ `username หัวหน้า` มาหา (ไม่มี role แยก)
- HR ไม่บันทึกงานของตัวเอง; พนักงาน/หัวหน้าที่ไม่มีหัวหน้า งานจะไม่มีคนยืนยัน

## บัญชีทดสอบ (เฉพาะเครื่อง dev — ห้ามใช้ใน production)
| username | password | บทบาท | เห็นอะไร |
|---|---|---|---|
| `demo-emp` | `Demo1234` | พนักงาน (หัวหน้า = demo-boss) | งานของฉัน, พอร์ตของฉัน |
| `demo-boss` | `Demo1234` | หัวหน้าของ demo-emp | + รอยืนยัน, ทีมของฉัน |
| `demo-hr` | `Demo1234` | HR | พนักงานทั้งหมด (ไม่มีงานของฉัน) |

ลองไหลงาน: `demo-emp` เพิ่มงาน + แนบ PDF → `demo-boss` ยืนยัน/ปฏิเสธ (ปฏิเสธต้องมีเหตุผล) → `demo-boss` หรือ `demo-hr` เขียนสรุปที่พอร์ตของ demo-emp
สร้างบัญชีเหล่านี้ใหม่ (ถ้า DB ว่าง):
```bash
cd backend
cargo run --bin manage -- add demo-boss Demo1234 "สมชาย หัวหน้า" employee
cargo run --bin manage -- add demo-emp  Demo1234 "สมหญิง พนักงาน" employee demo-boss
cargo run --bin manage -- add demo-hr   Demo1234 "สมศรี เอชอาร์" hr
```

## ทดสอบ
```bash
cd backend && cargo test       # ต้องเปิด Postgres และตั้ง TEST_DATABASE_URL
cd frontend && npx tsc --noEmit
```

## ก่อนขึ้น production
- ตั้ง `Secure` บน cookie (ตอนนี้เป็น http สำหรับ dev)
- ยังไม่มี rate limit ที่ login, รีเซ็ตรหัสผ่าน, audit log, หน้า admin

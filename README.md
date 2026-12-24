# ระบบประเมินพนักงานด้วยหลักฐานงาน

พนักงานอัปโหลดรายงาน PDF เป็นหลักฐานงาน หัวหน้าสายตรงยืนยันหรือปฏิเสธพร้อมข้อเสนอแนะ HR อ่านเฉพาะรายการที่ยืนยันแล้วเพื่อพิจารณาเงินเดือนและตำแหน่ง **ไม่มีคะแนน ไม่มีอันดับ ไม่มีการค้นหาเนื้อหา PDF**

- `backend/` Rust (axum, sqlx) · API ทั้งหมด สิทธิ์ และฐานข้อมูล
- `web/` Next.js (TypeScript, Tailwind 4) · หน้าจอทั้งหมด เรียกหลังบ้านผ่าน `/api/*`
- PostgreSQL 18 · เก็บทุกอย่างรวมไฟล์ PDF

## ติดตั้งและรัน

ต้องมี Rust, Node 24 และ PostgreSQL 18

```bash
# 1) ฐานข้อมูล (ตัวอย่าง cluster ในโปรเจกต์ พอร์ต 5433)
/usr/lib/postgresql/18/bin/initdb -D .pgdata -U worklog --auth=trust
/usr/lib/postgresql/18/bin/pg_ctl -D .pgdata -o "-p 5433 -k /tmp -c listen_addresses=127.0.0.1" -l .pgdata/server.log start
createdb -h 127.0.0.1 -p 5433 -U worklog worklog
createdb -h 127.0.0.1 -p 5433 -U worklog worklog_e2e

# 2) หลังบ้าน (migration ทำเองตอนเริ่ม)
cd backend
export DATABASE_URL=postgres://worklog@127.0.0.1:5433/worklog
export APP_ORIGIN=http://localhost:3000 BIND_ADDR=127.0.0.1:8080 COOKIE_SECURE=false
cargo run --bin create_hr -- --email hr@example.com --name "ชื่อ HR"   # พิมพ์รหัสชั่วคราวครั้งเดียว
cargo run

# 3) หน้าบ้าน (อีกเทอร์มินัล)
cd web && npm install && npm run dev      # http://localhost:3000
```

ล็อกอินด้วย HR ที่สร้าง ระบบบังคับเปลี่ยนรหัสผ่านก่อนใช้งาน แล้วเพิ่มพนักงานและกำหนดหัวหน้าที่หน้า "จัดการพนักงาน"
ตั้ง `COOKIE_SECURE=true` เมื่อใช้ผ่าน HTTPS

### เครื่องใช้งานจริง

ตัวอย่างข้างบนใช้สำหรับพัฒนาเท่านั้น (superuser และ `--auth=trust` ไม่ถามรหัสผ่าน) บนเครื่องจริง:

1. ตั้ง `pg_hba.conf` เป็น `scram-sha-256` แล้ว reload PostgreSQL
2. สร้างฐานข้อมูลให้เจ้าของที่ไม่ใช่ superuser แล้วรันหลังบ้านหนึ่งครั้งด้วย `DATABASE_URL` ของเจ้าของ เพื่อให้ migration ทำงาน
3. รันด้วย superuser: `psql -U postgres -d worklog -f backend/deploy/app_role.sql` จากนั้นเปิด `psql` แล้วพิมพ์ `\password worklog_app`
4. รันหลังบ้านจริงด้วย `DATABASE_URL` ของ `worklog_app` และ `RUN_MIGRATIONS=false` (`create_hr` ใช้ค่าเดียวกันได้) เครื่องที่รันแอปไม่ต้องมีรหัสของเจ้าของ และแอปจะแก้หรือล้างประวัติ audit และหลักฐานเดิมไม่ได้ (แต่ยังเพิ่มแถวใหม่ได้)

อัปเดตรุ่นที่มี migration ใหม่: ทำข้อ 2 ก่อนเปิดแอป ถ้าลืม แอปจะไม่ยอมเริ่มและบอกว่าขาดเลขไหน
ถ้าใช้ PgBouncer โหมด transaction ต้องตั้งให้ยอมรับ startup option `statement_timeout`

## เทสต์

```bash
cd backend && cargo test && cargo clippy -- -D warnings      # ต้องมี DATABASE_URL
cd web && npm test                                           # unit
cd web && npm run test:e2e                                   # E2E ใช้ฐาน worklog_e2e และ seed ใหม่ทุกไฟล์
cd web && npm run build
```

## เอกสาร

`docs/specs` (ความต้องการ) · `docs/design` (ออกแบบ, UX/UI spec, ต้นแบบหน้าจอ) · `docs/plans` · `docs/handoff` (โฟลเดอร์ `docs/` ไม่อยู่ใน git)

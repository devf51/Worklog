import type { Item } from "@/lib/api";
import { thRange } from "@/lib/format";
import { FileIcon } from "./icons";

const STATUS = { pending: "รอยืนยัน", confirmed: "ยืนยันแล้ว", rejected: "ถูกปฏิเสธ" } as const;

export function ItemRow({ it, owner, children }: { it: Item; owner?: string; children?: React.ReactNode }) {
  return (
    <li className="row">
      {owner && <p className="meta" style={{ margin: 0 }}>{owner}</p>}
      <div className="row-head">
        <h3>{it.title}</h3>
        <span className={`badge ${it.status}`}>{STATUS[it.status]}</span>
      </div>
      <p className="meta">{thRange(it.started, it.ended)}</p>
      {it.description && <p style={{ whiteSpace: "pre-wrap" }}>{it.description}</p>}
      {it.reject_reason && (
        <p className="note"><b>เหตุผลที่ปฏิเสธ</b>{it.reject_reason}</p>
      )}
      {it.files.length > 0 && (
        <div className="files">
          {it.files.map((f) => (
            <a key={f.id} href={`/api/file/${f.id}`} target="_blank" rel="noreferrer"><FileIcon />{f.orig_name}</a>
          ))}
        </div>
      )}
      {children}
    </li>
  );
}

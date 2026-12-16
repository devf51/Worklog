import { redirect } from "next/navigation";
import { serverApi } from "@/lib/api";

// Spec: everyone lands on "งานของฉัน"; only the session check lives here.
export default async function Home() {
  const res = await serverApi("/api/me");
  redirect(res.ok ? "/my-work" : "/login");
}

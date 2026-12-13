import { redirect } from "next/navigation";
import { serverApi } from "@/lib/api";

export default async function Home() {
  const res = await serverApi("/api/me");
  if (!res.ok) redirect("/login");
  const me: { role: "employee" | "hr"; isManager: boolean } = await res.json();
  redirect(me.role === "hr" ? "/hr/people" : me.isManager ? "/reviews" : "/my-work");
}

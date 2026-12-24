import type { Metadata } from "next";
import { Sarabun, JetBrains_Mono } from "next/font/google";
import { TopNav } from "@/components/top-nav";
import { ICON_NAMES } from "@/lib/icons";
import "./globals.css";

const sarabun = Sarabun({ variable: "--font-sarabun", subsets: ["thai", "latin"], weight: ["400", "500", "600", "700"] });
const jetbrains = JetBrains_Mono({ variable: "--font-jetbrains", subsets: ["latin"], weight: ["400", "500"] });

// Runs before paint so the saved (or system) theme never flashes; storage may be blocked.
const THEME_INIT = `try{var t=localStorage.getItem("theme");if(t==="dark"||(t!=="light"&&matchMedia("(prefers-color-scheme: dark)").matches))document.documentElement.classList.add("dark")}catch(e){}`;

export const metadata: Metadata = {
  title: "ระบบประเมินพนักงานด้วยหลักฐานงาน",
  description: "ส่งหลักฐานงานเป็น PDF ให้หัวหน้ายืนยัน",
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html lang="th" suppressHydrationWarning className={`${sarabun.variable} ${jetbrains.variable}`}>
      <head>
        <script dangerouslySetInnerHTML={{ __html: THEME_INIT }} />
        {/* eslint-disable-next-line @next/next/no-page-custom-font */}
        <link
          rel="stylesheet"
          href={`https://fonts.googleapis.com/css2?family=Material+Symbols+Outlined:wght,FILL@100..700,0..1&icon_names=${ICON_NAMES.join(",")}&display=block`}
        />
      </head>
      <body className="min-h-screen flex flex-col bg-background text-on-background font-body antialiased">
        <TopNav />
        {children}
      </body>
    </html>
  );
}

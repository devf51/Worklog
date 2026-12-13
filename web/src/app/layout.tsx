import type { Metadata } from "next";
import { Noto_Sans_Thai, Sarabun, Source_Code_Pro } from "next/font/google";
import { TopNav } from "@/components/top-nav";
import "./globals.css";

const notoThai = Noto_Sans_Thai({ variable: "--font-noto-thai", subsets: ["thai", "latin"], weight: ["400", "500", "600", "700"] });
const sarabun = Sarabun({ variable: "--font-sarabun", subsets: ["thai", "latin"], weight: ["400", "500", "600", "700"] });
const sourceCode = Source_Code_Pro({ variable: "--font-source-code", subsets: ["latin"], weight: ["500"] });

export const metadata: Metadata = {
  title: "ระบบประเมินพนักงานด้วยหลักฐานงาน",
  description: "ส่งหลักฐานงานเป็น PDF ให้หัวหน้ายืนยัน",
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html lang="th" className={`${notoThai.variable} ${sarabun.variable} ${sourceCode.variable}`}>
      <head>
        {/* eslint-disable-next-line @next/next/no-page-custom-font */}
        <link
          rel="stylesheet"
          href="https://fonts.googleapis.com/css2?family=Material+Symbols+Outlined:wght,FILL@100..700,0..1&display=block"
        />
      </head>
      <body className="min-h-screen flex flex-col bg-background text-on-background font-body antialiased">
        <TopNav />
        {children}
      </body>
    </html>
  );
}

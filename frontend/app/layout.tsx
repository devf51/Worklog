import "./tokens.css";
import "./globals.css";
import { IBM_Plex_Sans, IBM_Plex_Sans_Thai, Source_Code_Pro } from "next/font/google";
import Nav from "./nav";

const sans = IBM_Plex_Sans({ subsets: ["latin"], weight: ["400", "500", "600"], variable: "--ff-sans", display: "swap" });
const sansTh = IBM_Plex_Sans_Thai({ subsets: ["thai", "latin"], weight: ["400", "500", "600"], variable: "--ff-sans-th", display: "swap" });
const mono = Source_Code_Pro({ subsets: ["latin"], weight: ["400", "500"], variable: "--ff-mono", display: "swap" });

export const metadata = { title: "Worklog — ประเมินด้วยหลักฐานงาน" };

// ตั้งธีมก่อน paint ป้องกันกระพริบ; ค่าเริ่มต้น Paper
const themeScript = `try{var t=localStorage.getItem("worklog-theme");if(t==="night"||t==="paper")document.documentElement.dataset.theme=t}catch(e){}`;

export default function Root({ children }: { children: React.ReactNode }) {
  return (
    <html lang="th" data-theme="paper" suppressHydrationWarning className={`${sans.variable} ${sansTh.variable} ${mono.variable}`}>
      <head>
        <meta name="viewport" content="width=device-width, initial-scale=1" />
        <script dangerouslySetInnerHTML={{ __html: themeScript }} />
      </head>
      <body>
        <Nav />
        <main>{children}</main>
      </body>
    </html>
  );
}

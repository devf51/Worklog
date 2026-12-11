import "./tokens.css";
import "./globals.css";
import { IBM_Plex_Mono, IBM_Plex_Sans, IBM_Plex_Sans_Thai, Instrument_Serif, Trirong } from "next/font/google";
import Nav from "./nav";

const sans = IBM_Plex_Sans({ subsets: ["latin"], weight: ["400", "500"], variable: "--ff-sans", display: "swap" });
const sansTh = IBM_Plex_Sans_Thai({ subsets: ["thai", "latin"], weight: ["400", "500"], variable: "--ff-sans-th", display: "swap" });
const mono = IBM_Plex_Mono({ subsets: ["latin"], weight: "400", variable: "--ff-mono", display: "swap" });
const serif = Instrument_Serif({ subsets: ["latin"], weight: "400", variable: "--ff-serif", display: "swap" });
const trirong = Trirong({ subsets: ["thai", "latin"], weight: "400", variable: "--ff-trirong", display: "swap" });

export const metadata = { title: "Worklog — ประเมินด้วยหลักฐานงาน" };

// ตั้งธีมก่อน paint ป้องกันกระพริบ; ค่าเริ่มต้น Paper
const themeScript = `try{var t=localStorage.getItem("worklog-theme");if(t==="night"||t==="paper")document.documentElement.dataset.theme=t}catch(e){}`;

export default function Root({ children }: { children: React.ReactNode }) {
  return (
    <html lang="th" data-theme="paper" suppressHydrationWarning className={`${sans.variable} ${sansTh.variable} ${mono.variable} ${serif.variable} ${trirong.variable}`}>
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

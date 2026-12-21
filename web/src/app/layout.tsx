import type { Metadata } from "next";
import "@/styles/m3-tokens.css";

export const metadata: Metadata = {
  title: "Al-Shifa Smart Clinic & Telemedicine Platform",
  description: "Material Design 3 Web Platform — All 6 Workspaces & 63 Canonical Screens",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" dir="ltr" data-theme="light">
      <body>{children}</body>
    </html>
  );
}

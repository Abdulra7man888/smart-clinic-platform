import Link from "next/link";
import { CANONICAL_SCREENS } from "@/lib/screen-registry";

export default function HomePage() {
  return (
    <main style={{ maxWidth: 1080, margin: "2rem auto", padding: "1.5rem" }}>
      <h1>Al-Shifa Smart Clinic &amp; Telemedicine Platform (M3 Skeleton)</h1>
      <p style={{ color: "var(--m3-on-surface-variant)" }}>
        All {CANONICAL_SCREENS.length} canonical screens (SCR-001–SCR-062 + SCR-037B) pre-registered across 7 workspaces.
      </p>
      <ul style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(300px, 1fr))", gap: "0.75rem", listStyle: "none", padding: 0 }}>
        {CANONICAL_SCREENS.map((s) => (
          <li key={s.id} style={{ padding: "0.75rem", borderRadius: "var(--m3-radius-md)", background: "var(--m3-surface-container-low)", border: "1px solid var(--m3-outline-variant)" }}>
            <strong>{s.id}</strong> — {s.title}
            <div style={{ fontSize: "0.8rem", color: "var(--m3-on-surface-variant)", marginTop: "0.25rem" }}>
              {s.workspace} · M{s.milestone} · <Link href={s.route.replace(/\[[^\]]+\]/g, "demo")}>{s.route}</Link>
            </div>
          </li>
        ))}
      </ul>
    </main>
  );
}

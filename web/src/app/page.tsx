"use client";

import Link from "next/link";
import { useI18n } from "@/lib/i18n";
import { CANONICAL_SCREENS } from "@/lib/screen-registry";
import { Button } from "@/ui/primitives";

export default function HomePage() {
  const { t, toggleLocale } = useI18n();

  return (
    <main style={{ maxWidth: 1080, margin: "2rem auto", padding: "1.5rem" }}>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "1rem", flexWrap: "wrap" }}>
        <div>
          <h1 style={{ margin: 0 }}>{t("home.title")}</h1>
          <p style={{ color: "var(--m3-on-surface-variant)", marginBlockStart: "0.4rem" }}>
            {t("home.subtitle")} ({CANONICAL_SCREENS.length})
          </p>
        </div>
        <div className="m3-inline-cluster">
          <Link href="/login"><Button>{t("home.openLogin")}</Button></Link>
          <Link href="/signup"><Button variant="tonal">{t("home.openSignup")}</Button></Link>
          <Button variant="outlined" onClick={toggleLocale}>{t("common.language")}</Button>
        </div>
      </div>

      <ul style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(300px, 1fr))", gap: "0.75rem", listStyle: "none", padding: 0, marginBlockStart: "1.25rem" }}>
        {CANONICAL_SCREENS.map((s) => (
          <li key={s.id} style={{ padding: "0.75rem", borderRadius: "var(--m3-radius-md)", background: "var(--m3-surface-container-low)", border: "1px solid var(--m3-outline-variant)" }}>
            <strong>{s.id}</strong> — {s.title}
            <div style={{ fontSize: "0.8rem", color: "var(--m3-on-surface-variant)", marginBlockStart: "0.25rem" }}>
              {s.workspace} · M{s.milestone} · <Link href={s.route.replace(/\[[^\]]+\]/g, "demo")}>{s.route}</Link>
            </div>
          </li>
        ))}
      </ul>
    </main>
  );
}

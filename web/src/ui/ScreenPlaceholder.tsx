import type { CanonicalScreenSpec } from "@/lib/screen-registry";

export function ScreenPlaceholder({ screen }: { screen: CanonicalScreenSpec }) {
  return (
    <main
      style={{
        maxWidth: 960,
        margin: "2rem auto",
        padding: "1.5rem",
        borderRadius: "var(--m3-radius-lg)",
        background: "var(--m3-surface-container-low)",
        border: "1px solid var(--m3-outline-variant)",
      }}
    >
      <div style={{ display: "flex", gap: "0.75rem", alignItems: "center", marginBottom: "0.75rem" }}>
        <span
          style={{
            padding: "0.25rem 0.75rem",
            borderRadius: "var(--m3-radius-full)",
            background: "var(--m3-primary-container)",
            color: "var(--m3-on-primary-container)",
            fontWeight: 600,
            fontSize: "0.875rem",
          }}
        >
          {screen.id}
        </span>
        <span style={{ color: "var(--m3-on-surface-variant)", fontSize: "0.875rem" }}>
          {screen.workspace} · Milestone {screen.milestone}
        </span>
      </div>
      <h1 style={{ margin: "0 0 0.5rem 0", fontSize: "1.5rem" }}>{screen.title}</h1>
      <p style={{ margin: 0, color: "var(--m3-on-surface-variant)" }}>
        Route: <code>{screen.route}</code> — Pre-registered M3 screen skeleton (supports Default, Loading, Empty,
        Validation Error, Conflict/System Error, Offline/Reconnecting, Light/Dark &amp; Arabic RTL).
      </p>
    </main>
  );
}

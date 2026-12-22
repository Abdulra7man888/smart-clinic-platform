import { readFileSync } from "node:fs";
import path from "node:path";
import { renderToString } from "react-dom/server";
import { describe, expect, it } from "vitest";
import {
  M3Button, M3Chip, M3Icon, M3NavigationBar, M3_ROLE_NAV,
  M3SafetyBanner, M3StateView, M3TextField,
  m3BarItemsForRole, m3NavItemsForRole, m3RailItemsForRole,
} from "./index";

const globals = readFileSync(
  path.resolve(__dirname, "../../styles/globals.css"),
  "utf8",
);

describe("M3 tokens (Figma 26:26 light / 26:180 dark)", () => {
  it("contains extracted light hex values", () => {
    for (const hex of ["#006a67", "#d2f2f0", "#ba1a1a", "#fafafa", "#1b6d38", "#9a5700"]) {
      expect(globals).toContain(hex);
    }
  });
  it("contains extracted dark hex values", () => {
    for (const hex of ["#4cdada", "#003735", "#121212", "#ffb4ab", "#7dda93"]) {
      expect(globals).toContain(hex);
    }
  });
  it("wires the data-theme dark variant and @theme mapping", () => {
    expect(globals).toContain('@custom-variant dark (&:where([data-theme="dark"]');
    expect(globals).toContain("--color-surface-container-lowest:");
    expect(globals).toContain("--shadow-m3-5:");
    expect(globals).toContain("--radius-m3-xl:");
    expect(globals).toContain('@utility text-display-lg');
    expect(globals).toContain('html[dir="rtl"] .text-headline-lg');
  });
});

describe("M3 components render", () => {
  it("button variants + icon", () => {
    const html = renderToString(
      <M3Button variant="destructive" icon="call_end">End Call</M3Button>,
    );
    expect(html).toContain("End Call");
    expect(html).toContain("call_end");
    expect(html).toContain("bg-error");
  });
  it("icon name mapping for Figma calendar/record", () => {
    expect(renderToString(<M3Icon name="calendar" />)).toContain("calendar_month");
    expect(renderToString(<M3Icon name="record" />)).toContain("fiber_manual_record");
    expect(renderToString(<M3Icon name="arrow_back" />)).toContain("m3-icon-mirror");
  });
  it("chip, field, banner, state, nav", () => {
    expect(renderToString(<M3Chip variant="success">Confirmed</M3Chip>))
      .toContain("bg-success-container");
    expect(renderToString(<M3TextField label="Email" errorText="Bad" />))
      .toContain("Bad");
    expect(renderToString(
      <M3SafetyBanner variant="critical" title="SEVERE ALLERGY" />,
    )).toContain("bg-error-container");
    expect(renderToString(<M3StateView variant="conflict" />))
      .toContain("Time slot taken");
    expect(renderToString(
      <M3NavigationBar items={M3_ROLE_NAV.patient.slice(0, 5)} activeId="home" />,
    )).toContain("bg-secondary-container");
  });
  it("role nav mirrors Figma drawers, rails, and mobile bars", () => {
    expect(M3_ROLE_NAV.patient.map((i) => i.label)).toEqual([
      "Home", "Find Care", "My Visits", "Health Records", "Prescriptions", "Billing & Plans", "Profile & Family",
    ]);
    expect(m3BarItemsForRole("Patient", "en").map((i) => i.label)).toEqual([
      "Home", "Care", "Visits", "Records", "Profile",
    ]);
    expect(m3RailItemsForRole("Patient", "en").map((i) => i.label)).toEqual([
      "Home", "Care", "Visits", "Records", "Billing", "Profile",
    ]);
    expect(M3_ROLE_NAV.doctor.map((i) => i.label)).toContain("Activity & Pay");
    expect(m3NavItemsForRole("Nurse", "en").map((i) => i.label)).toEqual([
      "Triage Board", "Vitals Editor", "Follow-Up Tasks",
    ]);
  });
});

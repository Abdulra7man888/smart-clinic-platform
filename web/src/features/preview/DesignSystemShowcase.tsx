"use client";

import { useState } from "react";
import { useI18n } from "@/lib/i18n";
import {
  M3BottomSheet, M3Button, M3Card, M3CardActions, M3CardContent,
  M3CardHeader, M3Checkbox, M3Chip, M3Dialog, M3Fab, M3IconButton,
  M3NavigationBar, M3NavigationDrawer, M3NavigationRail, M3Radio,
  M3SafetyBanner, M3SearchBar, M3SegmentedButton, M3Select, M3SideSheet,
  M3Snackbar, M3StateView, M3Switch, M3Tabs, M3TextField, M3TopAppBar,
  m3BarItemsForRole, m3NavItemsForRole, m3RailItemsForRole,
} from "@/components/m3";
import { Section } from "./DesignSystemFoundations";

export function ActionsShowcase() {
  const [segment, setSegment] = useState<string | string[]>("video");
  const [filter, setFilter] = useState(true);
  return (
    <Section title="Actions, chips & selection (30:2)">
      <div className="flex flex-wrap items-center gap-3">
        <M3Button icon="videocam">Join Visit</M3Button>
        <M3Button variant="tonal">Tonal</M3Button>
        <M3Button variant="outlined">Outlined</M3Button>
        <M3Button variant="text">Text</M3Button>
        <M3Button variant="elevated" icon="add">Elevated</M3Button>
        <M3Button variant="destructive" icon="call_end">End Call</M3Button>
        <M3Button loading>Loading</M3Button>
        <M3Button disabled>Disabled</M3Button>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <M3IconButton icon="mic" label="Microphone" variant="filled" selected />
        <M3IconButton icon="videocam" label="Camera" variant="tonal" />
        <M3IconButton icon="screen_share" label="Share screen" variant="outlined" />
        <M3IconButton icon="notifications" label="Notifications" badge={3} />
        <M3IconButton icon="call_end" label="End call" variant="destructive" />
        <M3Fab icon="add" label="New visit" />
        <M3Fab icon="calendar" label="Book visit" extended variant="surface" />
      </div>
      <M3SegmentedButton
        ariaLabel="Visit type"
        value={segment}
        onChange={setSegment}
        segments={[
          { value: "video", label: "Video", icon: "videocam" },
          { value: "audio", label: "Audio", icon: "mic" },
          { value: "chat", label: "Chat", icon: "chat" },
        ]}
      />
      <div className="flex flex-wrap gap-2">
        <M3Chip variant="assist" icon="calendar">Assist</M3Chip>
        <M3Chip variant="filter" selected={filter} onClick={() => setFilter(!filter)}>
          Filter
        </M3Chip>
        <M3Chip variant="input" onRemove={() => undefined}>Input</M3Chip>
        <M3Chip variant="suggestion">Suggestion</M3Chip>
        <M3Chip variant="success" icon="check_circle">Confirmed</M3Chip>
        <M3Chip variant="warning" icon="warning">Pending</M3Chip>
        <M3Chip variant="error" icon="error">Allergy</M3Chip>
        <M3Chip variant="info">Lab ready</M3Chip>
        <M3Chip variant="neutral">Draft</M3Chip>
      </div>
      <div className="flex flex-wrap items-center gap-x-8 gap-y-2">
        <M3Switch label="Notifications" defaultChecked />
        <M3Switch label="Audio only" />
        <M3Checkbox label="Consent to telehealth" defaultChecked />
        <M3Checkbox label="Indeterminate" indeterminate />
        <M3Radio value="a" label="Video" defaultChecked />
        <M3Radio value="b" label="Audio" />
      </div>
    </Section>
  );
}

export function InputsShowcase() {
  const [tab, setTab] = useState("upcoming");
  return (
    <Section title="Inputs, cards & tabs (30:136)">
      <M3SearchBar placeholder="Search doctors, specialties…" />
      <div className="grid gap-4 sm:grid-cols-2">
        <M3TextField label="Full name" leadingIcon="person" helperText="As on your ID" />
        <M3TextField label="Email" variant="filled" defaultValue="patient@example.com" />
        <M3TextField
          label="Verification code"
          leadingIcon="lock"
          errorText="Incorrect code. Try again."
          defaultValue="000000"
        />
        <M3Select label="Specialty" defaultValue="cardiology">
          <option value="cardiology">Cardiology</option>
          <option value="dermatology">Dermatology</option>
          <option value="pediatrics">Pediatrics</option>
        </M3Select>
      </div>
      <M3Tabs
        ariaLabel="Visits"
        value={tab}
        onChange={setTab}
        tabs={[
          { value: "upcoming", label: "Upcoming", icon: "calendar", badge: 2 },
          { value: "past", label: "Past", icon: "folder" },
          { value: "labs", label: "Labs", icon: "science" },
        ]}
      />
      <M3Tabs
        ariaLabel="Record sections"
        variant="secondary"
        tabs={[
          { value: "summary", label: "Summary" },
          { value: "prescriptions", label: "Prescriptions" },
          { value: "results", label: "Results" },
        ]}
      />
      <div className="grid gap-4 sm:grid-cols-3">
        {(["elevated", "filled", "outlined"] as const).map((variant) => (
          <M3Card key={variant} variant={variant}>
            <M3CardHeader title={`${variant} card`} subtitle="Cardiology · Tomorrow 10:30" />
            <M3CardContent>Video visit with lab review and e-prescription.</M3CardContent>
            <M3CardActions>
              <M3Button variant="text">Details</M3Button>
              <M3Button>Join</M3Button>
            </M3CardActions>
          </M3Card>
        ))}
      </div>
      <div className="flex flex-col gap-3">
        <M3SafetyBanner
          variant="critical"
          title="SEVERE ALLERGY: PENICILLIN (Anaphylaxis)"
          description="Blocked from Amoxicillin & Beta-Lactam eRx"
        />
        <M3SafetyBanner
          variant="breakGlass"
          title="Break-Glass access active"
          description="Emergency override is being audit-logged."
        />
        <M3SafetyBanner
          variant="warning"
          title="Drug interaction warning"
          description="Review dosage before prescribing."
        />
        <M3SafetyBanner
          variant="ai"
          title="AI summary ready"
          description="Draft visit notes generated for clinician review."
        />
        <M3SafetyBanner variant="success" title="Prescription sent to pharmacy" />
      </div>
    </Section>
  );
}

export function OverlaysShowcase() {
  const [dialog, setDialog] = useState(false);
  const [sheet, setSheet] = useState(false);
  const [side, setSide] = useState(false);
  const [snack, setSnack] = useState(false);
  return (
    <Section title="Overlays (30:250 · 30:262 · 30:269 · 30:275)">
      <div className="flex flex-wrap gap-3">
        <M3Button variant="outlined" onClick={() => setDialog(true)}>Dialog</M3Button>
        <M3Button variant="outlined" onClick={() => setSheet(true)}>Bottom sheet</M3Button>
        <M3Button variant="outlined" onClick={() => setSide(true)}>Side sheet</M3Button>
        <M3Button variant="outlined" onClick={() => setSnack(true)}>Snackbar</M3Button>
      </div>
      <M3Dialog
        open={dialog}
        onClose={() => setDialog(false)}
        icon="warning"
        title="Confirm Clinical Action?"
        confirmLabel="Confirm"
      >
        This action is logged in the immutable audit ledger with your clinician
        ID and timestamp.
      </M3Dialog>
      <M3BottomSheet open={sheet} onClose={() => setSheet(false)} title="Choose a time">
        <p className="text-body-md text-on-surface-variant">
          Bottom sheet content — drag handle, top radius 28.
        </p>
        <div className="flex gap-2 pt-4">
          <M3Chip variant="filter" selected>10:30</M3Chip>
          <M3Chip variant="filter">11:00</M3Chip>
          <M3Chip variant="filter">11:30</M3Chip>
        </div>
      </M3BottomSheet>
      <M3SideSheet
        open={side}
        onClose={() => setSide(false)}
        title="Patient details"
        footer={<M3Button fullWidth onClick={() => setSide(false)}>Done</M3Button>}
      >
        <p className="text-body-md text-on-surface-variant">
          400px logical-end sheet; mirrors to the left in Arabic RTL.
        </p>
      </M3SideSheet>
      <M3Snackbar
        open={snack}
        message="Visit booked for tomorrow 10:30"
        actionLabel="Undo"
        onAction={() => setSnack(false)}
        onClose={() => setSnack(false)}
      />
    </Section>
  );
}

export function NavigationShowcase() {
  const { locale } = useI18n();
  const [active, setActive] = useState("home");
  const drawerItems = m3NavItemsForRole("Patient", locale);
  const railItems = m3RailItemsForRole("Patient", locale);
  const barItems = m3BarItemsForRole("Patient", locale);
  return (
    <Section title="Navigation (31:67)">
      <div className="overflow-hidden rounded-m3-md border border-outline-variant">
        <M3TopAppBar
          title={locale === "ar" ? "عيادات الشفاء" : "Al-Shifa"}
          subtitle={locale === "ar" ? "بوابة المريض" : "Patient Portal"}
          actions={
            <M3IconButton icon="notifications" label="Notifications" badge={2} />
          }
        />
      </div>
      <div className="grid gap-4 lg:grid-cols-[260px_80px_1fr]">
        <div className="h-[520px] overflow-hidden rounded-m3-md border border-outline-variant">
          <M3NavigationDrawer
            items={drawerItems}
            activeId={active}
            onSelect={setActive}
            clinicName={locale === "ar" ? "عيادات الشفاء" : "Al-Shifa"}
            portalLabel={locale === "ar" ? "بوابة المريض" : "Patient Portal"}
            userName={locale === "ar" ? "سارة المنصور" : "Sara Al-Mansour"}
            userRole={locale === "ar" ? "حساسية: البنسلين" : "Allergy: Penicillin"}
            userInitials={locale === "ar" ? "س" : "S"}
          />
        </div>
        <div className="h-[520px] overflow-hidden rounded-m3-md border border-outline-variant">
          <M3NavigationRail
            items={railItems}
            activeId={active}
            onSelect={setActive}
          />
        </div>
        <div className="flex items-end rounded-m3-md bg-surface-container p-2">
          <M3NavigationBar
            items={barItems}
            activeId={active}
            onSelect={setActive}
            className="w-full"
          />
        </div>
      </div>
    </Section>
  );
}

export function StatesShowcase() {
  return (
    <Section title="Global states — Page 09 (49:2 / 49:574)">
      <div className="grid gap-4 md:grid-cols-2">
        <div className="rounded-m3-md border border-outline-variant">
          <M3StateView variant="loading" />
        </div>
        {(["empty", "conflict", "offline", "audioOnly", "incorrectCode",
           "paymentDeclined", "cameraAccess", "autoRefunded"] as const).map((v) => (
          <div key={v} className="rounded-m3-md border border-outline-variant">
            <M3StateView variant={v} />
          </div>
        ))}
      </div>
    </Section>
  );
}

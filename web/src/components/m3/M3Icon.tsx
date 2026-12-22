import { cx } from "./utils";

/**
 * Figma-matched M3 icon component.
 * - Uses verified Figma stroke SVG vectors (/assets/icons/*.svg) rendered via
 *   CSS mask-image + background-color: currentColor so every icon matches
 *   Figma 1:1 AND adapts cleanly to both Light and Dark Mode semantic colors.
 * - Renders the official 4-color Google mark directly as an <img>.
 * - Falls back seamlessly to Material Symbols Rounded for additional glyphs.
 */
export type M3IconName =
  | "home" | "search" | "search_off" | "calendar" | "calendar_month" | "folder"
  | "person" | "group" | "notifications" | "stethoscope" | "videocam"
  | "videocam_off" | "mic" | "mic_off" | "call_end" | "screen_share"
  | "person_add" | "record" | "chat" | "hearing" | "lock" | "visibility"
  | "visibility_off" | "fingerprint" | "verified" | "verified_user" | "shield" | "warning"
  | "error" | "check_circle" | "check" | "close" | "add" | "edit" | "delete"
  | "upload" | "download" | "qr_code" | "medication" | "local_pharmacy" | "science"
  | "monitor_heart" | "auto_awesome" | "dashboard" | "meeting_room" | "apartment"
  | "receipt" | "payments" | "currency_exchange" | "assignment" | "bar_chart" | "sell"
  | "settings" | "dark_mode" | "language"
  | "arrow_back" | "arrow_forward" | "chevron_right" | "chevron_left"
  | "expand_more" | "send" | "send_rtl" | "star" | "mail" | "call"
  | "logout" | "login" | "menu" | "schedule" | "help" | "more_horiz" | "more_vert" | "google";

/** Figma name → canonical glyph / SVG basename where they differ. */
const GLYPH: Partial<Record<M3IconName, string>> = {
  calendar: "calendar_month",
  record: "fiber_manual_record",
  send_rtl: "send",
};

/**
 * Monochrome stroke SVGs exported directly from Figma into /assets/icons/.
 * "settings" intentionally falls back to Material Symbols Rounded's gear glyph
 * instead of the sun-like vector so every icon clearly matches its label.
 */
const SVG_MASK_ICONS: ReadonlySet<string> = new Set([
  "add", "home", "search", "calendar_month", "folder", "medication",
  "payments", "person", "expand_more", "chat", "language", "notifications",
  "error", "dashboard", "schedule", "videocam", "science", "verified",
  "warning", "lock", "visibility", "arrow_forward", "fingerprint", "qr_code",
  "chevron_right", "check_circle", "check", "dark_mode", "logout",
  "monitor_heart", "meeting_room", "person_add", "receipt",
  "shield", "download",
]);

/** Directional glyphs that mirror in RTL (CSS in globals.css). */
const MIRROR: ReadonlySet<M3IconName> = new Set([
  "arrow_back",
  "arrow_forward",
  "chevron_left",
  "chevron_right",
  "send",
]);

export interface M3IconProps {
  name: M3IconName;
  /** Optical size in dp/px. Default is 20 to match Figma UI density. */
  size?: number;
  /** Filled variant (FILL axis 1) for Material Symbols fallback. */
  filled?: boolean;
  weight?: 300 | 400 | 500 | 600;
  className?: string;
  /** Accessible label; omit for decorative icons (aria-hidden). */
  label?: string;
}

export function M3Icon({
  name,
  size = 20,
  filled = false,
  weight = 400,
  className,
  label,
}: M3IconProps) {
  const glyph = GLYPH[name] ?? name;
  const mirrorClass = cx(
    MIRROR.has(name) && "m3-icon-mirror",
    name === "send_rtl" && "m3-icon-mirror-always",
  );

  if (name === "google") {
    return (
      <img
        src="/assets/icons/google.svg"
        alt={label ?? ""}
        width={size}
        height={size}
        aria-hidden={label ? undefined : true}
        className={cx("inline-block shrink-0 select-none", className)}
        style={{ width: size, height: size }}
      />
    );
  }

  if (SVG_MASK_ICONS.has(glyph)) {
    const maskUrl = `url("/assets/icons/${glyph}.svg")`;
    return (
      <span
        data-icon={glyph}
        className={cx("m3-svg-mask select-none", mirrorClass, className)}
        style={{
          width: size,
          height: size,
          maskImage: maskUrl,
          WebkitMaskImage: maskUrl,
        }}
        role={label ? "img" : undefined}
        aria-label={label}
        aria-hidden={label ? undefined : true}
      />
    );
  }

  return (
    <span
      data-icon={glyph}
      className={cx("material-symbols-rounded select-none", mirrorClass, className)}
      style={{
        fontSize: size,
        width: size,
        height: size,
        fontVariationSettings: `"FILL" ${filled ? 1 : 0}, "wght" ${weight}, "GRAD" 0, "opsz" ${size}`,
      }}
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    >
      {glyph}
    </span>
  );
}

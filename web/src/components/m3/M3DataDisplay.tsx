"use client";

import type { ReactNode } from "react";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx, focusRing } from "./utils";

/**
 * Unified Figma M3 data-display primitives:
 * - M3StatusBadge: bilingual status pills locked to docs/06b-design-system-material3.md
 *   (Waiting/في الانتظار = green, Checked In/تم تسجيل الحضور = teal, Confirmed/مؤكد = neutral)
 * - M3Row: tactile Figma list row (min-h-12, 16px radius, outline-variant border)
 * - M3StatsGrid: 2-col mobile -> 4-col desktop KPI strip
 * - M3ResponsiveTable: bordered M3 table collapsing into 2-col stacked cards < 720px
 * - M3BrandMark: Al-Shifa teal mark + bilingual subtitle
 */

export type M3BadgeTone =
  | "neutral"
  | "primary"
  | "tonal"
  | "success"
  | "warning"
  | "error"
  | "info";

export const M3_TONE_CLASSES: Record<M3BadgeTone, string> = {
  neutral: "bg-surface-container-high text-on-surface",
  primary: "bg-primary-container text-on-primary-container",
  tonal: "bg-secondary-container text-on-secondary-container",
  success: "bg-success-container text-on-success-container",
  warning: "bg-warning-container text-on-warning-container",
  error: "bg-error-container text-on-error-container",
  info: "bg-tertiary-container text-on-tertiary-container",
};

export function M3Badge({
  children,
  tone = "neutral",
  icon,
  className,
}: {
  children: ReactNode;
  tone?: M3BadgeTone;
  icon?: M3IconName;
  className?: string;
}) {
  return (
    <span
      className={cx(
        "inline-flex max-w-full items-center gap-1 rounded-m3-full px-2.5 py-1 text-label-md",
        M3_TONE_CLASSES[tone],
        className,
      )}
    >
      {icon && <M3Icon name={icon} size={14} />}
      {children}
    </span>
  );
}

/**
 * Canonical status tone + Arabic label map.
 * Matches docs/06b-design-system-material3.md §Status Pills exactly:
 *   - Waiting / في الانتظار -> success (green)
 *   - Checked In / تم تسجيل الحضور -> primary (teal)
 *   - Confirmed / Scheduled / مؤكد -> neutral
 */
const STATUS_MAP: Record<string, { en: string; ar: string; tone: M3BadgeTone }> = {
  waiting: { en: "Waiting", ar: "في الانتظار", tone: "success" },
  checkedin: { en: "Checked In", ar: "تم تسجيل الحضور", tone: "primary" },
  checked_in: { en: "Checked In", ar: "تم تسجيل الحضور", tone: "primary" },
  "checked in": { en: "Checked In", ar: "تم تسجيل الحضور", tone: "primary" },
  confirmed: { en: "Confirmed", ar: "مؤكد", tone: "neutral" },
  scheduled: { en: "Scheduled", ar: "مؤكد", tone: "neutral" },
  booked: { en: "Booked", ar: "محجوز", tone: "neutral" },
  ready: { en: "Ready", ar: "جاهز", tone: "success" },
  inprogress: { en: "In Progress", ar: "قيد التنفيذ", tone: "primary" },
  in_progress: { en: "In Progress", ar: "قيد التنفيذ", tone: "primary" },
  "in progress": { en: "In Progress", ar: "قيد التنفيذ", tone: "primary" },
  completed: { en: "Completed", ar: "مكتمل", tone: "success" },
  paid: { en: "Paid", ar: "مدفوعة", tone: "success" },
  active: { en: "Active", ar: "نشط", tone: "success" },
  healthy: { en: "Healthy", ar: "جيد", tone: "success" },
  optimal: { en: "Optimal", ar: "مثالي", tone: "primary" },
  pending: { en: "Pending", ar: "قيد الانتظار", tone: "warning" },
  due: { en: "Due", ar: "مستحقة", tone: "warning" },
  "partially paid": { en: "Partially Paid", ar: "مدفوعة جزئياً", tone: "warning" },
  refunded: { en: "Refunded", ar: "مستردة", tone: "tonal" },
  voided: { en: "Voided", ar: "ملغاة", tone: "neutral" },
  cancelled: { en: "Cancelled", ar: "ملغى", tone: "error" },
  canceled: { en: "Cancelled", ar: "ملغى", tone: "error" },
  failed: { en: "Failed", ar: "فشلت", tone: "error" },
  revoked: { en: "Revoked", ar: "ملغاة", tone: "error" },
  expired: { en: "Expired", ar: "منتهية", tone: "error" },
  noshow: { en: "No-Show", ar: "لم يحضر", tone: "error" },
  no_show: { en: "No-Show", ar: "لم يحضر", tone: "error" },
  "no-show": { en: "No-Show", ar: "لم يحضر", tone: "error" },
  open: { en: "Open", ar: "مفتوحة", tone: "primary" },
  finalized: { en: "Finalized", ar: "مكتملة ومعتمدة", tone: "success" },
  signed: { en: "Signed", ar: "موقعة", tone: "success" },
  dispensed: { en: "Dispensed", ar: "تم الصرف", tone: "tonal" },
  draft: { en: "Draft", ar: "مسودة", tone: "neutral" },
  ordered: { en: "Ordered", ar: "تم الطلب", tone: "info" },
  samplecollected: { en: "Sample Collected", ar: "تم سحب العينة", tone: "primary" },
  resultreceived: { en: "Result Ready", ar: "النتيجة جاهزة", tone: "warning" },
  reviewedbydoctor: { en: "Reviewed", ar: "تمت المراجعة", tone: "success" },
  inactive: { en: "Inactive", ar: "غير نشط", tone: "neutral" },
  refuted: { en: "Refuted", ar: "غير مؤكدة", tone: "neutral" },
  resolved: { en: "Resolved", ar: "تم الشفاء", tone: "success" },
  chronic: { en: "Chronic", ar: "مزمنة", tone: "warning" },
  clean: { en: "Verified", ar: "تم الفحص", tone: "success" },
  pendingscan: { en: "Scanning", ar: "قيد الفحص", tone: "warning" },
  infected: { en: "Blocked", ar: "محظور", tone: "error" },
  normal: { en: "Normal", ar: "طبيعي", tone: "success" },
  low: { en: "Low", ar: "منخفض", tone: "warning" },
  high: { en: "High", ar: "مرتفع", tone: "error" },
  criticallow: { en: "Critical Low", ar: "منخفض بشدة", tone: "error" },
  criticalhigh: { en: "Critical High", ar: "مرتفع بشدة", tone: "error" },
  abnormal: { en: "Abnormal", ar: "غير طبيعي", tone: "error" },
  notapplicable: { en: "Not Required", ar: "غير مطلوب", tone: "neutral" },
  issued: { en: "Issued", ar: "صادرة", tone: "primary" },
  skipped: { en: "Skipped", ar: "تم التخطي", tone: "neutral" },
  discontinued: { en: "Discontinued", ar: "متوقفة", tone: "error" },
  routine: { en: "Routine", ar: "عادي", tone: "neutral" },
  urgent: { en: "Urgent", ar: "عاجل", tone: "warning" },
  emergency: { en: "Emergency", ar: "طارئ", tone: "error" },
};

export function M3StatusBadge({
  status,
  locale = "en",
  className,
}: {
  status: string;
  locale?: "en" | "ar";
  className?: string;
}) {
  const key = status.trim().toLowerCase();
  const entry = STATUS_MAP[key];
  const label = entry ? (locale === "ar" ? entry.ar : entry.en) : status;
  return (
    <M3Badge tone={entry?.tone ?? "neutral"} className={className}>
      {label}
    </M3Badge>
  );
}

export interface M3RowProps {
  icon?: M3IconName;
  iconClassName?: string;
  title: ReactNode;
  detail?: ReactNode;
  /** Optional status pill anchored cleanly in the top-end header corner. */
  status?: ReactNode;
  /** Optional vertical 3-dots overflow menu anchored safely in the top-end corner. */
  menu?: ReactNode;
  /** Optional action buttons rendered in a clean bottom action strip (never squishing text). */
  actions?: ReactNode;
  /** Legacy trailing element (compact badge, timestamp, or single switch). */
  aside?: ReactNode;
  onClick?: () => void;
  pressed?: boolean;
  className?: string;
}

export function M3Row({
  icon,
  iconClassName,
  title,
  detail,
  status,
  menu,
  actions,
  aside,
  onClick,
  pressed,
  className,
}: M3RowProps) {
  const hasStructuredFooter = Boolean(actions);
  const content = (
    <div className="min-w-0 flex-1">
      <div className="flex flex-wrap items-start justify-between gap-x-2 gap-y-2">
        <div className="flex min-w-[150px] flex-1 items-start gap-3">
          {icon && (
            <span className="mt-0.5 grid size-9 shrink-0 place-items-center rounded-m3-md bg-surface-container-low text-primary">
              <M3Icon name={icon} size={18} className={iconClassName} />
            </span>
          )}
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="text-title-sm text-on-surface">{title}</span>
              {(status || menu) && (
                <span className="flex shrink-0 items-center gap-1">
                  {status}
                  {menu}
                </span>
              )}
            </div>
            {detail && (
              <p className="mt-1 text-body-sm text-on-surface-variant">{detail}</p>
            )}
          </div>
        </div>
        {!hasStructuredFooter && !menu && (aside ?? (onClick && (
          <span className="self-center">
            <M3Icon name="chevron_right" size={18} className="text-on-surface-variant" />
          </span>
        )))}
      </div>
      {hasStructuredFooter && (
        <div className="mt-3 flex flex-wrap items-center justify-end gap-2 border-t border-outline-variant/60 pt-3">
          {actions}
        </div>
      )}
    </div>
  );

  const base = cx(
    "flex min-h-12 w-full items-center gap-3 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-3.5 text-start transition-colors",
    pressed && "border-primary bg-primary-container/25",
    className,
  );

  if (onClick) {
    return (
      <button
        type="button"
        onClick={onClick}
        aria-pressed={pressed}
        className={cx(base, "hover:bg-surface-container-low", focusRing)}
      >
        {content}
      </button>
    );
  }
  return <div className={base}>{content}</div>;
}

export interface M3StatItem {
  label: string;
  value: string | number;
  detail: string;
  tone?: "primary" | "success" | "warning" | "error";
  onClick?: () => void;
}

const STAT_TONE: Record<NonNullable<M3StatItem["tone"]>, string> = {
  primary: "text-primary",
  success: "text-success",
  warning: "text-warning",
  error: "text-error",
};

export function M3StatsGrid({
  items,
  className,
}: {
  items: M3StatItem[];
  className?: string;
}) {
  return (
    <div className={cx("grid grid-cols-2 gap-3 @min-[850px]:grid-cols-4", className)}>
      {items.map((item) => (
        <div
          key={item.label}
          className="min-w-0 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-3.5"
        >
          <p className="text-body-sm text-on-surface-variant">{item.label}</p>
          <div
            className={cx(
              "my-1 text-headline-sm text-on-surface",
              item.tone && STAT_TONE[item.tone],
            )}
          >
            {item.onClick ? (
              <button
                type="button"
                onClick={item.onClick}
                className={cx("text-start hover:underline", focusRing)}
              >
                {item.value}
              </button>
            ) : (
              item.value
            )}
          </div>
          <p className="text-body-sm text-on-surface-variant">{item.detail}</p>
        </div>
      ))}
    </div>
  );
}

export interface M3TableRow {
  id: string;
  cells: ReactNode[];
}

export function M3ResponsiveTable({
  columns,
  rows,
  selectedId,
  onSelect,
  ariaLabel,
  emptyTitle = "No records to show",
  emptyDetail = "Check the current view or adjust your filters.",
  emptyAction,
}: {
  columns: string[];
  rows: M3TableRow[];
  selectedId?: string;
  onSelect?: (id: string) => void;
  ariaLabel?: string;
  emptyTitle?: string;
  emptyDetail?: string;
  emptyAction?: ReactNode;
}) {
  if (!rows.length) {
    return (
      <div className="grid justify-items-start gap-2 rounded-m3-lg border border-dashed border-outline bg-surface-container-low p-4">
        <M3Icon name="search_off" size={22} className="text-primary" />
        <p className="text-title-sm text-on-surface">{emptyTitle}</p>
        <p className="text-body-md text-on-surface-variant">{emptyDetail}</p>
        {emptyAction}
      </div>
    );
  }

  return (
    <div className="@container min-w-0 rounded-m3-lg border border-outline-variant bg-surface-container-lowest">
      <table
        role="table"
        aria-label={ariaLabel}
        className="w-full table-fixed text-start @max-[720px]:block"
      >
        <thead role="rowgroup" className="bg-surface-container-low @max-[720px]:sr-only">
          <tr role="row">
            {columns.map((col) => (
              <th
                key={col}
                role="columnheader"
                scope="col"
                className="border-b border-outline-variant px-3.5 py-2.5 text-start text-label-md text-on-surface-variant"
              >
                {col}
              </th>
            ))}
          </tr>
        </thead>
        <tbody role="rowgroup" className="@max-[720px]:block">
          {rows.map((row) => {
            const selected = row.id === selectedId;
            return (
              <tr
                role="row"
                key={row.id}
                className={cx(
                  "border-b border-outline-variant last:border-b-0 @max-[720px]:grid @max-[720px]:grid-cols-2 @max-[720px]:gap-2 @max-[720px]:p-3",
                  selected && "bg-secondary-container/60 text-on-secondary-container",
                )}
              >
                {row.cells.map((cell, index) => (
                  <td
                    role="cell"
                    key={index}
                    className="break-words text-body-md @min-[720px]:px-3.5 @min-[720px]:py-3"
                  >
                    <span
                      aria-hidden="true"
                      className="block text-label-sm text-on-surface-variant @min-[720px]:hidden"
                    >
                      {columns[index]}
                    </span>
                    {index === 0 && onSelect ? (
                      <button
                        type="button"
                        aria-pressed={selected}
                        onClick={() => onSelect(row.id)}
                        className={cx(
                          "min-h-10 text-start font-medium text-primary underline underline-offset-4",
                          focusRing,
                        )}
                      >
                        {cell}
                      </button>
                    ) : (
                      cell
                    )}
                  </td>
                ))}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

export function M3BrandMark({
  title = "Al-Shifa",
  subtitle = "Medical Group",
  compact = false,
}: {
  title?: string;
  subtitle?: string;
  compact?: boolean;
}) {
  return (
    <span className="flex min-w-0 items-center gap-3">
      <span className="grid size-9 shrink-0 place-items-center rounded-m3-md bg-primary text-on-primary">
        <M3Icon name="add" size={18} />
      </span>
      {!compact && (
        <span className="min-w-0">
          <strong className="block truncate text-title-md leading-5 text-on-surface">
            {title}
          </strong>
          {subtitle && (
            <span className="mt-0.5 block truncate text-body-sm text-on-surface-variant">
              {subtitle}
            </span>
          )}
        </span>
      )}
    </span>
  );
}

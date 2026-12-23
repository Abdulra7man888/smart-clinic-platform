"use client";

import React, { useState } from "react";
import {
  M3Badge,
  M3Button,
  M3Row,
  M3SegmentedButton,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";

export { GuestVideoJoinScreen } from "./GuestVideoJoinScreen";
export { VerifyRxScreen } from "./VerifyRxScreen";

export function NotificationsCenterScreen() {
  const { locale } = useI18n();
  const ar = locale === "ar";
  const [filter, setFilter] = useState("all");
  const [items, setItems] = useState([
    { id: "1", cat: "visit", unread: true, en: "Video visit with Dr. Omar Hassan starts in 30 minutes", ar: "تبدأ الاستشارة المرئية مع د. عمر حسن خلال ٣٠ دقيقة", time: "10m ago" },
    { id: "2", cat: "clinical", unread: true, en: "Lipid Panel lab results have been signed and released", ar: "تم اعتماد وإصدار نتائج تحليل الدهون", time: "2h ago" },
    { id: "3", cat: "billing", unread: false, en: "Receipt INV-2026-1042 (287.50 SAR incl. VAT) is ready", ar: "إيصال الفاتورة INV-2026-1042 جاهز للتحميل", time: "Yesterday" },
  ]);

  const visible = filter === "unread" ? items.filter((i) => i.unread) : items;

  return (
    <M3AppShell title={ar ? "الإشعارات" : "Notifications"} activePath="/notifications">
      <div className="grid gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <M3SegmentedButton
            ariaLabel={ar ? "تصفية الإشعارات" : "Filter notifications"}
            value={filter}
            onChange={(v) => setFilter(String(v))}
            segments={[
              { value: "all", label: ar ? "الكل" : "All" },
              { value: "unread", label: ar ? "غير مقروءة" : "Unread" },
            ]}
          />
          <M3Button
            variant="tonal"
            onClick={() => setItems((prev) => prev.map((i) => ({ ...i, unread: false })))}
          >
            {ar ? "تمييز الكل كمقروء" : "Mark all read"}
          </M3Button>
        </div>

        <div className="grid gap-2.5">
          {visible.map((item) => (
            <M3Row
              key={item.id}
              icon={item.cat === "billing" ? "receipt" : item.cat === "clinical" ? "science" : "notifications"}
              title={ar ? item.ar : item.en}
              detail={item.time}
              status={item.unread ? <M3Badge tone="primary">{ar ? "جديد" : "Unread"}</M3Badge> : <M3Badge tone="neutral">{ar ? "مقروء" : "Read"}</M3Badge>}
              actions={
                item.unread ? (
                  <M3Button
                    variant="text"
                    onClick={() =>
                      setItems((prev) =>
                        prev.map((n) => (n.id === item.id ? { ...n, unread: false } : n)),
                      )
                    }
                  >
                    {ar ? "تمييز كمقروء" : "Mark read"}
                  </M3Button>
                ) : undefined
              }
            />
          ))}
        </div>
      </div>
    </M3AppShell>
  );
}

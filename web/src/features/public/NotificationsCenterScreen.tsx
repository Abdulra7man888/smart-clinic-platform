"use client";

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import Link from "next/link";
import {
  M3Badge,
  M3Button,
  M3Row,
  M3SegmentedButton,
  M3Select,
  M3StateView,
  type M3IconName,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type {
  NotificationDto,
  NotificationListResponseDto,
} from "@/lib/engagement-privacy-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { useClinicRealtime } from "@/lib/ws-client";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

function iconForCategory(cat: string): M3IconName {
  if (cat === "InvoiceReceipt") return "receipt";
  if (cat === "LabResultAbnormal" || cat === "LabResultReady") return "science";
  if (cat === "PrescriptionReady") return "medication";
  if (cat === "BreakGlassAlert" || cat === "SecurityAlert") return "warning";
  return "notifications";
}

/**
 * SCR-009 — Real-Time User Notification Center (`/notifications`).
 * Wired live to `GET /notifications`, `POST /notifications/{id}/read`,
 * `POST /notifications/read-all`, and `/ws/v1` `user.{userId}.notifications`.
 */
export function NotificationsCenterScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, user, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [filter, setFilter] = useState<"all" | "unread">("all");
  const [categoryFilter, setCategoryFilter] = useState("");
  const [items, setItems] = useState<NotificationDto[]>([]);
  const [unreadCount, setUnreadCount] = useState(0);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadNotifications = useCallback(
    async (cursor?: string | null) => {
      if (isHydrating || !accessToken) {
        setLoading(false);
        return;
      }
      if (cursor) {
        setLoadingMore(true);
      } else {
        setLoading(true);
        setError(null);
      }
      try {
        const params = new URLSearchParams({ limit: "25" });
        if (filter === "unread") params.set("unread_only", "true");
        if (categoryFilter) params.set("category", categoryFilter);
        if (cursor) params.set("cursor", cursor);
        const res = await apiRequest<NotificationListResponseDto>(
          `/notifications?${params.toString()}`,
          { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
        );
        setUnreadCount(res.data.unread_count);
        setNextCursor(res.data.meta.has_more ? res.data.meta.next_cursor : null);
        setItems((prev) => (cursor ? [...prev, ...res.data.data] : res.data.data));
      } catch (err) {
        setError(humanizeApiError(err, locale).detail);
      } finally {
        setLoading(false);
        setLoadingMore(false);
      }
    },
    [accessToken, categoryFilter, filter, isHydrating, locale],
  );

  useEffect(() => {
    void loadNotifications();
  }, [loadNotifications]);

  const channels = useMemo(
    () => (user?.id ? [`user.${user.id}.notifications`] : []),
    [user?.id],
  );

  const { status: wsStatus } = useClinicRealtime({
    accessToken,
    channels,
    enabled: !isHydrating && Boolean(accessToken && user?.id),
    onEvent: (ev) => {
      if (ev.event_type === "notification.unread_count_updated") {
        const cnt = Number(ev.payload?.unread_count);
        if (!Number.isNaN(cnt)) setUnreadCount(cnt);
      } else if (ev.event_type === "notification.received") {
        void loadNotifications();
      }
    },
  });

  const handleMarkRead = async (n: NotificationDto) => {
    setBusy(true);
    try {
      await apiRequest(`/notifications/${n.id}/read`, {
        method: "POST",
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setItems((prev) =>
        filter === "unread"
          ? prev.filter((item) => item.id !== n.id)
          : prev.map((item) =>
              item.id === n.id
                ? { ...item, read_at: new Date().toISOString(), delivery_status: "Read" }
                : item,
            ),
      );
      setUnreadCount((c) => Math.max(0, c - 1));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleMarkAllRead = async () => {
    setBusy(true);
    try {
      await apiRequest("/notifications/read-all", {
        method: "POST",
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setUnreadCount(0);
      setItems((prev) =>
        filter === "unread"
          ? []
          : prev.map((item) => ({
              ...item,
              read_at: item.read_at ?? new Date().toISOString(),
              delivery_status: "Read",
            })),
      );
      showToast(L(locale, "All notifications marked read", "تم تمييز جميع الإشعارات كمقروءة"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  return (
    <M3AppShell title={L(locale, "Notifications", "الإشعارات")} activePath="/notifications">
      <div className="grid min-w-0 max-w-full gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <M3SegmentedButton
              ariaLabel={L(locale, "Filter notifications", "تصفية الإشعارات")}
              value={filter}
              onChange={(v) => setFilter(v === "unread" ? "unread" : "all")}
              segments={[
                { value: "all", label: L(locale, "All", "الكل") },
                {
                  value: "unread",
                  label: L(locale, `Unread (${unreadCount})`, `غير مقروءة (${unreadCount})`),
                },
              ]}
            />
            <M3Badge tone={wsStatus === "connected" ? "success" : "neutral"}>
              {wsStatus === "connected" ? L(locale, "Live", "مباشر") : L(locale, "Synced", "متزامن")}
            </M3Badge>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <div className="min-w-[165px]">
              <M3Select
                label={L(locale, "Category", "التصنيف")}
                value={categoryFilter}
                onChange={(e) => setCategoryFilter(e.target.value)}
              >
                <option value="">{L(locale, "All categories", "جميع التصنيفات")}</option>
                <option value="BookingConfirmation">{L(locale, "Bookings", "الحجوزات")}</option>
                <option value="WaitingRoom">{L(locale, "Waiting Room", "غرفة الانتظار")}</option>
                <option value="LabResultAbnormal">{L(locale, "Urgent Lab Alerts", "تنبيهات مختبر عاجلة")}</option>
                <option value="LabResultReady">{L(locale, "Lab Results", "نتائج المختبر")}</option>
                <option value="PrescriptionReady">{L(locale, "Prescriptions", "الوصفات الطبية")}</option>
                <option value="InvoiceReceipt">{L(locale, "Billing & Receipts", "الفواتير والإيصالات")}</option>
                <option value="SecurityAlert">{L(locale, "Security", "الأمان")}</option>
                <option value="System">{L(locale, "System", "النظام")}</option>
              </M3Select>
            </div>
            <M3Button
              variant="tonal"
              disabled={busy || unreadCount === 0}
              onClick={() => void handleMarkAllRead()}
            >
              {L(locale, "Mark all read", "تمييز الكل كمقروء")}
            </M3Button>
          </div>
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading notifications…", "جارٍ تحميل الإشعارات…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadNotifications()} />
        ) : items.length === 0 ? (
          <M3StateView
            variant="empty"
            title={L(locale, "You're all caught up", "لا توجد إشعارات جديدة")}
            description={L(
              locale,
              "Visit reminders, lab releases, billing receipts, and security alerts will appear here in real time.",
              "ستظهر تذكيرات الزيارات ونتائج المختبر والفواتير والتنبيهات الأمنية هنا بشكل فوري.",
            )}
          />
        ) : (
          <div className="grid gap-2.5">
            {items.map((item) => {
              const unread = !item.read_at;
              const title = locale === "ar" && item.title_ar ? item.title_ar : item.title;
              const body = locale === "ar" && item.body_ar ? item.body_ar : item.body;
              return (
                <M3Row
                  key={item.id}
                  icon={iconForCategory(item.category)}
                  title={title}
                  detail={`${body} · ${new Date(item.created_at).toLocaleString(locale === "ar" ? "ar-SA" : "en-US")}`}
                  status={
                    unread ? (
                      <M3Badge tone={item.priority === "Urgent" ? "error" : "primary"}>
                        {L(locale, "Unread", "جديد")}
                      </M3Badge>
                    ) : (
                      <M3Badge tone="neutral">{L(locale, "Read", "مقروء")}</M3Badge>
                    )
                  }
                  actions={
                    <div className="flex flex-wrap gap-1.5">
                      {item.deep_link_path && (
                        <Link href={item.deep_link_path}>
                          <M3Button variant="outlined">{L(locale, "Open", "فتح")}</M3Button>
                        </Link>
                      )}
                      {unread && (
                        <M3Button variant="text" disabled={busy} onClick={() => void handleMarkRead(item)}>
                          {L(locale, "Mark read", "تمييز كمقروء")}
                        </M3Button>
                      )}
                    </div>
                  }
                />
              );
            })}
            {nextCursor && (
              <div className="flex justify-center pt-2">
                <M3Button variant="outlined" loading={loadingMore} onClick={() => void loadNotifications(nextCursor)}>
                  {L(locale, "Load older notifications", "تحميل إشعارات أقدم")}
                </M3Button>
              </div>
            )}
          </div>
        )}
      </div>
    </M3AppShell>
  );
}

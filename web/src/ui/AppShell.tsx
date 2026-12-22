"use client";

import React from "react";
import { usePathname } from "next/navigation";
import { M3AppShell } from "@/components/m3/M3AppShell";

/**
 * Unified AppShell adapter.
 * Delegates directly to M3AppShell so all 6 workspaces share the exact Figma
 * navigation drawer/rail/bottom bar, Universal Account Menu, Notifications
 * Side Sheet, and Doctor Full/Lite Mode experience.
 */
export function AppShell({
  title,
  screenId,
  children,
}: {
  title: string;
  screenId?: string;
  children: React.ReactNode;
}) {
  const pathname = usePathname();
  return (
    <M3AppShell
      title={title}
      subtitle={screenId}
      activePath={pathname}
    >
      {children}
    </M3AppShell>
  );
}

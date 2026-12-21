"use client";

import React from "react";
import Link from "next/link";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { Button, StateView } from "./primitives";

/**
 * Prevents infinite loading skeletons when session hydration finishes without
 * an authenticated user or required active clinic workspace.
 */
export function WorkspaceGuard({
  requireClinic = false,
  children,
}: {
  requireClinic?: boolean;
  children: React.ReactNode;
}) {
  const { user, activeClinicId, isHydrating } = useAuth();
  const { t } = useI18n();

  if (isHydrating) {
    return <StateView state="loading" title={t("guard.restoring")} />;
  }

  if (!user) {
    return (
      <StateView
        state="empty"
        title={t("guard.signInRequired")}
        description={t("guard.signInDesc")}
        action={
          <Link href="/login">
            <Button>{t("guard.goToSignIn")}</Button>
          </Link>
        }
      />
    );
  }

  if (requireClinic && !activeClinicId) {
    return (
      <StateView
        state="empty"
        title={t("guard.selectClinicTitle")}
        description={t("guard.selectClinicDesc")}
        action={
          <Link href="/admin/organization">
            <Button variant="tonal">{t("guard.openOrgSetup")}</Button>
          </Link>
        }
      />
    );
  }

  return <>{children}</>;
}

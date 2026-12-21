"use client";

import React from "react";
import Link from "next/link";
import { useAuth } from "@/lib/auth-context";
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

  if (isHydrating) {
    return <StateView state="loading" title="Restoring secure session..." />;
  }

  if (!user) {
    return (
      <StateView
        state="empty"
        title="Sign in required"
        description="Please sign in to access this workspace."
        action={
          <Link href="/login">
            <Button>Go to Sign In</Button>
          </Link>
        }
      />
    );
  }

  if (requireClinic && !activeClinicId) {
    return (
      <StateView
        state="empty"
        title="Select an active clinic workspace"
        description="Choose a clinic from the top switcher or Organization Setup to continue."
        action={
          <Link href="/admin/organization">
            <Button variant="tonal">Open Organization Setup</Button>
          </Link>
        }
      />
    );
  }

  return <>{children}</>;
}

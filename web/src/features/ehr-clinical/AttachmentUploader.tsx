"use client";
/**
 * SCR-015 & SCR-042 clinical attachment uploader — M3 rebuild preserving
 * presign-upload -> PUT -> confirm-upload -> Check Scan -> Download.
 */
import { useRef, useState } from "react";
import { M3Button, M3Chip, M3Icon } from "@/components/m3";
import { ApiClientError, apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type {
  AttachmentCategory,
  MedicalAttachmentDto,
  PresignAttachmentUploadResponse,
  PresignedDownloadResponse,
} from "./types";

export interface AttachmentUploaderProps {
  appointmentId?: string;
  patientId?: string | null;
  clinicId?: string | null;
  defaultCategory?: AttachmentCategory;
  onUploaded?: (attachment: MedicalAttachmentDto) => void;
  accept?: string;
  disabled?: boolean;
}

export function AttachmentUploader({
  appointmentId,
  patientId,
  clinicId,
  defaultCategory = "SymptomPhoto",
  onUploaded,
  accept = "image/*,application/pdf",
  disabled,
}: AttachmentUploaderProps) {
  const auth = useAuth();
  const inputRef = useRef<HTMLInputElement>(null);
  const [items, setItems] = useState<MedicalAttachmentDto[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const ctx = () =>
    auth.headersCtx({
      clinicId: clinicId ?? auth.activeClinicId ?? undefined,
      patientProfileId: patientId ?? auth.activePatientProfileId ?? undefined,
    });

  async function upload(file: File) {
    setBusy(true);
    setError(null);
    try {
      const mimeType = file.type || "application/octet-stream";
      const { data: presign } = await apiRequest<PresignAttachmentUploadResponse>(
        "/attachments/presign-upload",
        {
          method: "POST",
          ctx: ctx(),
          onTokenRefreshed: auth.applyAuthResponse,
          body: {
            patient_id: patientId ?? auth.activePatientProfileId ?? null,
            appointment_id: appointmentId ?? null,
            category: defaultCategory,
            file_name: file.name,
            mime_type: mimeType,
            file_size_bytes: file.size,
          },
        },
      );
      const put = await fetch(presign.upload_url, {
        method: "PUT",
        body: file,
        headers: { "Content-Type": mimeType, ...(presign.required_headers ?? {}) },
      });
      if (!put.ok) throw new Error("Upload failed.");
      const { data: confirmed } = await apiRequest<MedicalAttachmentDto>(
        `/attachments/${presign.attachment_id}/confirm-upload`,
        { method: "POST", ctx: ctx(), onTokenRefreshed: auth.applyAuthResponse, body: {} },
      );
      setItems((prev) => [confirmed, ...prev.filter((i) => i.id !== confirmed.id)]);
      onUploaded?.(confirmed);
    } catch (e) {
      setError(e instanceof ApiClientError ? e.problem.detail : e instanceof Error ? e.message : "Upload failed");
    } finally {
      setBusy(false);
    }
  }

  async function refreshScan(id: string) {
    setBusy(true);
    setError(null);
    try {
      const { data } = await apiRequest<MedicalAttachmentDto>(`/attachments/${id}`, {
        ctx: ctx(),
        onTokenRefreshed: auth.applyAuthResponse,
      });
      setItems((prev) => prev.map((i) => (i.id === id ? data : i)));
    } catch (e) {
      setError(e instanceof ApiClientError ? e.problem.detail : "Could not check scan status");
    } finally {
      setBusy(false);
    }
  }

  async function download(id: string) {
    setBusy(true);
    setError(null);
    try {
      const { data } = await apiRequest<PresignedDownloadResponse>(
        `/attachments/${id}/download-url`,
        { ctx: ctx(), onTokenRefreshed: auth.applyAuthResponse },
      );
      if (data.download_url) window.open(data.download_url, "_blank", "noopener,noreferrer");
    } catch (e) {
      setError(e instanceof ApiClientError ? e.problem.detail : "Could not get download URL");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex flex-col gap-3">
      <input
        ref={inputRef}
        type="file"
        className="hidden"
        accept={accept}
        aria-label="Upload clinical attachment"
        disabled={disabled || busy}
        onChange={(e) => {
          const f = e.target.files?.[0];
          if (f) void upload(f);
          e.target.value = "";
        }}
      />
      <div>
        <M3Button
          type="button"
          variant="outlined"
          icon="upload"
          loading={busy}
          disabled={disabled}
          onClick={() => inputRef.current?.click()}
        >
          {busy ? "Uploading…" : "Attach photo / PDF"}
        </M3Button>
      </div>
      {items.length > 0 && (
        <ul className="flex flex-col gap-2">
          {items.map((item) => (
            <li
              key={item.id}
              className="flex flex-wrap items-center gap-2 rounded-m3-md border border-outline-variant bg-surface-container-low px-3 py-2"
            >
              <M3Icon name="folder" size={18} className="text-on-surface-variant" />
              <span className="min-w-0 flex-1 truncate text-body-md text-on-surface">
                {item.file_name}
              </span>
              <M3Chip
                variant={
                  item.scan_status === "Clean"
                    ? "success"
                    : item.scan_status === "PendingScan"
                      ? "warning"
                      : "error"
                }
              >
                {item.scan_status}
              </M3Chip>
              {item.scan_status === "PendingScan" && (
                <M3Button type="button" variant="tonal" onClick={() => void refreshScan(item.id)}>
                  Check Scan
                </M3Button>
              )}
              {item.scan_status === "Clean" && (
                <M3Button type="button" variant="text" icon="download" onClick={() => void download(item.id)}>
                  Download
                </M3Button>
              )}
            </li>
          ))}
        </ul>
      )}
      {error && <p role="alert" className="text-body-md text-error">{error}</p>}
    </div>
  );
}

export default AttachmentUploader;

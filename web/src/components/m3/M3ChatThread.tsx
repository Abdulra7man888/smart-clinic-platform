"use client";

import React, { useState } from "react";
import { M3Icon } from "./M3Icon";
import { cx, focusRing } from "./utils";

export interface M3ChatMessage {
  id: string;
  sender: string;
  body: string;
  time: string;
  outgoing?: boolean;
}

export interface M3ChatThreadProps {
  messages: M3ChatMessage[];
  onSend: (text: string) => void;
  placeholder?: string;
  sendLabel?: string;
  quickReplies?: string[];
  disabled?: boolean;
  className?: string;
}

function getInitials(name: string): string {
  return (
    name
      .replace(/^Dr\.?\s+/i, "")
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0]?.toUpperCase() ?? "")
      .join("") || "U"
  );
}

/**
 * Modern Material 3 clinical chat thread & pill composer.
 * Adapts cleanly across Mobile (412px), Tablet (900px), and Desktop (1440px):
 * - Distinct incoming & outgoing bubbles with clear sender/time hierarchy
 * - Optional one-tap quick reply chips
 * - Pill-shaped auto-layout composer with inline circular Send button (Enter to send)
 */
export function M3ChatThread({
  messages,
  onSend,
  placeholder = "Write a message…",
  sendLabel = "Send message",
  quickReplies,
  disabled = false,
  className,
}: M3ChatThreadProps) {
  const [draft, setDraft] = useState("");

  const submit = () => {
    if (disabled) return;
    const trimmed = draft.trim();
    if (!trimmed) return;
    onSend(trimmed);
    setDraft("");
  };

  return (
    <div className={cx("flex min-w-0 flex-col gap-3", className)}>
      <div
        aria-live="polite"
        className="flex max-h-[360px] flex-col gap-3 overflow-y-auto pe-1"
      >
        {messages.map((msg) => {
          const out = Boolean(msg.outgoing);
          return (
            <div
              key={msg.id}
              className={cx(
                "flex items-end gap-2",
                out ? "justify-end" : "justify-start",
              )}
            >
              {!out && (
                <span
                  aria-hidden="true"
                  className="grid size-8 shrink-0 place-items-center rounded-m3-full bg-secondary-container text-label-sm text-on-secondary-container"
                >
                  {getInitials(msg.sender)}
                </span>
              )}
              <div
                className={cx(
                  "max-w-[85%] rounded-[20px] px-3.5 py-2.5 @min-[640px]:max-w-[75%]",
                  out
                    ? "rounded-ee-[6px] bg-primary-container text-on-primary-container"
                    : "rounded-es-[6px] border border-outline-variant bg-surface-container-low text-on-surface",
                )}
              >
                <div className="mb-1 flex items-center justify-between gap-3">
                  <span className="text-label-sm font-semibold opacity-90">
                    {msg.sender}
                  </span>
                  <span className="text-[11px] opacity-70">{msg.time}</span>
                </div>
                <p className="whitespace-pre-wrap break-words text-body-md">
                  {msg.body}
                </p>
              </div>
            </div>
          );
        })}
      </div>

      {!disabled && quickReplies && quickReplies.length > 0 && (
        <div className="flex flex-wrap gap-1.5 pt-1">
          {quickReplies.map((reply) => (
            <button
              key={reply}
              type="button"
              onClick={() => onSend(reply)}
              className={cx(
                "rounded-m3-full border border-outline-variant bg-surface-container-low px-3 py-1.5 text-label-md text-on-surface-variant transition-colors hover:bg-surface-container-high hover:text-on-surface",
                focusRing,
              )}
            >
              {reply}
            </button>
          ))}
        </div>
      )}

      <form
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
        className="flex items-end gap-2 rounded-[26px] border border-outline-variant bg-surface-container-low p-1.5 ps-4 transition-colors focus-within:border-primary focus-within:ring-1 focus-within:ring-primary"
      >
        <textarea
          rows={1}
          value={draft}
          disabled={disabled}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              submit();
            }
          }}
          placeholder={placeholder}
          aria-label={placeholder}
          className="max-h-28 min-h-10 min-w-0 flex-1 resize-none bg-transparent py-2.5 text-body-md text-on-surface outline-none placeholder:text-on-surface-variant/75 disabled:opacity-60"
        />
        <button
          type="submit"
          disabled={disabled || !draft.trim()}
          aria-label={sendLabel}
          title={sendLabel}
          className={cx(
            "grid size-10 shrink-0 place-items-center rounded-m3-full bg-primary text-on-primary transition-opacity hover:opacity-95 disabled:bg-surface-container-highest disabled:text-on-surface-variant/50",
            focusRing,
          )}
        >
          <M3Icon name="send" size={18} />
        </button>
      </form>
    </div>
  );
}

"use client";
import { useEffect, useState } from "react";

/** Names and labels are short: longer text would only be cut off on the canvas. */
export const TEXT_MAX = 80;

/** A text input that commits trimmed text on blur or Enter (one history step per edit). */
export function TextField({
  id,
  label,
  value,
  placeholder,
  disabled,
  variant = "field",
  onCommit,
}: {
  id?: string;
  label: string;
  value: string;
  placeholder?: string;
  disabled?: boolean;
  /** "title": the inspector header's editable name (16/600, border on hover only). */
  variant?: "field" | "title";
  onCommit: (v: string) => void;
}) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  const commit = () => {
    const next = text.trim();
    setText(next);
    if (next !== value) onCommit(next);
  };
  return (
    <input
      id={id}
      type="text"
      aria-label={label}
      value={text}
      placeholder={placeholder}
      maxLength={TEXT_MAX}
      // A long title ends in an ellipsis; the full text is its tooltip (QA).
      title={variant === "title" && value ? value : undefined}
      disabled={disabled}
      onChange={(e) => setText(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
        if (e.key === "Escape") setText(value);
      }}
      className={
        variant === "title"
          ? "h-7 w-full min-w-0 rounded-xs border border-transparent bg-transparent px-1 text-heading text-ellipsis placeholder:text-text hover:border-border focus:border-border-strong disabled:cursor-not-allowed"
          : "h-8 w-full min-w-0 rounded-sm border border-border-strong bg-surface px-2 text-body placeholder:text-text-3 disabled:cursor-not-allowed disabled:opacity-50"
      }
    />
  );
}

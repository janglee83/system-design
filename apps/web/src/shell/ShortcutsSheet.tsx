"use client";
import { useTranslations } from "next-intl";
import { useEffect, useState } from "react";
import { create } from "zustand";
import { formatCombo, isMacPlatform, matches, SHORTCUTS } from "@/lab/shortcuts";
import { Dialog } from "@/ui/Dialog";

/** Whether the shortcut sheet is open: `?`, Help → Phím tắt, or ⌘K → Xem phím tắt. */
export const useShortcutsSheet = create<{ open: boolean; setOpen(open: boolean): void }>()((set) => ({
  open: false,
  setOpen: (open) => set({ open }),
}));

const GROUPS = ["run", "edit", "view", "general"] as const;

/** Typing in a field must not open the sheet. */
function typing(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return !!el && (el.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName));
}

/** The shortcut sheet: every shortcut from the one table (shortcuts.ts), by group. */
export function ShortcutsSheet() {
  const t = useTranslations("shortcutSheet");
  const open = useShortcutsSheet((s) => s.open);
  const setOpen = useShortcutsSheet((s) => s.setOpen);
  const [mac, setMac] = useState(false);
  useEffect(() => setMac(isMacPlatform()), []);

  // Shift+/ ("?") anywhere in the shell, except while typing.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.isComposing || typing(e.target) || !matches(e, "Shift+/", isMacPlatform())) return;
      e.preventDefault();
      useShortcutsSheet.getState().setOpen(true);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <Dialog open={open} onOpenChange={setOpen} title={t("title")} description={t("description")} wide>
      <div className="grid max-h-[60vh] gap-x-8 gap-y-4 overflow-y-auto sm:grid-cols-2">
        {GROUPS.map((g) => (
          <table key={g} className="w-full text-body">
            <caption className="section-label pb-1 text-left">{t(`group.${g}`)}</caption>
            <tbody>
              {SHORTCUTS.filter((s) => s.group === g).map((s) => (
                <tr key={s.id} className="border-t border-border">
                  <th scope="row" className="py-1.5 pr-3 text-left font-normal">
                    {t(`action.${s.id}`)}
                  </th>
                  <td className="py-1.5 text-right whitespace-nowrap">
                    {s.keys.map((k) => (
                      <kbd key={k} className="num ml-1 rounded-sm border border-border bg-surface-2 px-1.5 text-caption">
                        {formatCombo(k, mac)}
                      </kbd>
                    ))}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        ))}
      </div>
    </Dialog>
  );
}

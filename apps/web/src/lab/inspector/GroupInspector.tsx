"use client";
import { Group, Ungroup } from "lucide-react";
import { useTranslations } from "next-intl";
import { Button } from "@/ui/Button";
import { renameGroup, ungroup } from "../model/ops";
import { useDesign, useDesignApi } from "../store/LabStores";
import { TextField } from "./TextField";

/** A selected group frame: its name, how many components it holds, and Ungroup (QA). */
export function GroupInspector({ groupId }: { groupId: string }) {
  const t = useTranslations("group");
  const api = useDesignApi();
  const group = useDesign((s) => s.design.groups.find((g) => g.id === groupId));
  const members = useDesign((s) => s.design.nodes.filter((n) => n.groupId === groupId).length);
  if (!group) return null;
  return (
    <div data-testid="group-inspector" className="flex min-h-full flex-col">
      <header className="grid grid-cols-[44px_minmax(0,1fr)] items-center gap-3 border-b border-border px-4 py-3.5">
        <span className="grid size-11 place-items-center rounded-md bg-surface-2 text-text-2">
          <Group size={20} aria-hidden />
        </span>
        <div className="min-w-0">
          <h2 className="sr-only">{t("heading")}</h2>
          <TextField label={t("label")} value={group.label} placeholder={t("untitled")} variant="title" onCommit={(v) => api.getState().apply((d) => renameGroup(d, groupId, v))} />
          <p className="truncate px-1 text-caption text-text-3">{t("members", { count: members })}</p>
        </div>
      </header>
      <div className="px-4 py-3.5">
        <Button
          variant="secondary"
          onClick={() => {
            api.getState().apply((d) => ungroup(d, groupId));
            api.getState().clearSelection();
          }}
        >
          <Ungroup size={14} aria-hidden />
          {t("ungroup")}
        </Button>
      </div>
    </div>
  );
}

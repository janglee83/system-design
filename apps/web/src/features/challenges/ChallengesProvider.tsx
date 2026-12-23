"use client";
import { createContext, useContext, useMemo } from "react";
import type { AttemptService, LeaderboardClient, ProgressStore } from "@/contracts";
import type { ChallengeAttemptStore } from "./types";

/** "assume-met" until the level review exists in the shared progress (INT-C-4 flips it). */
export type ReviewPolicy = "assume-met" | "snapshot";

export interface ChallengesDeps {
  store: ChallengeAttemptStore;
  progress: ProgressStore;
  /** Account attempts (sub-project 6); null on this branch. */
  attempts: AttemptService | null;
  /** Leaderboard (sub-project 6); null on this branch, so no submit UI renders. */
  leaderboard: LeaderboardClient | null;
  reviewPolicy: ReviewPolicy;
}

const Ctx = createContext<ChallengesDeps | null>(null);

export function ChallengesProvider({
  store,
  progress,
  attempts = null,
  leaderboard = null,
  reviewPolicy = "assume-met",
  children,
}: Partial<ChallengesDeps> & Pick<ChallengesDeps, "store" | "progress"> & { children: React.ReactNode }) {
  const value = useMemo(() => ({ store, progress, attempts, leaderboard, reviewPolicy }), [store, progress, attempts, leaderboard, reviewPolicy]);
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useChallenges(): ChallengesDeps {
  const v = useContext(Ctx);
  if (!v) throw new Error("useChallenges() used outside ChallengesProvider");
  return v;
}

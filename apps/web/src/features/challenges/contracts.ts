// What other sub-projects may import from the challenges module (cross-contracts spec §3, §5, §6).
// Shared types are re-exported from @/contracts; nothing here redefines them.
export type {
  AttemptGrade,
  AttemptService,
  AttemptSubmission,
  ChallengeRecord,
  ChallengeRules,
  LeaderboardClient,
  ModeRecord,
  Stars,
} from "@/contracts";
export type { Attempt, ChallengeAttemptStore, PublicChallenge } from "./types";

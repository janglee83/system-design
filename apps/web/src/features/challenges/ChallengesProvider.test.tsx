// @vitest-environment jsdom
import { renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { ProgressStore } from "@/contracts";
import { ChallengesProvider, useChallenges } from "./ChallengesProvider";
import type { ChallengeAttemptStore } from "./types";

const store = { kind: "fake-store" } as unknown as ChallengeAttemptStore;
const progress = { backend: "memory" } as unknown as ProgressStore;

describe("ChallengesProvider", () => {
  it("hands out the injected store and progress, with no account services on this branch", () => {
    const { result } = renderHook(() => useChallenges(), {
      wrapper: ({ children }) => (
        <ChallengesProvider store={store} progress={progress}>
          {children}
        </ChallengesProvider>
      ),
    });
    expect(result.current.store).toBe(store);
    expect(result.current.progress).toBe(progress);
    expect(result.current.attempts).toBeNull();
    expect(result.current.leaderboard).toBeNull();
    expect(result.current.reviewPolicy).toBe("assume-met");
  });

  it("throws a clear error outside the provider", () => {
    expect(() => renderHook(() => useChallenges())).toThrow(/ChallengesProvider/);
  });
});

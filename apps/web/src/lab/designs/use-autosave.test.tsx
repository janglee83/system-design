// @vitest-environment jsdom
import { act, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { emptyDesign } from "../model/design";
import type { DesignStore } from "../store/design-store";
import { LabStoresProvider, useDesignApi, useDocApi } from "../store/LabStores";
import type { createDocStore } from "../store/doc-store";
import { AUTOSAVE_MS, useAutosave } from "./use-autosave";

const setKv = vi.fn<(key: string, value: unknown) => Promise<void>>(() => Promise.resolve());
vi.mock("./db", () => ({ setKv: (k: string, v: unknown) => setKv(k, v), getKv: () => Promise.resolve(undefined) }));

let api!: DesignStore;
let doc!: ReturnType<typeof createDocStore>;
function Auto() {
  api = useDesignApi();
  doc = useDocApi();
  useAutosave();
  return null;
}

afterEach(() => {
  vi.useRealTimers();
  setKv.mockClear();
});

describe("useAutosave", () => {
  it("writes the draft 1 s after the last change, once for quick changes, and marks the doc dirty", () => {
    vi.useFakeTimers();
    render(
      <LabStoresProvider initial={emptyDesign()}>
        <Auto />
      </LabStoresProvider>,
    );
    act(() => {
      api.getState().apply((d) => ({ ...d, seed: 2 }));
    });
    expect(doc.getState().dirty).toBe(true);
    act(() => {
      vi.advanceTimersByTime(500);
    });
    act(() => {
      api.getState().apply((d) => ({ ...d, seed: 3 }));
    });
    act(() => {
      vi.advanceTimersByTime(AUTOSAVE_MS - 1);
    });
    expect(setKv).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(setKv).toHaveBeenCalledOnce();
    expect(setKv.mock.calls[0]![0]).toBe("draft");
    expect((setKv.mock.calls[0]![1] as { design: { seed: number } }).design.seed).toBe(3);
  });

  it("writes a pending draft at once when the Lab unmounts (a language switch or navigation)", () => {
    vi.useFakeTimers();
    const view = render(
      <LabStoresProvider initial={emptyDesign()}>
        <Auto />
      </LabStoresProvider>,
    );
    act(() => {
      api.getState().apply((d) => ({ ...d, seed: 3 }));
    });
    expect(setKv).not.toHaveBeenCalled();
    view.unmount();
    expect(setKv).toHaveBeenCalledTimes(1);
    expect(setKv.mock.calls[0]![0]).toBe("draft");
  });

  it("writes the draft at once before a language switch, and only once", () => {
    vi.useFakeTimers();
    render(
      <LabStoresProvider initial={emptyDesign()}>
        <Auto />
      </LabStoresProvider>,
    );
    act(() => {
      api.getState().apply((d) => ({ ...d, seed: 4 }));
    });
    act(() => {
      window.dispatchEvent(new Event("sd:before-locale-change"));
    });
    expect(setKv).toHaveBeenCalledTimes(1);
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(setKv).toHaveBeenCalledTimes(1);
  });

  it("writes a pending draft at once when the page is hidden or left (QA: an edit just before a reload was lost)", () => {
    vi.useFakeTimers();
    render(
      <LabStoresProvider initial={emptyDesign()}>
        <Auto />
      </LabStoresProvider>,
    );
    act(() => {
      api.getState().apply((d) => ({ ...d, seed: 7 }));
    });
    act(() => {
      window.dispatchEvent(new Event("pagehide"));
    });
    expect(setKv).toHaveBeenCalledOnce();
    expect((setKv.mock.calls[0]![1] as { design: { seed: number } }).design.seed).toBe(7);

    act(() => {
      api.getState().apply((d) => ({ ...d, seed: 8 }));
    });
    const hidden = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    act(() => {
      document.dispatchEvent(new Event("visibilitychange"));
    });
    hidden.mockRestore();
    expect(setKv).toHaveBeenCalledTimes(2);
    expect((setKv.mock.calls[1]![1] as { design: { seed: number } }).design.seed).toBe(8);
    // Nothing pending: the timer does not write again.
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(setKv).toHaveBeenCalledTimes(2);
  });
});


// @vitest-environment jsdom
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { NextIntlClientProvider } from "next-intl";
import { describe, expect, it, vi } from "vitest";
import en from "../../messages/en.json";
import { NumberField } from "./NumberField";
import { useToasts } from "./toast-store";

const wrap = (ui: React.ReactNode) => render(<NextIntlClientProvider locale="en" messages={en}>{ui}</NextIntlClientProvider>);

describe("NumberField", () => {
  it("clamps and rounds when committed", async () => {
    const onChange = vi.fn();
    wrap(<NumberField label="vCPUs" value={2} onChange={onChange} min={1} max={16} integer />);
    const input = screen.getByRole("spinbutton", { name: "vCPUs" });
    await userEvent.clear(input);
    await userEvent.type(input, "40{Enter}");
    expect(onChange).toHaveBeenLastCalledWith(16);
    await userEvent.clear(input);
    await userEvent.type(input, "2.6");
    await userEvent.tab();
    expect(onChange).toHaveBeenLastCalledWith(3);
  });

  it("steps with buttons and arrow keys", async () => {
    const onChange = vi.fn();
    wrap(<NumberField label="Memory" value={4} onChange={onChange} min={1} max={64} step={0.5} />);
    await userEvent.click(screen.getByRole("button", { name: "Increase Memory" }));
    expect(onChange).toHaveBeenLastCalledWith(4.5);
    screen.getByRole("spinbutton", { name: "Memory" }).focus();
    await userEvent.keyboard("{ArrowDown}");
    expect(onChange).toHaveBeenLastCalledWith(3.5);
  });

  it("commits undefined for an empty optional field and ignores junk", async () => {
    const onChange = vi.fn();
    wrap(<NumberField label="Service time" value={undefined} onChange={onChange} allowEmpty min={0} />);
    const input = screen.getByRole("spinbutton", { name: "Service time" });
    await userEvent.type(input, "abc{Enter}");
    expect(onChange).not.toHaveBeenCalled();
    expect(input).toHaveValue("");
    await userEvent.type(input, "7{Enter}");
    expect(onChange).toHaveBeenLastCalledWith(7);
    await userEvent.clear(input);
    await userEvent.tab();
    expect(onChange).toHaveBeenLastCalledWith(undefined);
  });

  it("rejects thousands separators instead of misreading 1,000 as 1, but takes a decimal comma", async () => {
    const onChange = vi.fn();
    wrap(<NumberField label="Rate" value={5} onChange={onChange} min={0} />);
    const input = screen.getByRole("spinbutton", { name: "Rate" });
    await userEvent.clear(input);
    await userEvent.type(input, "1,000{Enter}");
    expect(onChange).not.toHaveBeenCalled();
    expect(input).toHaveValue("5");
    await userEvent.clear(input);
    await userEvent.type(input, "2,5{Enter}");
    expect(onChange).toHaveBeenLastCalledWith(2.5);
  });

  it("reverts text that is not a valid number, and says so (QA)", async () => {
    const onChange = vi.fn();
    wrap(<NumberField label="vCPUs" value={2} onChange={onChange} min={1} max={16} integer />);
    const input = screen.getByRole("spinbutton", { name: "vCPUs" });
    for (const junk of ["abc", "-5"]) {
      await userEvent.clear(input);
      await userEvent.type(input, `${junk}{Enter}`);
      expect(input).toHaveValue("2");
      expect(screen.getByRole("status")).toHaveTextContent("Not a valid number; kept 2.");
    }
    expect(onChange).not.toHaveBeenCalled();
  });

  it("clamps an out-of-range value with a visible hint instead of silently (QA)", async () => {
    const onChange = vi.fn();
    wrap(<NumberField label="vCPUs" value={2} onChange={onChange} min={1} max={16} integer />);
    const input = screen.getByRole("spinbutton", { name: "vCPUs" });
    await userEvent.clear(input);
    await userEvent.type(input, "40{Enter}");
    expect(onChange).toHaveBeenLastCalledWith(16);
    expect(screen.getByRole("status")).toHaveTextContent("Set to 16, the largest allowed.");
    await userEvent.clear(input);
    await userEvent.type(input, "0{Enter}");
    expect(onChange).toHaveBeenLastCalledWith(1);
    expect(screen.getByRole("status")).toHaveTextContent("Set to 1, the smallest allowed.");
    await userEvent.clear(input);
    await userEvent.type(input, "5{Enter}");
    expect(screen.queryByRole("status")).toBeNull(); // a valid value clears the hint
  });

  it("commits typed text when the field goes away unblurred, and shows the clamp as a toast (QA)", async () => {
    const onChange = vi.fn();
    const view = wrap(<NumberField label="Requests per second" value={1000} onChange={onChange} min={0} max={1_000_000} />);
    const input = screen.getByRole("spinbutton", { name: "Requests per second" });
    await userEvent.clear(input);
    await userEvent.type(input, "999999999"); // no Enter, no blur: a node click does not blur
    view.unmount();
    expect(onChange).toHaveBeenLastCalledWith(1_000_000);
    expect(useToasts.getState().toasts.map((t) => t.message)).toContain("Requests per second: Set to 1000000, the largest allowed.");
  });
});


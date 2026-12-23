// @vitest-environment jsdom
import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Blocks, InlineText } from "./Prose";

describe("Prose", () => {
  it("renders strong and code, and keeps markup as literal text", () => {
    const { container } = render(
      <Blocks blocks={[{ type: "p", children: [{ type: "text", value: "<script>x</script> " }, { type: "strong", value: "b" }, { type: "code", value: "c" }] }, { type: "ul", items: [[{ type: "text", value: "one" }]] }]} />,
    );
    expect(container.querySelector("strong")?.textContent).toBe("b");
    expect(container.querySelector("code")?.textContent).toBe("c");
    expect(container.querySelector("script")).toBeNull();
    expect(container.textContent).toContain("<script>x</script>");
    expect(container.querySelectorAll("li")).toHaveLength(1);
  });

  it("renders inline runs on their own", () => {
    const { container } = render(<InlineText runs={[{ type: "text", value: "a" }, { type: "strong", value: "b" }]} />);
    expect(container.textContent).toBe("ab");
    expect(container.querySelector("strong")?.textContent).toBe("b");
  });
});

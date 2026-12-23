// @vitest-environment jsdom
import { render } from "@testing-library/react";
import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { blockedHost, hostLabelHash, parseMarkdown, renderMarkdown } from "./markdown";

// jsdom gives import.meta.url an http scheme, so the repo root comes from __dirname here.
const repoRoot = path.resolve(__dirname, "../../../../..");
const LABELS = { newTab: "(opens in a new tab)" };
const html = (md: string) => render(<>{renderMarkdown(parseMarkdown(md), LABELS)}</>).container.innerHTML;

describe("markdown rendering (R2, contracts §4)", () => {
  it("renders GFM tables, emphasis, lists and inline code", () => {
    const out = html("| A | B |\n|---|---|\n| **x** | `y` |\n\n- one\n- *two*\n\n~~gone~~");
    expect(out).toContain("<table");
    expect(out).toContain('<th scope="col">A</th>');
    expect(out).toContain("<strong>x</strong>");
    expect(out).toContain("<code>y</code>");
    expect(out).toContain("<em>two</em>");
    expect(out).toContain("<del>gone</del>");
  });

  it("wraps tables so they scroll instead of overflowing", () => {
    expect(html("| A |\n|---|\n| 1 |")).toMatch(/^<div class="[^"]*overflow-x-auto[^"]*"><table/);
  });

  it("drops raw HTML, scripts, handlers, images, forms and unsafe links", () => {
    const out = html(fs.readFileSync(path.join(__dirname, "__fixtures__/hostile.md"), "utf8")).toLowerCase();
    for (const bad of ["<script", "onerror", "onclick", "javascript:", "vbscript:", "data:", "<img", "<iframe", "<style", "style=", " id=", "class=\"y\"", "<svg", "<form", "<input", "<details", "<h1"]) {
      expect(out, bad).not.toContain(bad);
    }
    // Escaped text stays visible as text.
    expect(out).toContain("&lt;script&gt;still text");
    expect(out).toContain("<code>&lt;script&gt;</code>");
  });

  it("only keeps elements from the allow-list", () => {
    const out = html(fs.readFileSync(path.join(__dirname, "__fixtures__/hostile.md"), "utf8"));
    const tags = new Set([...out.matchAll(/<([a-z0-9]+)[\s>]/g)].map((m) => m[1]));
    const allowed = new Set(["p", "strong", "em", "code", "pre", "ul", "ol", "li", "a", "table", "thead", "tbody", "tr", "th", "td", "blockquote", "h3", "h4", "br", "hr", "del", "div", "span"]);
    expect([...tags].filter((t) => !allowed.has(t!))).toEqual([]);
  });

  it("marks external links and gives them a screen-reader hint", () => {
    const out = html("[MDN](https://developer.mozilla.org/)");
    expect(out).toContain('rel="noopener noreferrer nofollow"');
    expect(out).toContain('target="_blank"');
    expect(out).toContain('<span class="sr-only"> (opens in a new tab)</span>');
  });

  it("keeps internal links in the same tab", () => {
    const out = html("[next](/learn/l0-percentiles)");
    expect(out).toContain('href="/learn/l0-percentiles"');
    expect(out).not.toContain("target=");
  });

  it("drops links to the reference product's domain, keeping the text", () => {
    const host = ["dashboard", ["sys", "craft"].join(""), "app"].join(".");
    expect(blockedHost(host)).toBe(true);
    expect(blockedHost("developer.mozilla.org")).toBe(false);
    const out = html(`[see](https://${host}/x)`);
    expect(out).not.toContain("href");
    expect(out).toContain("see");
  });

  it("stores the blocked label as the hash of the domain in content/sources/reference-product.md", () => {
    const text = fs.readFileSync(path.join(repoRoot, "content/sources/reference-product.md"), "utf8");
    const host = new URL(text.match(/https?:\/\/[^\s)>]+/)![0]).hostname;
    expect(blockedHost(host)).toBe(true);
    expect(hostLabelHash(host)).toMatch(/^[0-9a-f]{8}$/);
  });

  it("shifts headings inside a section down to h3/h4", () => {
    const out = html("### Sub\n\n#### Deeper\n\n# Top");
    expect(out).toContain("<h3>Sub</h3>");
    expect(out).toContain("<h4>Deeper</h4>");
    expect(out).toContain("<h3>Top</h3>");
  });

  it("renders inline content without a wrapping paragraph", () => {
    const md = parseMarkdown("Some **bold** text");
    const out = render(<>{renderMarkdown(md, LABELS, { inline: true })}</>).container.innerHTML;
    expect(out).toBe("Some <strong>bold</strong> text");
  });

  // A size bomb must finish (the 30 s test timeout) and stay text. No wall-clock bound: the full
  // suite runs ~100 files in parallel, so a timing assertion here would only measure the machine.
  it("survives a 1 MB line and deep nesting", () => {
    expect(html("a".repeat(1_000_000))).toHaveLength(1_000_007);
    expect(html("> ".repeat(300) + "x")).toContain("x");
    expect(html("- ".repeat(200) + "x")).toContain("x");
  });
});

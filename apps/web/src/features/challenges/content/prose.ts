import type { ChallengeSectionRole, ContentLang, HeadingTable } from "@/contracts";
import type { Block, Inline } from "../types";

/** The challenge headings (content spec §5), shaped as the shared heading table's challenge role. */
export const CHALLENGE_HEADINGS = {
  vi: { scenario: "Bối cảnh", outcome: "Mục tiêu", hints: "Gợi ý" },
  en: { scenario: "Scenario", outcome: "Outcome", hints: "Hints" },
} as const satisfies HeadingTable["challenge"];

export interface ChallengeProse {
  id: string;
  title: string;
  scenario: Block[];
  outcome: Block[];
  hints: { id: string; text: Inline[] }[];
}

/** `**bold**` and `` `code` `` inside one line of text; everything else stays literal text. */
export function parseInline(text: string): Inline[] {
  const out: Inline[] = [];
  const re = /\*\*([^*]+)\*\*|`([^`]+)`/g;
  let last = 0;
  for (let m = re.exec(text); m; m = re.exec(text)) {
    if (m.index > last) out.push({ type: "text", value: text.slice(last, m.index) });
    out.push(m[1] !== undefined ? { type: "strong", value: m[1] } : { type: "code", value: m[2]! });
    last = m.index + m[0].length;
  }
  if (last < text.length) out.push({ type: "text", value: text.slice(last) });
  return out;
}

/** Paragraphs and `- ` lists; a list item continues on indented lines. */
function parseBlocks(lines: string[]): Block[] {
  const blocks: Block[] = [];
  let para: string[] = [];
  let items: string[] | null = null;
  const flushPara = () => {
    if (para.length) blocks.push({ type: "p", children: parseInline(para.join(" ")) });
    para = [];
  };
  const flushList = () => {
    if (items?.length) blocks.push({ type: "ul", items: items.map(parseInline) });
    items = null;
  };
  for (const raw of lines) {
    const line = raw.trimEnd();
    if (line.trim() === "") {
      flushPara();
      flushList();
    } else if (/^\s*- /.test(line) && !/^\s{2,}- /.test(line)) {
      flushPara();
      items ??= [];
      items.push(line.replace(/^\s*- /, "").trim());
    } else if (items && /^\s+\S/.test(line)) {
      items[items.length - 1] += ` ${line.trim()}`;
    } else {
      flushList();
      para.push(line.trim());
    }
  }
  flushPara();
  flushList();
  return blocks;
}

function frontMatter(md: string): { meta: Record<string, string>; body: string } {
  const m = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?/.exec(md);
  if (!m) return { meta: {}, body: md };
  const meta: Record<string, string> = {};
  for (const line of m[1]!.split(/\r?\n/)) {
    const i = line.indexOf(":");
    if (i > 0) meta[line.slice(0, i).trim()] = line.slice(i + 1).trim();
  }
  return { meta, body: md.slice(m[0].length) };
}

/** Parses a challenge prose file (front matter, Scenario, Outcome, keyed Hints) into data. */
export function parseChallengeProse(md: string, lang: ContentLang): ChallengeProse {
  const { meta, body } = frontMatter(md);
  const roleOf = new Map<string, ChallengeSectionRole>(
    (Object.entries(CHALLENGE_HEADINGS[lang]) as [ChallengeSectionRole, string][]).map(([role, heading]) => [heading, role]),
  );
  const sections = new Map<ChallengeSectionRole, string[]>();
  let current: string[] | null = null;
  for (const line of body.split(/\r?\n/)) {
    const h = /^##\s+(.+?)\s*$/.exec(line);
    if (h) {
      const role = roleOf.get(h[1]!);
      current = role ? [] : null;
      if (role) sections.set(role, current!);
      continue;
    }
    current?.push(line);
  }
  const hints: ChallengeProse["hints"] = [];
  for (const b of parseBlocks(sections.get("hints") ?? [])) {
    if (b.type !== "ul") continue;
    for (const item of b.items) {
      const [first, ...rest] = item;
      if (first?.type !== "strong" || !/^h\d+$/.test(first.value)) continue;
      const head = rest[0];
      const text = head?.type === "text" ? [{ ...head, value: head.value.replace(/^\s*:\s*/, "") }, ...rest.slice(1)] : rest;
      hints.push({ id: first.value, text: text.filter((r) => r.value !== "") });
    }
  }
  return {
    id: meta.id ?? "",
    title: meta.title ?? "",
    scenario: parseBlocks(sections.get("scenario") ?? []),
    outcome: parseBlocks(sections.get("outcome") ?? []),
    hints,
  };
}

import type { List, ListItem, Paragraph, PhrasingContent, RootContent } from "mdast";
import type { Status } from "@sd/content";
import type { ContentLang, HeadingTable, ProseDocKind, ProseText, SectionRole, StoredKey } from "@/contracts";
import { fold } from "@/lab/model/fold";
import { mdText, parseMarkdown } from "./markdown";

/**
 * The one heading table (cross-contracts §4, content spec §5, lessons spec §7.3). Sub-project 7's
 * lint mirrors these strings; INT-C-6 compares them.
 */
export const HEADINGS: HeadingTable = {
  lesson: {
    vi: { outcome: "Mục tiêu", picture: "Hình dung trước", terms: "Thuật ngữ", misconceptions: "Hiểu lầm thường gặp", experiment: "Thí nghiệm", questions: "Câu hỏi", feedback: "Phản hồi", takeaways: "Điều cần nhớ" },
    en: { outcome: "Outcome", picture: "Picture it first", terms: "Terms", misconceptions: "Common misconceptions", experiment: "Experiment", questions: "Questions", feedback: "Feedback", takeaways: "Takeaways" },
  },
  challenge: {
    vi: { scenario: "Bối cảnh", outcome: "Mục tiêu", hints: "Gợi ý" },
    en: { scenario: "Scenario", outcome: "Outcome", hints: "Hints" },
  },
  concept: {
    vi: { "how-it-works": "Cách hoạt động", "key-points": "Ý chính", tradeoffs: "Đánh đổi" },
    en: { "how-it-works": "How it works", "key-points": "Key points", tradeoffs: "Trade-offs" },
  },
};

export interface Section {
  heading: string;
  /** Unique within the file; ascii, from the heading. */
  slug: string;
  role: SectionRole;
  nodes: RootContent[];
}

export interface Keyed {
  key: StoredKey;
  section: SectionRole;
  /** The item's content after "**KEY**: " (the first paragraph trimmed, then the item's other blocks). */
  nodes: RootContent[];
}

export interface Prose {
  id: string;
  title: string;
  kind: ProseDocKind;
  lang: ContentLang;
  sections: Section[];
  keyed: ReadonlyMap<StoredKey, Keyed>;
  /** Keys that appeared twice in the file (the first one wins). */
  duplicates: string[];
}

/** R5: the keys a `- **KEY**: …` item may carry. */
const KEY = /^(M\d+|q\d+(\.[a-z])?|[A-F]|h\d+)$/;
/** Sections whose bold list items are glossary entries, not keyed items. */
const UNKEYED: ReadonlySet<SectionRole> = new Set(["outcome", "picture", "terms", "takeaways", "scenario"]);

/** R3: `---`, `key: value` lines, `---`. Only `id` and `title` are read; other keys are ignored. */
function frontMatter(md: string): { meta: Record<string, string>; body: string } | null {
  const m = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?/.exec(md);
  if (!m) return null;
  const meta: Record<string, string> = Object.create(null) as Record<string, string>;
  for (const line of m[1]!.split(/\r?\n/)) {
    const kv = /^([A-Za-z][\w-]*):\s*(.*)$/.exec(line);
    if (!kv) continue;
    let value = kv[2]!.trim();
    if (value.startsWith('"') && value.endsWith('"') && value.length >= 2) value = value.slice(1, -1).replace(/\\"/g, '"').replace(/\\\\/g, "\\");
    meta[kv[1]!] = value;
  }
  return { meta, body: md.slice(m[0].length) };
}

function roleOf(heading: string, kind: ProseDocKind, lang: ContentLang): SectionRole {
  const table = HEADINGS[kind][lang] as Record<string, string>;
  for (const [role, text] of Object.entries(table)) if (text === heading) return role as SectionRole;
  return "free";
}

function slugify(text: string): string {
  return (
    fold(text)
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 60) || "section"
  );
}

/** A keyed list item: its key and its content without the "**KEY**: " prefix, or null. */
function keyedItem(item: ListItem): { key: string; nodes: RootContent[] } | null {
  const [first, ...rest] = item.children;
  if (!first || first.type !== "paragraph") return null;
  const [strong, after, ...tail] = first.children;
  if (!strong || strong.type !== "strong" || strong.children.length !== 1 || strong.children[0]!.type !== "text") return null;
  const key = strong.children[0].value.trim();
  if (!KEY.test(key)) return null;
  if (!after || after.type !== "text" || !after.value.startsWith(":")) return null;
  const lead = after.value.slice(1).replace(/^\s+/, "");
  const children: PhrasingContent[] = lead ? [{ type: "text", value: lead }, ...tail] : tail;
  const para: Paragraph = { type: "paragraph", children };
  return { key, nodes: [para, ...(rest as RootContent[])] };
}

/** Parses one prose file (content spec §5). Null when the front matter or its id/title is missing. */
export function parseProse(md: string, lang: ContentLang, kind: ProseDocKind = "lesson"): Prose | null {
  const fm = frontMatter(md);
  if (!fm || !fm.meta.id || !fm.meta.title) return null;
  const root = parseMarkdown(fm.body);
  const sections: Section[] = [];
  const slugs = new Map<string, number>();
  let current: Section | null = null;
  for (const node of root.children) {
    if (node.type === "heading" && node.depth === 2) {
      const heading = mdText([node]).trim();
      const base = slugify(heading);
      const n = (slugs.get(base) ?? 0) + 1;
      slugs.set(base, n);
      current = { heading, slug: n === 1 ? base : `${base}-${n}`, role: roleOf(heading, kind, lang), nodes: [] };
      sections.push(current);
    } else if (current) {
      current.nodes.push(node);
    }
    // Anything before the first `##` (a `#` title line) is not part of a section.
  }
  const keyed = new Map<StoredKey, Keyed>();
  const duplicates: string[] = [];
  for (const s of sections) {
    if (UNKEYED.has(s.role)) continue;
    for (const node of s.nodes) {
      if (node.type !== "list") continue;
      for (const item of (node as List).children) {
        const k = keyedItem(item);
        if (!k) continue;
        const stored = (s.role === "feedback" ? `feedback:${k.key}` : k.key) as StoredKey;
        if (keyed.has(stored)) duplicates.push(stored);
        else keyed.set(stored, { key: stored, section: s.role, nodes: k.nodes });
      }
    }
  }
  return { id: fm.meta.id, title: fm.meta.title, kind, lang, sections, keyed, duplicates };
}

/** Plain text without URLs (contracts §4: no markup, no URLs except in sources). */
function plain(nodes: readonly RootContent[]): string {
  return mdText(nodes as RootContent[])
    .replace(/https?:\/\/\S+/g, "")
    .replace(/[ \t]{2,}/g, " ")
    .trim();
}

const isHint = (key: string) => /^(feedback:)?h\d+$/.test(key);

/**
 * The plain-text projection other modules read (cross-contracts §4): the tutor, search and AI
 * feedback. Hint keys beyond `allowHints` are removed from both the keyed map and the hints section.
 */
export function proseText(prose: Prose, meta: { status: Status | null; allowHints?: readonly string[] }): ProseText {
  const allowed = new Set(meta.allowHints ?? []);
  const hintAllowed = (key: string) => allowed.has(key.replace(/^feedback:/, ""));
  const sections = prose.sections.map((s) => {
    const nodes =
      s.role === "hints"
        ? s.nodes.map((n) => (n.type === "list" ? { ...n, children: n.children.filter((item) => { const k = keyedItem(item); return !k || !isHint(k.key) || hintAllowed(k.key); }) } : n))
        : s.nodes;
    return { role: s.role, heading: s.heading, text: plain(nodes) };
  });
  const keyed: ProseText["keyed"] = {};
  for (const [key, item] of prose.keyed) {
    if (isHint(key) && !hintAllowed(key)) continue;
    keyed[key] = plain(item.nodes);
  }
  return { id: prose.id, kind: prose.kind, lang: prose.lang, title: prose.title, status: meta.status, sections, keyed };
}

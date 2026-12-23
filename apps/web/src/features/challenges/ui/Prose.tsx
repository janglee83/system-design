import { Fragment } from "react";
import type { Block, Inline } from "../types";

/** Inline runs as React elements; text is never parsed as HTML. */
export function InlineText({ runs }: { runs: readonly Inline[] }) {
  return (
    <>
      {runs.map((r, i) =>
        r.type === "strong" ? (
          <strong key={i} className="font-semibold">
            {r.value}
          </strong>
        ) : r.type === "code" ? (
          <code key={i} className="rounded-sm bg-surface-2 px-1 font-mono text-[0.92em]">
            {r.value}
          </code>
        ) : (
          <Fragment key={i}>{r.value}</Fragment>
        ),
      )}
    </>
  );
}

/** Paragraphs and lists from the challenge prose parser. */
export function Blocks({ blocks, className }: { blocks: readonly Block[]; className?: string }) {
  return (
    <div className={className}>
      {blocks.map((b, i) =>
        b.type === "p" ? (
          <p key={i} className="mt-2 first:mt-0">
            <InlineText runs={b.children} />
          </p>
        ) : (
          <ul key={i} className="mt-2 list-disc pl-5 first:mt-0">
            {b.items.map((it, j) => (
              <li key={j} className="mt-1">
                <InlineText runs={it} />
              </li>
            ))}
          </ul>
        ),
      )}
    </div>
  );
}

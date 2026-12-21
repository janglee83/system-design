import fs from "node:fs";
import { sim } from "@sd/sim/node";
import { describe, expect, it } from "vitest";
import { parseDesignFile } from "../lab/model/design-file";
import { toEngineGraph } from "../lab/model/sim-input";

const read = (f: string) => fs.readFileSync(new URL(`../../e2e/fixtures/${f}`, import.meta.url), "utf8");

describe("e2e fixtures (Task 36)", () => {
  for (const [file, nodes, edges] of [
    ["five-node.sdlab.json", 5, 5],
    ["thirty-nodes.sdlab.json", 30, 42],
  ] as const) {
    it(`${file} is a valid design the engine accepts`, () => {
      const r = parseDesignFile(read(file));
      if (!r.ok) throw new Error(JSON.stringify(r.issues));
      expect(r.design.nodes).toHaveLength(nodes);
      expect(r.design.edges).toHaveLength(edges);
      const blocking = sim.validateGraph(toEngineGraph(r.design)).filter((i) => i.blocking);
      expect(blocking).toEqual([]);
    });
  }
});

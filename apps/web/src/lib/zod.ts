import { z } from "zod";

// No JIT: zod otherwise probes `new Function("")`, which our CSP reports as a violation on every
// page even though the throw is caught (QA). Set here, before any schema is built; every module
// imports zod through this file (eslint no-restricted-imports).
z.config({ jitless: true });

export { z };

import { defineConfig } from "cf/config";
import * as entrypoint from "./worker.ts" with { type: "cf-worker" };

export default defineConfig({
  accountId: "d745cb0d2cf9fcbb017bf12c433dc401",
  worker: {
    name: "rave-web",
    compatibilityDate: "2026-12-01",
    entrypoint,
    assets: {
      notFoundHandling: "single-page-application",
    },
  },
});

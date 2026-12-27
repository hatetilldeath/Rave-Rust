export default {
  name: "rave-web",
  main: "./worker.ts",
  compatibilityDate: "2026-12-01",
  assets: {
    directory: "./public",
    binding: "ASSETS",
    notFoundHandling: "single-page-application",
  },
};

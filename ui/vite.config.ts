import {defineConfig} from "vite";
import {svelte} from "@sveltejs/vite-plugin-svelte";

const api = `http://127.0.0.1:${process.env.DND_TUNES_PORT ?? 7878}`;

export default defineConfig({
  plugins: [svelte()],
  build: {
    // build.rs points this into Cargo's OUT_DIR; the three files are compiled into the binary.
    outDir: process.env.UI_OUT_DIR || "dist",
    emptyOutDir: true,
    modulePreload: false,
    cssCodeSplit: false,
    rollupOptions: {output: {entryFileNames: "app.js", assetFileNames: "app[extname]"}},
  },
  server: {
    // `npm run dev` gives hot reload against a running `dnd-tunes serve`.
    proxy: {
      "/api": {
        target: api,
        changeOrigin: true,
        configure: proxy => proxy.on("proxyReq", (out, req) => {
          // Only the dev page itself may pose as the app; other origins are passed through and refused.
          if (req.headers.origin === `http://${req.headers.host}`) out.setHeader("origin", api);
        }),
      },
    },
  },
});

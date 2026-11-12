import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  esbuild: {
    legalComments: "none",
  },
  build: {
    target: "es2022",
    modulePreload: false,
    outDir: "dist",
    emptyOutDir: true,
    sourcemap: true
  },
  server: {
    port: 1420,
    strictPort: true
  }
});

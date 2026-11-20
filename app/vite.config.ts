import { defineConfig } from "vite";

// Tauri attend un port fixe en développement.
export default defineConfig({
  root: "ui",
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2022",
    sourcemap: false,
    chunkSizeWarningLimit: 1200,
  },
  test: {
    root: ".",
    include: ["ui/tests/**/*.test.ts"],
  },
} as any);

import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, fs: { allow: ["../.."] } },
  build: { target: ["chrome110", "safari16"], outDir: "dist" },
  test: { environment: "jsdom", globals: true },
});

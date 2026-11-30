import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri expects a fixed port and no screen clearing.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, fs: { allow: [".."] } },
  // No inlined data: URLs (the app's CSP allows images from the app itself only).
  build: { target: "es2022", outDir: "dist", assetsInlineLimit: 0 },
});

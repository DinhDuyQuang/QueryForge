# ADR 0009: WebView CSP & Capability Hardening

## Status
Accepted (Phase 2 — `P2-T01`)

## Context
QueryForge is an offline-first desktop application. The WebView must never load remote scripts, styles, fonts, or iframes from the internet, and must not expose powerful host plugins (`http`, `shell`, `fs`) to frontend JavaScript.

## Decision
1. Enforce a strict Content Security Policy in `src-tauri/tauri.conf.json`:
   ```
   default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: asset: https://asset.localhost; font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; frame-src 'none'
   ```
   - `style-src 'unsafe-inline'` is explicitly permitted because CodeMirror 6 injects dynamic inline `<style>` tags for syntax highlighting and layout measurements.
   - `connect-src` is restricted strictly to Tauri IPC (`ipc: http://ipc.localhost`).
   - `font-src 'self'` ensures all bundled fonts are local; no CDN or Google Fonts requests are allowed.
   - `object-src 'none'` and `frame-src 'none'` block plugins and embedded frames.
2. Restrict `src-tauri/capabilities/default.json` to `core:default`, `dialog:allow-open`, and `dialog:allow-save`. All file I/O happens in Rust using user-selected paths.
3. Install frontend WebView hardening (`ui/src/lib/security/hardening.ts`) to block browser reload/print shortcuts (`F5`, `Ctrl/Cmd+R`, `Ctrl/Cmd+Shift+R`, `Ctrl/Cmd+P`), DevTools shortcuts in production (`F12`, `Ctrl/Cmd+Shift+I`), native browser context menus, and drag-drop navigation.

## Consequences
- Any attempt to load external network assets or open external frames from the WebView is blocked at the CSP level.
- All icons, themes, backgrounds, and fonts must be bundled locally inside the app.

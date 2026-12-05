/**
 * Build edition.
 *
 * `npm run dev` loads `.env.development` → `VITE_EDITION=dev`, which keeps the
 * codec / SHA-1 / region diagnostics visible while working on the tool.
 * `npm run build` (and `tauri build`) load `.env.production` → release, which
 * hides them so the shipped UI only shows what a player needs.
 */
export const IS_RELEASE = import.meta.env.VITE_EDITION !== "dev";
export const EDITION_LABEL = IS_RELEASE ? "正式版" : "开发版";

/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** "dev" keeps the technical diagnostics; anything else (release) hides them. */
  readonly VITE_EDITION?: string;
}

declare module "*.vue" {
  import type { DefineComponent } from "vue";
  const component: DefineComponent<{}, {}, any>;
  export default component;
}

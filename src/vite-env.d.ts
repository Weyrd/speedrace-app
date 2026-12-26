/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly WEB_BASE_URL: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}

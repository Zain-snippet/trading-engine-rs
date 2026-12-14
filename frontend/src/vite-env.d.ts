/// <reference types="vite/client" />

interface ImportMetaEnv {
  /**
   * Optional command bearer token for direct (non-proxied) API calls. In local
   * development the Vite dev proxy injects `ENGINE_API_TOKEN` instead, so this
   * is only needed when the UI talks to the server without that proxy.
   */
  readonly VITE_ENGINE_API_TOKEN?: string;
}

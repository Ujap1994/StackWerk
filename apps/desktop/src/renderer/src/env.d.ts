/// <reference types="vite/client" />
import type { StackWerkApi } from '@shared/api';

declare global {
  interface Window {
    readonly stackwerk: StackWerkApi;
  }
}

export {};

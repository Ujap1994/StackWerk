/** Shared test setup: DOM matchers and the parts of <dialog> jsdom lacks. */
import '@testing-library/jest-dom/vitest';

import { afterEach } from 'vitest';

if (typeof document !== 'undefined') {
  const { cleanup } = await import('@testing-library/react');
  afterEach(() => {
    cleanup();
  });
}

if (typeof HTMLDialogElement !== 'undefined' && !('showModal' in HTMLDialogElement.prototype)) {
  Object.defineProperties(HTMLDialogElement.prototype, {
    open: {
      configurable: true,
      get(this: HTMLDialogElement) {
        return this.hasAttribute('open');
      },
    },
    showModal: {
      configurable: true,
      value(this: HTMLDialogElement) {
        this.setAttribute('open', '');
      },
    },
    close: {
      configurable: true,
      value(this: HTMLDialogElement) {
        this.removeAttribute('open');
        this.dispatchEvent(new Event('close'));
      },
    },
  });
}

/** jsdom has no ResizeObserver: report a fixed size once observed. */
class FakeResizeObserver {
  constructor(
    private readonly callback: (
      entries: { contentRect: { width: number; height: number } }[],
    ) => void,
  ) {}

  observe(): void {
    this.callback([{ contentRect: { width: 800, height: 600 } }]);
  }

  disconnect(): void {
    // Nothing to release.
  }

  unobserve(): void {
    // Nothing to release.
  }
}

Object.assign(globalThis, { ResizeObserver: FakeResizeObserver });

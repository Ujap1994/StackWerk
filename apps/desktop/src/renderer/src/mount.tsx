import { StrictMode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { I18nextProvider } from 'react-i18next';

import type { StackWerkApi } from '@shared/api';

import { App } from './App';
import { EngineClient } from './engine-client';
import { createI18n } from './i18n';

/** Renders the app into `element`. */
export function mount(element: HTMLElement | null, api: StackWerkApi, target: Window): Root {
  if (element === null) {
    throw new Error('the page has no #root element');
  }
  const client = new EngineClient(target);
  const root = createRoot(element);
  root.render(
    <StrictMode>
      <I18nextProvider i18n={createI18n()}>
        <App api={api} client={client} />
      </I18nextProvider>
    </StrictMode>,
  );
  return root;
}

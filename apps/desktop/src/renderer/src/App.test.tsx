// @vitest-environment jsdom
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { LINKS } from '@shared/links';

import { fakeApi, fakeTarget, FakePort, status } from '../../../test/fake-renderer';
import { App } from './App';
import { EngineClient } from './engine-client';
import { createI18n } from './i18n';

function renderApp(
  options: Parameters<typeof fakeApi>[0] = {},
  prepare: (fake: ReturnType<typeof fakeApi>) => void = () => undefined,
) {
  const fake = fakeApi(options);
  prepare(fake);
  const window = fakeTarget();
  const client = new EngineClient(window.target);
  const view = render(
    <I18nextProvider i18n={createI18n()}>
      <App api={fake.api} client={client} />
    </I18nextProvider>,
  );
  const connect = async () => {
    await waitFor(() => {
      expect(fake.api.engine.requestPort).toHaveBeenCalled();
    });
    act(() => {
      window.deliverPort(new FakePort());
    });
    await waitFor(() => {
      expect(screen.getByTestId('engine-status')).toHaveAttribute('data-state', 'ready');
    });
  };
  return { ...fake, view, connect, user: userEvent.setup() };
}

describe('App', () => {
  it('shows a loading screen until the settings arrive', async () => {
    renderApp();
    expect(screen.getByTestId('loading')).toBeInTheDocument();
    expect(await screen.findByTestId('welcome')).toBeInTheDocument();
  });

  it('shows the engine round trip in the card and the status bar', async () => {
    const { connect, user } = renderApp();
    await screen.findByTestId('welcome');
    expect(screen.getByTestId('engine-ping')).toBeDisabled();
    expect(screen.getByText('The engine is not available.')).toBeInTheDocument();
    await connect();
    expect(screen.getByTestId('engine-version')).toHaveTextContent('0.1.0');
    expect(screen.getByText('Release')).toBeInTheDocument();
    expect(screen.getByText('linux · x86_64')).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getByTestId('engine-round-trip')).toHaveTextContent(/ms$/u);
    });
    await user.click(screen.getByTestId('engine-ping'));
    expect(screen.getByTestId('status-version')).toHaveTextContent('v0.1.0');
    expect(screen.getByTestId('status-language')).toHaveTextContent('English');
  });

  it('asks for the pre-release notice on first start and remembers it', async () => {
    const { api, user } = renderApp({ settings: { disclaimerAcknowledged: false } });
    const notice = await screen.findByTestId('disclaimer');
    // The dialog opens in an effect after it is rendered.
    await waitFor(() => {
      expect(notice).toHaveAttribute('open');
    });
    expect(within(notice).getByText(/has not reached version 1\.0\.0/u)).toBeInTheDocument();

    // It cannot be dismissed with Escape or a click on the backdrop.
    fireEvent(notice, new Event('cancel', { cancelable: true }));
    fireEvent.click(notice);
    expect(notice).toHaveAttribute('open');

    await user.click(screen.getByTestId('disclaimer-accept'));
    expect(api.settings.set).toHaveBeenCalledWith({ disclaimerAcknowledged: true });
    await waitFor(() => {
      expect(screen.getByTestId('disclaimer')).not.toHaveAttribute('open');
    });
  });

  it('shows the notice again from the Help menu, closable', async () => {
    const { api, menu, user } = renderApp();
    await screen.findByTestId('welcome');
    act(() => {
      menu('disclaimer');
    });
    expect(screen.getByTestId('disclaimer')).toHaveAttribute('open');
    fireEvent(screen.getByTestId('disclaimer'), new Event('cancel', { cancelable: true }));
    expect(screen.getByTestId('disclaimer')).not.toHaveAttribute('open');

    act(() => {
      menu('disclaimer');
    });
    await user.click(screen.getByTestId('disclaimer-accept'));
    expect(screen.getByTestId('disclaimer')).not.toHaveAttribute('open');
    expect(api.settings.set).not.toHaveBeenCalled();
  });

  it('opens About from the toolbar with versions, disclaimer and links', async () => {
    const { api, connect, user } = renderApp();
    await screen.findByTestId('welcome');
    await user.click(screen.getByTestId('open-about'));
    const about = screen.getByTestId('about');
    expect(about).toHaveAttribute('open');
    expect(within(about).getByTestId('about-engine')).toHaveTextContent('–');
    await connect();
    expect(within(about).getByTestId('about-version')).toHaveTextContent('Version 0.1.0');
    expect(within(about).getByTestId('about-engine')).toHaveTextContent('0.1.0 (x86_64)');
    expect(within(about).getByTestId('about-disclaimer')).toHaveTextContent(
      'Pre-release software.',
    );
    expect(within(about).getByText('linux · x64')).toBeInTheDocument();
    await user.click(within(about).getByText('Documentation'));
    await user.click(within(about).getByText('Source code'));
    expect(api.app.openExternal.mock.calls).toEqual([[LINKS.documentation], [LINKS.repository]]);

    // A click inside the dialog keeps it open; the backdrop closes it.
    await user.click(within(about).getByTestId('about-version'));
    expect(about).toHaveAttribute('open');
    fireEvent.click(about);
    expect(about).not.toHaveAttribute('open');

    act(() => {
      screen.getByTestId('open-about').click();
    });
    await user.click(screen.getByTestId('about-close'));
    expect(screen.getByTestId('about')).not.toHaveAttribute('open');
  });

  it('opens About from the menu before the app info arrives', async () => {
    const { menu } = renderApp({}, (fake) => {
      fake.api.app.info.mockReturnValue(new Promise(() => undefined));
    });
    await screen.findByTestId('welcome');
    act(() => {
      menu('about');
    });
    expect(screen.getByTestId('about')).toHaveAttribute('open');
    expect(screen.getByTestId('about-version')).toHaveTextContent('Version');
    expect(screen.getByTestId('status-version')).toHaveTextContent('');
  });

  it('switches the language without a restart', async () => {
    const { api, user, settingsChanged } = renderApp({ system: 'de' });
    await screen.findByTestId('welcome');
    await user.click(screen.getByTestId('open-settings'));
    const settings = screen.getByTestId('settings');
    expect(within(settings).getByText('System default (Deutsch)')).toBeInTheDocument();
    expect(screen.getByTestId('language-en')).toBeChecked();

    await user.click(screen.getByTestId('language-de'));
    expect(api.settings.set).toHaveBeenCalledWith({ language: 'de' });
    expect(await screen.findByText('Willkommen bei StackWerk')).toBeInTheDocument();
    expect(document.documentElement.lang).toBe('de');
    expect(screen.getByTestId('status-language')).toHaveTextContent('Deutsch');
    expect(screen.getByTestId('app')).toHaveAttribute('data-language', 'de');

    act(() => {
      settingsChanged({ language: 'en' });
    });
    expect(await screen.findByText('Welcome to StackWerk')).toBeInTheDocument();
    await user.click(screen.getByTestId('settings-close'));
    expect(screen.getByTestId('settings')).not.toHaveAttribute('open');
  });

  it('chooses the theme and the accent color', async () => {
    const { api, user } = renderApp();
    await screen.findByTestId('welcome');
    expect(document.documentElement.dataset['accent']).toBe('amber');
    await user.click(screen.getByTestId('open-settings'));
    expect(screen.getByTestId('theme-dark')).toBeChecked();
    await user.click(screen.getByTestId('theme-light'));
    expect(api.settings.set).toHaveBeenCalledWith({ theme: 'light' });
    await user.click(screen.getByLabelText('Violet'));
    expect(api.settings.set).toHaveBeenCalledWith({ accent: 'violet' });
    await waitFor(() => {
      expect(document.documentElement.dataset['accent']).toBe('violet');
    });
    expect(screen.getByTestId('accent-violet')).toBeChecked();
  });

  it('sets the memory budget and the scratch folder', async () => {
    const { api, user } = renderApp({ open: ['/scratch'] });
    await screen.findByTestId('welcome');
    await user.click(screen.getByTestId('open-settings'));
    // A quarter of the fake computer's 16 GB.
    expect(screen.getByText('Automatic (4 GB)')).toBeInTheDocument();
    expect(screen.queryByTestId('memory-gb')).toBeNull();
    await user.click(screen.getByTestId('memory-custom'));
    expect(api.settings.set).toHaveBeenLastCalledWith({ memoryGb: 4 });
    const input = await screen.findByTestId('memory-gb');
    fireEvent.change(input, { target: { value: '0' } });
    fireEvent.change(input, { target: { value: '999' } });
    expect(api.settings.set).toHaveBeenLastCalledWith({ memoryGb: 4 });
    fireEvent.change(input, { target: { value: '6' } });
    expect(api.settings.set).toHaveBeenLastCalledWith({ memoryGb: 6 });
    await user.click(screen.getByTestId('memory-auto'));
    expect(api.settings.set).toHaveBeenLastCalledWith({ memoryGb: null });

    expect(screen.getByTestId('scratch-folder')).toHaveTextContent('System temporary folder');
    expect(screen.getByTestId('scratch-reset')).toBeDisabled();
    await user.click(screen.getByTestId('scratch-choose'));
    expect(api.files.open).toHaveBeenCalledWith('folder');
    await waitFor(() => {
      expect(screen.getByTestId('scratch-folder')).toHaveTextContent('/scratch');
    });
    await user.click(screen.getByTestId('scratch-reset'));
    expect(api.settings.set).toHaveBeenLastCalledWith({ scratchFolder: null });
    // A cancelled folder dialog changes nothing.
    vi.mocked(api.files.open).mockResolvedValueOnce([]);
    const calls = vi.mocked(api.settings.set).mock.calls.length;
    await user.click(screen.getByTestId('scratch-choose'));
    await waitFor(() => {
      expect(api.files.open).toHaveBeenCalledTimes(2);
    });
    expect(api.settings.set).toHaveBeenCalledTimes(calls);
    // Keyboard shortcuts.
    fireEvent.click(screen.getByTestId('shortcut-loupe'));
    fireEvent.keyDown(screen.getByTestId('shortcut-loupe'), { key: 'g' });
    expect(api.settings.set).toHaveBeenLastCalledWith({ shortcuts: { loupe: 'G' } });
  });

  it('opens the roadmap from the welcome screen', async () => {
    const { api, user } = renderApp();
    await screen.findByTestId('welcome');
    await user.click(screen.getByText('See what is coming'));
    expect(api.app.openExternal).toHaveBeenCalledWith(LINKS.roadmap);
  });

  it('shows a failed engine', async () => {
    renderApp({ status: status('failed') });
    await waitFor(() => {
      expect(screen.getByTestId('engine-status')).toHaveAttribute('data-state', 'failed');
    });
    expect(screen.getAllByText('Engine failed')).toHaveLength(2);
  });

  it('stops listening when unmounted', async () => {
    const { view, listenerCount } = renderApp();
    await screen.findByTestId('welcome');
    view.unmount();
    expect(listenerCount()).toBe(0);
  });
});

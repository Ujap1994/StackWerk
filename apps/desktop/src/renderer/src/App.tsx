import { useEffect, useMemo, useState, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import type { AppInfo, MenuAction, SettingsSnapshot, StackWerkApi } from '@shared/api';
import { effectiveShortcuts } from '@shared/commands';
import { LINKS } from '@shared/links';

import { AboutDialog } from './components/AboutDialog';
import { DisclaimerNotice } from './components/DisclaimerNotice';
import { Header } from './components/Header';
import { SettingsDialog } from './components/SettingsDialog';
import { StatusBar } from './components/StatusBar';
import { TooltipLayer } from './components/TooltipLayer';
import { Welcome } from './components/Welcome';
import type { EngineClient } from './engine-client';
import { useEngine } from './use-engine';
import { Workspace } from './workspace/Workspace';

type DialogName = MenuAction | null;

export function App({ api, client }: { api: StackWerkApi; client: EngineClient }): ReactElement {
  const { i18n } = useTranslation();
  const [snapshot, setSnapshot] = useState<SettingsSnapshot | null>(null);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [dialog, setDialog] = useState<DialogName>(null);
  const engine = useEngine(api, client);

  useEffect(() => {
    void api.settings.get().then(setSnapshot);
    void api.app.info().then(setAppInfo);
    const stopSettings = api.settings.onChanged(setSnapshot);
    const stopMenu = api.app.onMenuAction(setDialog);
    return () => {
      stopSettings();
      stopMenu();
    };
  }, [api]);

  const language = snapshot?.language;
  useEffect(() => {
    if (language !== undefined) {
      void i18n.changeLanguage(language);
      document.documentElement.lang = language;
    }
  }, [i18n, language]);

  // The accent color applies to the whole document (the theme follows the
  // operating system's color scheme, which the main process sets).
  const changedShortcuts = snapshot?.settings.shortcuts;
  const shortcuts = useMemo(() => effectiveShortcuts(changedShortcuts ?? {}), [changedShortcuts]);

  const accent = snapshot?.settings.accent;
  useEffect(() => {
    if (accent !== undefined) {
      document.documentElement.dataset['accent'] = accent;
    }
  }, [accent]);

  if (snapshot === null) {
    return <div className="loading" data-testid="loading" />;
  }

  const firstStart = !snapshot.settings.disclaimerAcknowledged;
  // The pre-release notice comes first; nothing else opens before it is acknowledged.
  const active: DialogName = firstStart ? 'disclaimer' : dialog;
  const close = (): void => {
    setDialog(null);
  };

  return (
    <div className="app" data-testid="app" data-language={snapshot.language}>
      <Header
        onSettings={() => {
          setDialog('settings');
        }}
        onAbout={() => {
          setDialog('about');
        }}
      />
      <Workspace
        api={api}
        client={client}
        settings={snapshot.settings}
        onDialog={setDialog}
        welcome={(actions) => (
          <Welcome
            engine={engine}
            onRoadmap={() => {
              api.app.openExternal(LINKS.roadmap);
            }}
          >
            {actions}
          </Welcome>
        )}
      />
      <StatusBar state={engine.state} version={appInfo?.version ?? ''} />
      <TooltipLayer shortcuts={shortcuts} />
      <AboutDialog
        open={active === 'about'}
        appInfo={appInfo}
        engineInfo={engine.info}
        onOpenUrl={(url) => {
          api.app.openExternal(url);
        }}
        onClose={close}
      />
      <SettingsDialog
        open={active === 'settings'}
        snapshot={snapshot}
        memory={appInfo?.memory ?? 0}
        onChange={(patch) => {
          void api.settings.set(patch).then(setSnapshot);
        }}
        onChooseFolder={() => {
          void api.files.open('folder').then(async (paths) => {
            const [folder] = paths;
            if (folder !== undefined) {
              setSnapshot(await api.settings.set({ scratchFolder: folder }));
            }
          });
        }}
        onClose={close}
      />
      <DisclaimerNotice
        open={active === 'disclaimer'}
        firstStart={firstStart}
        onAccept={() => {
          close();
          if (firstStart) {
            void api.settings.set({ disclaimerAcknowledged: true }).then(setSnapshot);
          }
        }}
      />
    </div>
  );
}

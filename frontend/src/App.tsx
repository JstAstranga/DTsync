import React from 'react';
import { ThemeProvider } from './components/ThemeProvider';
import { I18nProvider } from './components/I18nProvider';
import { DtsyncProvider, useDtsync } from './hooks/useDtsyncIpc';
import { HeaderTelemetry } from './components/HeaderTelemetry';
import { DevicesSidebar } from './components/DevicesSidebar';
import { TeamComposer } from './components/TeamComposer';
import { SettingsPanel } from './components/SettingsPanel';
import { AlmanaxDrawer } from './components/AlmanaxDrawer';
import { FooterJournal } from './components/FooterJournal';
import { MiniHudBar } from './components/MiniHudBar';
import { Modals } from './components/Modals';

const AppShell: React.FC = () => {
  const { isMiniHudMode } = useDtsync();
  return (
    <div className="h-screen w-screen flex flex-col bg-[var(--bg-base)] text-[var(--text-primary)] overflow-hidden">
      <MiniHudBar />

      <div className={isMiniHudMode ? 'hidden' : 'flex-1 min-h-0 flex flex-col overflow-hidden'}>
        <HeaderTelemetry />

        <div className="workspace-responsive-row flex-1 min-h-0 flex overflow-hidden">
          <DevicesSidebar />
          <TeamComposer />
          <SettingsPanel />
        </div>

        <FooterJournal />
      </div>

      <AlmanaxDrawer />
      <Modals />
    </div>
  );
};

export const App: React.FC = () => {
  return (
    <ThemeProvider>
      <I18nProvider>
        <DtsyncProvider>
          <AppShell />
        </DtsyncProvider>
      </I18nProvider>
    </ThemeProvider>
  );
};

export default App;

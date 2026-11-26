import React from 'react';
import { ThemeProvider } from './components/ThemeProvider';
import { I18nProvider } from './components/I18nProvider';
import { DtsyncProvider } from './hooks/useDtsyncIpc';
import { HeaderTelemetry } from './components/HeaderTelemetry';
import { DevicesSidebar } from './components/DevicesSidebar';
import { TeamComposer } from './components/TeamComposer';
import { SettingsPanel } from './components/SettingsPanel';
import { AlmanaxDrawer } from './components/AlmanaxDrawer';
import { FooterJournal } from './components/FooterJournal';
import { Modals } from './components/Modals';

export const App: React.FC = () => {
  return (
    <ThemeProvider>
      <I18nProvider>
        <DtsyncProvider>
          <div className="h-screen w-screen flex flex-col bg-[var(--bg-base)] text-[var(--text-primary)] overflow-hidden">
            <HeaderTelemetry />

            <div className="workspace-responsive-row flex-1 min-h-0 flex overflow-hidden">
              <DevicesSidebar />
              <TeamComposer />
              <SettingsPanel />
            </div>

            <FooterJournal />
            <AlmanaxDrawer />
            <Modals />
          </div>
        </DtsyncProvider>
      </I18nProvider>
    </ThemeProvider>
  );
};

export default App;

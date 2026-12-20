import React from 'react';
import { BrowserRouter, Link, Route, Routes } from 'react-router-dom';
import { Layout } from './components/Layout';
import { TestModeProvider } from './lib/testMode';
import { ApiGeneratorStudio } from './pages/ApiGeneratorStudio';
import { AuthSecurityLab } from './pages/AuthSecurityLab';
import { DialogsAlertsLab } from './pages/DialogsAlertsLab';
import {
  FramesWindowsLab,
  InnerIframePage,
  NestedLevel2IframePage,
  PopupWindowPage,
} from './pages/FramesWindowsLab';
import { FormsInputsLab } from './pages/FormsInputsLab';
import { HomePage } from './pages/HomePage';
import { GraphqlQueueLab } from './pages/GraphqlQueueLab';
import { InteractionsMediaLab } from './pages/InteractionsMediaLab';
import { LoadChaosLab } from './pages/LoadChaosLab';
import { NavigationLab } from './pages/NavigationLab';
import { SelectionControlsLab } from './pages/SelectionControlsLab';
import { SoapWebhooksLab } from './pages/SoapWebhooksLab';
import { TablesFilesLab } from './pages/TablesFilesLab';

const NotFoundPage: React.FC = () => (
  <div className="p-10 text-center space-y-3">
    <h1 data-testid="not-found-heading" className="text-3xl font-bold text-rose-400">
      404 — Route Not Found
    </h1>
    <p className="text-sm text-slate-400">
      Expected 404 test route for broken-link assertions.
    </p>
    <Link
      to="/"
      data-testid="btn-404-back-home"
      className="inline-block px-4 py-2 rounded-lg bg-indigo-600 text-white text-xs font-medium"
    >
      Return to Dashboard
    </Link>
  </div>
);

export const App: React.FC = () => {
  return (
    <TestModeProvider>
      <BrowserRouter>
        <Routes>
          {/* Standalone frame & popup targets without sidebar chrome */}
          <Route path="/lab/frames/inner" element={<InnerIframePage />} />
          <Route path="/lab/frames/nested" element={<NestedLevel2IframePage />} />
          <Route path="/lab/frames/popup" element={<PopupWindowPage />} />

          {/* Main Dashboard Shell */}
          <Route element={<Layout />}>
            <Route path="/" element={<HomePage />} />
            <Route path="/lab/navigation" element={<NavigationLab />} />
            <Route path="/lab/forms" element={<FormsInputsLab />} />
            <Route path="/lab/controls" element={<SelectionControlsLab />} />
            <Route path="/lab/dialogs" element={<DialogsAlertsLab />} />
            <Route path="/lab/frames" element={<FramesWindowsLab />} />
            <Route path="/lab/auth" element={<AuthSecurityLab />} />
            <Route path="/lab/tables-files" element={<TablesFilesLab />} />
            <Route path="/lab/interactions" element={<InteractionsMediaLab />} />
            <Route path="/studio/api-generator" element={<ApiGeneratorStudio />} />
            <Route path="/studio/graphql-queue" element={<GraphqlQueueLab />} />
            <Route path="/studio/soap-webhooks" element={<SoapWebhooksLab />} />
            <Route path="/studio/load-chaos" element={<LoadChaosLab />} />
            <Route path="*" element={<NotFoundPage />} />
          </Route>
        </Routes>
      </BrowserRouter>
    </TestModeProvider>
  );
};

export default App;

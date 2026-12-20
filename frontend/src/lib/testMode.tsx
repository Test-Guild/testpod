import React, { createContext, useContext, useEffect, useMemo, useState } from 'react';

export interface ToastItem {
  id: string;
  title: string;
  description?: string;
  kind: 'info' | 'success' | 'warning' | 'error';
}

interface TestModeContextValue {
  namespace: string;
  setNamespace: (ns: string) => void;
  dynamicIds: boolean;
  setDynamicIds: (val: boolean) => void;
  elId: (stableId: string) => string;
  theme: 'dark' | 'light';
  toggleTheme: () => void;
  toasts: ToastItem[];
  pushToast: (title: string, kind?: ToastItem['kind'], description?: string) => void;
  dismissToast: (id: string) => void;
  jwtToken: string;
  setJwtToken: (t: string) => void;
  apiKey: string;
  setApiKey: (k: string) => void;
}

const TestModeContext = createContext<TestModeContextValue | null>(null);

export const TestModeProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [namespace, setNamespaceState] = useState<string>(() => {
    return localStorage.getItem('testpod_namespace') || 'default';
  });
  const [dynamicIds, setDynamicIds] = useState<boolean>(false);
  const [sessionSalt] = useState<string>(() => Math.random().toString(36).slice(2, 7));
  const [theme, setTheme] = useState<'dark' | 'light'>(() => {
    return (localStorage.getItem('testpod_theme') as 'dark' | 'light') || 'dark';
  });
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [jwtToken, setJwtTokenState] = useState<string>(() => localStorage.getItem('testpod_jwt') || '');
  const [apiKey, setApiKeyState] = useState<string>(
    () => localStorage.getItem('testpod_apikey') || 'tpk_demo_testpod_key_2026'
  );

  const setNamespace = (ns: string) => {
    const clean = ns.trim() || 'default';
    localStorage.setItem('testpod_namespace', clean);
    setNamespaceState(clean);
  };

  const setJwtToken = (t: string) => {
    if (t) localStorage.setItem('testpod_jwt', t);
    else localStorage.removeItem('testpod_jwt');
    setJwtTokenState(t);
  };

  const setApiKey = (k: string) => {
    if (k) localStorage.setItem('testpod_apikey', k);
    else localStorage.removeItem('testpod_apikey');
    setApiKeyState(k);
  };

  const toggleTheme = () => {
    setTheme((prev) => {
      const next = prev === 'dark' ? 'light' : 'dark';
      localStorage.setItem('testpod_theme', next);
      return next;
    });
  };

  useEffect(() => {
    document.documentElement.classList.toggle('light-theme', theme === 'light');
  }, [theme]);

  const pushToast = (
    title: string,
    kind: ToastItem['kind'] = 'info',
    description?: string
  ) => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
    setToasts((prev) => [...prev, { id, title, kind, description }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 5000);
  };

  const dismissToast = (id: string) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  };

  const value = useMemo<TestModeContextValue>(
    () => ({
      namespace,
      setNamespace,
      dynamicIds,
      setDynamicIds,
      elId: (stableId: string) => (dynamicIds ? `${stableId}-${sessionSalt}` : stableId),
      theme,
      toggleTheme,
      toasts,
      pushToast,
      dismissToast,
      jwtToken,
      setJwtToken,
      apiKey,
      setApiKey,
    }),
    [namespace, dynamicIds, sessionSalt, theme, toasts, jwtToken, apiKey]
  );

  return <TestModeContext.Provider value={value}>{children}</TestModeContext.Provider>;
};

export function useTestMode(): TestModeContextValue {
  const ctx = useContext(TestModeContext);
  if (!ctx) throw new Error('useTestMode must be used inside TestModeProvider');
  return ctx;
}

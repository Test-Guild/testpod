import React, { useEffect, useRef, useState } from 'react';
import { ChevronDown, X } from 'lucide-react';
import { useTestMode } from '../lib/testMode';

const CASCADING_DATA: Record<string, Record<string, string[]>> = {
  USA: {
    California: ['San Francisco', 'Los Angeles', 'San Diego'],
    Texas: ['Austin', 'Dallas', 'Houston'],
  },
  India: {
    Telangana: ['Hyderabad', 'Warangal'],
    Karnataka: ['Bengaluru', 'Mysuru'],
  },
  Germany: {
    Bavaria: ['Munich', 'Nuremberg'],
    Berlin: ['Berlin Mitte', 'Kreuzberg'],
  },
};

const FRAMEWORKS = ['Playwright', 'Selenium', 'Cypress', 'WebdriverIO', 'Puppeteer', 'k6', 'Locust'];

export const SelectionControlsLab: React.FC = () => {
  const { elId, theme } = useTestMode();

  // Radios
  const [tier, setTier] = useState<'free' | 'pro' | 'enterprise'>('pro');
  const [envRadio, setEnvRadio] = useState('staging');

  // Checkboxes + Tri-state tree
  const [perms, setPerms] = useState({ read: true, write: false, delete: false });
  const parentCheckRef = useRef<HTMLInputElement | null>(null);

  const allChecked = perms.read && perms.write && perms.delete;
  const someChecked = perms.read || perms.write || perms.delete;

  useEffect(() => {
    if (parentCheckRef.current) {
      parentCheckRef.current.indeterminate = someChecked && !allChecked;
    }
  }, [someChecked, allChecked]);

  // Switches
  const [darkModeSwitch, setDarkModeSwitch] = useState(true);
  const [autoRetrySwitch, setAutoRetrySwitch] = useState(false);

  // Native selects
  const [nativeSingle, setNativeSingle] = useState('rust');
  const [nativeMultiple, setNativeMultiple] = useState<string[]>(['json', 'xml']);

  // Cascading dropdowns
  const [country, setCountry] = useState('USA');
  const [stateName, setStateName] = useState('California');
  const [city, setCity] = useState('San Francisco');

  const states = Object.keys(CASCADING_DATA[country] || {});
  const cities = CASCADING_DATA[country]?.[stateName] || [];

  // Custom Searchable Combobox & Multi-select tags
  const [comboOpen, setComboOpen] = useState(false);
  const [comboFilter, setComboFilter] = useState('');
  const [selectedTools, setSelectedTools] = useState<string[]>(['Playwright', 'k6']);

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';
  const inputClass =
    theme === 'dark'
      ? 'bg-slate-950 border-slate-700 text-slate-100'
      : 'bg-white border-slate-300 text-slate-900';

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold">Radios, Checkboxes, Switches &amp; Dropdowns Lab</h1>
        <p className="text-sm text-slate-400 mt-1">
          Practice radio groups, tri-state indeterminate checkboxes, ARIA toggle switches, native &amp; multi-select dropdowns, cascading selects, and custom searchable comboboxes.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
        {/* Radio Buttons */}
        <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
          <h2 className="font-semibold text-base">Radio Button Groups</h2>
          <fieldset className="space-y-2">
            <legend className="text-xs font-medium text-slate-400 mb-1">Deployment Environment</legend>
            {['dev', 'staging', 'production'].map((env) => (
              <label key={env} className="flex items-center gap-2 text-sm cursor-pointer">
                <input
                  type="radio"
                  name="env-radio"
                  data-testid={`radio-env-${env}`}
                  value={env}
                  checked={envRadio === env}
                  onChange={() => setEnvRadio(env)}
                />
                <span className="capitalize">{env}</span>
              </label>
            ))}
          </fieldset>

          <fieldset className="space-y-2 pt-2 border-t border-slate-800">
            <legend className="text-xs font-medium text-slate-400 mb-1">Plan Card Radios</legend>
            <div className="grid grid-cols-3 gap-2">
              {(['free', 'pro', 'enterprise'] as const).map((p) => (
                <label
                  key={p}
                  data-testid={`radio-card-${p}`}
                  className={`border rounded-lg p-2.5 text-center text-xs cursor-pointer capitalize font-medium ${
                    tier === p ? 'border-indigo-500 bg-indigo-500/20 text-indigo-300' : 'border-slate-700'
                  }`}
                >
                  <input
                    type="radio"
                    name="plan-tier"
                    className="sr-only"
                    checked={tier === p}
                    onChange={() => setTier(p)}
                  />
                  {p}
                </label>
              ))}
            </div>
          </fieldset>
        </div>

        {/* Tri-state Checkboxes & ARIA Switches */}
        <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
          <h2 className="font-semibold text-base">Tri-State Checkboxes &amp; ARIA Switches</h2>
          <div className="space-y-2">
            <label className="flex items-center gap-2 text-sm font-semibold cursor-pointer">
              <input
                ref={parentCheckRef}
                type="checkbox"
                data-testid="checkbox-parent-all"
                checked={allChecked}
                onChange={(e) => {
                  const v = e.target.checked;
                  setPerms({ read: v, write: v, delete: v });
                }}
              />
              All API Permissions (Indeterminate when partial)
            </label>
            <div className="pl-6 space-y-1.5">
              {(['read', 'write', 'delete'] as const).map((k) => (
                <label key={k} className="flex items-center gap-2 text-sm cursor-pointer">
                  <input
                    type="checkbox"
                    data-testid={`checkbox-perm-${k}`}
                    checked={perms[k]}
                    onChange={(e) => setPerms((p) => ({ ...p, [k]: e.target.checked }))}
                  />
                  <span className="capitalize">{k} access</span>
                </label>
              ))}
            </div>
          </div>

          <div className="pt-3 border-t border-slate-800 space-y-2.5">
            <div className="flex items-center justify-between">
              <span className="text-sm">Strict TLS Verification</span>
              <button
                type="button"
                role="switch"
                aria-checked={darkModeSwitch}
                data-testid="switch-strict-tls"
                onClick={() => setDarkModeSwitch(!darkModeSwitch)}
                className={`w-11 h-6 rounded-full transition-colors p-0.5 ${
                  darkModeSwitch ? 'bg-emerald-600' : 'bg-slate-700'
                }`}
              >
                <span
                  className={`block w-5 h-5 rounded-full bg-white transition-transform ${
                    darkModeSwitch ? 'translate-x-5' : 'translate-x-0'
                  }`}
                />
              </button>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-sm">Auto-Retry on 503</span>
              <button
                type="button"
                role="switch"
                aria-checked={autoRetrySwitch}
                data-testid="switch-auto-retry"
                onClick={() => setAutoRetrySwitch(!autoRetrySwitch)}
                className={`w-11 h-6 rounded-full transition-colors p-0.5 ${
                  autoRetrySwitch ? 'bg-indigo-600' : 'bg-slate-700'
                }`}
              >
                <span
                  className={`block w-5 h-5 rounded-full bg-white transition-transform ${
                    autoRetrySwitch ? 'translate-x-5' : 'translate-x-0'
                  }`}
                />
              </button>
            </div>
          </div>
        </div>

        {/* Native Select & Multi-select */}
        <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
          <h2 className="font-semibold text-base">Native &lt;select&gt; &amp; Multi-Select</h2>
          <div>
            <label htmlFor={elId('native-select')} className="block text-xs font-medium mb-1">
              Preferred Backend Stack (with &lt;optgroup&gt;)
            </label>
            <select
              id={elId('native-select')}
              data-testid="select-native-single"
              value={nativeSingle}
              onChange={(e) => setNativeSingle(e.target.value)}
              className={`w-full px-3 py-2 rounded-lg border text-sm ${inputClass}`}
            >
              <optgroup label="Systems">
                <option value="rust">Rust (Axum)</option>
                <option value="go">Go (Fiber)</option>
              </optgroup>
              <optgroup label="Web">
                <option value="typescript">TypeScript (Node)</option>
                <option value="python">Python (FastAPI)</option>
              </optgroup>
            </select>
          </div>

          <div>
            <label htmlFor={elId('native-multiselect')} className="block text-xs font-medium mb-1">
              Accepted Payload Formats (&lt;select multiple&gt;)
            </label>
            <select
              id={elId('native-multiselect')}
              data-testid="select-native-multiple"
              multiple
              size={4}
              value={nativeMultiple}
              onChange={(e) =>
                setNativeMultiple(Array.from(e.target.selectedOptions).map((o) => o.value))
              }
              className={`w-full px-3 py-1.5 rounded-lg border text-sm ${inputClass}`}
            >
              <option value="json">application/json</option>
              <option value="xml">application/xml</option>
              <option value="text">text/plain</option>
              <option value="binary">application/octet-stream</option>
            </select>
          </div>
        </div>

        {/* Cascading Dropdowns & Custom Combobox */}
        <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
          <h2 className="font-semibold text-base">Cascading Dropdowns &amp; Custom Combobox</h2>
          <div className="grid grid-cols-3 gap-2">
            <div>
              <label htmlFor="cascade-country" className="block text-xs mb-1">Country</label>
              <select
                id="cascade-country"
                data-testid="cascade-country"
                value={country}
                onChange={(e) => {
                  const nextC = e.target.value;
                  const firstS = Object.keys(CASCADING_DATA[nextC])[0];
                  const firstCity = CASCADING_DATA[nextC][firstS][0];
                  setCountry(nextC);
                  setStateName(firstS);
                  setCity(firstCity);
                }}
                className={`w-full px-2 py-1.5 rounded-lg border text-xs ${inputClass}`}
              >
                {Object.keys(CASCADING_DATA).map((c) => (
                  <option key={c} value={c}>{c}</option>
                ))}
              </select>
            </div>
            <div>
              <label htmlFor="cascade-state" className="block text-xs mb-1">State</label>
              <select
                id="cascade-state"
                data-testid="cascade-state"
                value={stateName}
                onChange={(e) => {
                  const nextS = e.target.value;
                  setStateName(nextS);
                  setCity(CASCADING_DATA[country][nextS][0]);
                }}
                className={`w-full px-2 py-1.5 rounded-lg border text-xs ${inputClass}`}
              >
                {states.map((s) => (
                  <option key={s} value={s}>{s}</option>
                ))}
              </select>
            </div>
            <div>
              <label htmlFor="cascade-city" className="block text-xs mb-1">City</label>
              <select
                id="cascade-city"
                data-testid="cascade-city"
                value={city}
                onChange={(e) => setCity(e.target.value)}
                className={`w-full px-2 py-1.5 rounded-lg border text-xs ${inputClass}`}
              >
                {cities.map((ct) => (
                  <option key={ct} value={ct}>{ct}</option>
                ))}
              </select>
            </div>
          </div>

          {/* Custom Searchable Multi-Select Combobox */}
          <div className="relative pt-2 border-t border-slate-800">
            <span className="block text-xs font-medium mb-1">Custom Searchable Multi-Select</span>
            <button
              type="button"
              role="combobox"
              aria-expanded={comboOpen}
              data-testid="custom-combobox-trigger"
              onClick={() => setComboOpen(!comboOpen)}
              className={`w-full px-3 py-2 rounded-lg border text-xs flex items-center justify-between ${inputClass}`}
            >
              <span className="flex flex-wrap gap-1">
                {selectedTools.length === 0 ? 'Select frameworks...' : selectedTools.map((t) => (
                  <span
                    key={t}
                    className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-indigo-600/30 text-indigo-300"
                  >
                    {t}
                    <X
                      className="w-3 h-3 cursor-pointer"
                      onClick={(e) => {
                        e.stopPropagation();
                        setSelectedTools((prev) => prev.filter((x) => x !== t));
                      }}
                    />
                  </span>
                ))}
              </span>
              <ChevronDown className="w-4 h-4 shrink-0" />
            </button>

            {comboOpen && (
              <div className="mt-1 rounded-lg border border-slate-700 bg-slate-900 p-2 space-y-1.5 shadow-xl">
                <input
                  data-testid="custom-combobox-search"
                  value={comboFilter}
                  onChange={(e) => setComboFilter(e.target.value)}
                  placeholder="Filter tools..."
                  className={`w-full px-2.5 py-1 rounded border text-xs ${inputClass}`}
                />
                <div role="listbox" className="max-h-36 overflow-y-auto space-y-0.5">
                  {FRAMEWORKS.filter((f) =>
                    f.toLowerCase().includes(comboFilter.toLowerCase())
                  ).map((fw) => {
                    const active = selectedTools.includes(fw);
                    return (
                      <button
                        key={fw}
                        type="button"
                        role="option"
                        aria-selected={active}
                        data-testid={`combobox-option-${fw}`}
                        onClick={() =>
                          setSelectedTools((prev) =>
                            active ? prev.filter((x) => x !== fw) : [...prev, fw]
                          )
                        }
                        className={`w-full text-left px-2.5 py-1.5 rounded text-xs flex justify-between ${
                          active ? 'bg-indigo-600 text-white' : 'hover:bg-slate-800'
                        }`}
                      >
                        <span>{fw}</span>
                        {active && <span>Selected</span>}
                      </button>
                    );
                  })}
                </div>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Live Selection Summary */}
      <pre
        data-testid="controls-summary"
        className={`rounded-xl border p-4 text-xs font-mono ${cardClass}`}
      >
        {JSON.stringify(
          {
            envRadio,
            tier,
            perms,
            darkModeSwitch,
            autoRetrySwitch,
            nativeSingle,
            nativeMultiple,
            location: { country, stateName, city },
            selectedTools,
          },
          null,
          2
        )}
      </pre>
    </div>
  );
};

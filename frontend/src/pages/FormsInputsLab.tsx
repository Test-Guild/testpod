import React, { useEffect, useRef, useState } from 'react';
import { Eye, EyeOff, Search } from 'lucide-react';
import { useTestMode } from '../lib/testMode';

const SUGGESTIONS = [
  'Playwright',
  'Puppeteer',
  'Selenium WebDriver',
  'Cypress',
  'WebdriverIO',
  'k6 Load Testing',
  'Rust Axum',
  'PostgreSQL',
];

export const FormsInputsLab: React.FC = () => {
  const { elId, theme, pushToast } = useTestMode();
  const [textVal, setTextVal] = useState('');
  const [passwordVal, setPasswordVal] = useState('');
  const [showPass, setShowPass] = useState(false);
  const [emailVal, setEmailVal] = useState('');
  const [numberVal, setNumberVal] = useState('42');
  const [telVal, setTelVal] = useState('');
  const [urlVal, setUrlVal] = useState('');
  const [searchVal, setSearchVal] = useState('');
  const [debouncedQuery, setDebouncedQuery] = useState('');
  const [textareaVal, setTextareaVal] = useState('');
  const [otp, setOtp] = useState(['', '', '', '', '', '']);
  const [richText, setRichText] = useState('Edit this <b>rich text</b> contenteditable area.');
  const [submittedPayload, setSubmittedPayload] = useState<string | null>(null);
  const otpRefs = useRef<(HTMLInputElement | null)[]>([]);

  useEffect(() => {
    const t = setTimeout(() => setDebouncedQuery(searchVal), 250);
    return () => clearTimeout(t);
  }, [searchVal]);

  const filteredSuggestions = debouncedQuery.trim()
    ? SUGGESTIONS.filter((s) => s.toLowerCase().includes(debouncedQuery.toLowerCase()))
    : [];

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';
  const inputClass =
    theme === 'dark'
      ? 'bg-slate-950 border-slate-700 text-slate-100 placeholder-slate-500'
      : 'bg-white border-slate-300 text-slate-900 placeholder-slate-400';

  const handleOtpChange = (index: number, val: string) => {
    const digit = val.replace(/\D/g, '').slice(-1);
    const next = [...otp];
    next[index] = digit;
    setOtp(next);
    if (digit && index < 5) {
      otpRefs.current[index + 1]?.focus();
    }
  };

  const handleSubmit = (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const payload = {
      text: textVal,
      passwordLength: passwordVal.length,
      email: emailVal,
      number: Number(numberVal),
      tel: telVal,
      url: urlVal,
      search: searchVal,
      textarea: textareaVal,
      otp: otp.join(''),
      richText,
    };
    setSubmittedPayload(JSON.stringify(payload, null, 2));
    pushToast('Form submitted successfully', 'success');
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold">Forms &amp; Textboxes Lab</h1>
        <p className="text-sm text-slate-400 mt-1">
          Every HTML5 input type, validation constraint, password visibility toggle, debounced autocomplete, segmented OTP, and contenteditable editor.
        </p>
      </div>

      <form onSubmit={handleSubmit} className={`rounded-xl border p-6 space-y-5 ${cardClass}`}>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {/* Standard Textbox */}
          <div>
            <label htmlFor={elId('input-username')} className="block text-xs font-medium mb-1">
              Full Name (required, minlength=3, maxlength=40)
            </label>
            <input
              id={elId('input-username')}
              data-testid="input-fullname"
              type="text"
              required
              minLength={3}
              maxLength={40}
              value={textVal}
              onChange={(e) => setTextVal(e.target.value)}
              placeholder="Ada Lovelace"
              className={`w-full px-3 py-2 rounded-lg border text-sm ${inputClass}`}
            />
          </div>

          {/* Password with toggle */}
          <div>
            <label htmlFor={elId('input-password')} className="block text-xs font-medium mb-1">
              Password (with show/hide toggle)
            </label>
            <div className="relative">
              <input
                id={elId('input-password')}
                data-testid="input-password"
                type={showPass ? 'text' : 'password'}
                required
                minLength={6}
                value={passwordVal}
                onChange={(e) => setPasswordVal(e.target.value)}
                placeholder="Enter secret"
                className={`w-full px-3 py-2 pr-10 rounded-lg border text-sm ${inputClass}`}
              />
              <button
                type="button"
                data-testid="btn-toggle-password"
                aria-label={showPass ? 'Hide password' : 'Show password'}
                onClick={() => setShowPass(!showPass)}
                className="absolute right-2.5 top-2.5 text-slate-400 hover:text-slate-200"
              >
                {showPass ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
              </button>
            </div>
          </div>

          {/* Email */}
          <div>
            <label htmlFor={elId('input-email')} className="block text-xs font-medium mb-1">
              Email Address
            </label>
            <input
              id={elId('input-email')}
              data-testid="input-email"
              type="email"
              required
              value={emailVal}
              onChange={(e) => setEmailVal(e.target.value)}
              placeholder="qa@testpod.local"
              className={`w-full px-3 py-2 rounded-lg border text-sm ${inputClass}`}
            />
          </div>

          {/* Number */}
          <div>
            <label htmlFor={elId('input-number')} className="block text-xs font-medium mb-1">
              Quantity (min=1, max=500, step=1)
            </label>
            <input
              id={elId('input-number')}
              data-testid="input-number"
              type="number"
              min={1}
              max={500}
              step={1}
              value={numberVal}
              onChange={(e) => setNumberVal(e.target.value)}
              className={`w-full px-3 py-2 rounded-lg border text-sm ${inputClass}`}
            />
          </div>

          {/* Tel */}
          <div>
            <label htmlFor={elId('input-tel')} className="block text-xs font-medium mb-1">
              Phone (pattern: +?[0-9-]{'{7,15}'})
            </label>
            <input
              id={elId('input-tel')}
              data-testid="input-tel"
              type="tel"
              pattern="\+?[0-9\-]{7,15}"
              value={telVal}
              onChange={(e) => setTelVal(e.target.value)}
              placeholder="+1-555-0199"
              className={`w-full px-3 py-2 rounded-lg border text-sm ${inputClass}`}
            />
          </div>

          {/* URL */}
          <div>
            <label htmlFor={elId('input-url')} className="block text-xs font-medium mb-1">
              Webhook URL
            </label>
            <input
              id={elId('input-url')}
              data-testid="input-url"
              type="url"
              value={urlVal}
              onChange={(e) => setUrlVal(e.target.value)}
              placeholder="https://example.com/hook"
              className={`w-full px-3 py-2 rounded-lg border text-sm ${inputClass}`}
            />
          </div>

          {/* Readonly & Disabled */}
          <div>
            <label htmlFor={elId('input-readonly')} className="block text-xs font-medium mb-1">
              Readonly Field
            </label>
            <input
              id={elId('input-readonly')}
              data-testid="input-readonly"
              type="text"
              readOnly
              value="READONLY-TOKEN-8841"
              className={`w-full px-3 py-2 rounded-lg border text-sm opacity-80 ${inputClass}`}
            />
          </div>

          <div>
            <label htmlFor={elId('input-disabled')} className="block text-xs font-medium mb-1">
              Disabled Field
            </label>
            <input
              id={elId('input-disabled')}
              data-testid="input-disabled"
              type="text"
              disabled
              value="Cannot edit when disabled"
              className={`w-full px-3 py-2 rounded-lg border text-sm opacity-50 cursor-not-allowed ${inputClass}`}
            />
          </div>
        </div>

        {/* Debounced Search Autocomplete */}
        <div className="relative">
          <label htmlFor={elId('input-search')} className="block text-xs font-medium mb-1">
            Search Autocomplete (250ms debounce)
          </label>
          <div className="relative">
            <Search className="w-4 h-4 text-slate-400 absolute left-3 top-2.5" />
            <input
              id={elId('input-search')}
              data-testid="input-search-autocomplete"
              type="search"
              value={searchVal}
              onChange={(e) => setSearchVal(e.target.value)}
              placeholder="Type e.g. Play, Rust, k6..."
              className={`w-full pl-9 pr-3 py-2 rounded-lg border text-sm ${inputClass}`}
            />
          </div>
          {filteredSuggestions.length > 0 && (
            <ul
              role="listbox"
              data-testid="search-suggestions-list"
              className="mt-1 rounded-lg border border-slate-700 bg-slate-900 divide-y divide-slate-800 text-sm"
            >
              {filteredSuggestions.map((item) => (
                <li key={item}>
                  <button
                    type="button"
                    role="option"
                    aria-selected={searchVal === item}
                    onClick={() => setSearchVal(item)}
                    className="w-full text-left px-3 py-1.5 hover:bg-indigo-600/30"
                  >
                    {item}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>

        {/* Textarea with counter */}
        <div>
          <div className="flex justify-between text-xs mb-1">
            <label htmlFor={elId('input-textarea')} className="font-medium">
              Multi-line Notes (max 300 chars)
            </label>
            <span data-testid="textarea-counter" className="text-slate-400">
              {textareaVal.length} / 300
            </span>
          </div>
          <textarea
            id={elId('input-textarea')}
            data-testid="input-textarea"
            rows={3}
            maxLength={300}
            value={textareaVal}
            onChange={(e) => setTextareaVal(e.target.value)}
            placeholder="Write multiline text here..."
            className={`w-full px-3 py-2 rounded-lg border text-sm ${inputClass}`}
          />
        </div>

        {/* Segmented 6-digit OTP */}
        <div>
          <span className="block text-xs font-medium mb-1.5">6-Digit OTP Input (auto-advance)</span>
          <div className="flex gap-2">
            {otp.map((digit, i) => (
              <input
                key={i}
                ref={(el) => {
                  otpRefs.current[i] = el;
                }}
                aria-label={`OTP digit ${i + 1}`}
                data-testid={`otp-digit-${i}`}
                type="text"
                inputMode="numeric"
                maxLength={1}
                value={digit}
                onChange={(e) => handleOtpChange(i, e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Backspace' && !otp[i] && i > 0) {
                    otpRefs.current[i - 1]?.focus();
                  }
                }}
                className={`w-10 h-11 text-center font-mono text-lg rounded-lg border ${inputClass}`}
              />
            ))}
          </div>
        </div>

        {/* ContentEditable Rich Text */}
        <div>
          <span className="block text-xs font-medium mb-1">
            Rich Text (`contenteditable="true"`)
          </span>
          <div
            data-testid="rich-text-editor"
            contentEditable
            suppressContentEditableWarning
            onInput={(e) => setRichText(e.currentTarget.textContent || '')}
            className={`min-h-16 p-3 rounded-lg border text-sm focus:outline-none focus:ring-2 focus:ring-indigo-500 ${inputClass}`}
          >
            Edit this rich text contenteditable area.
          </div>
        </div>

        <div className="flex items-center gap-3 pt-2">
          <button
            type="submit"
            data-testid="btn-submit-forms"
            className="px-4 py-2 rounded-lg bg-indigo-600 text-white text-sm font-medium hover:bg-indigo-500"
          >
            Validate &amp; Submit Form
          </button>
          <button
            type="reset"
            data-testid="btn-reset-forms"
            onClick={() => {
              setTextVal('');
              setPasswordVal('');
              setEmailVal('');
              setNumberVal('42');
              setTelVal('');
              setUrlVal('');
              setSearchVal('');
              setTextareaVal('');
              setOtp(['', '', '', '', '', '']);
              setSubmittedPayload(null);
            }}
            className="px-4 py-2 rounded-lg border border-slate-700 text-sm"
          >
            Reset
          </button>
        </div>
      </form>

      {submittedPayload && (
        <pre
          data-testid="form-submit-output"
          className="rounded-xl border border-emerald-700/50 bg-emerald-950/30 p-4 text-xs font-mono overflow-x-auto"
        >
          {submittedPayload}
        </pre>
      )}
    </div>
  );
};

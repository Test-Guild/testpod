import React, { useCallback, useEffect, useState } from 'react';
import { Download, Plus, RefreshCw, Search, Trash2, Upload } from 'lucide-react';
import { apiRequest } from '../lib/api';
import { useTestMode } from '../lib/testMode';

interface TestItem {
  id: string;
  title: string;
  category: string;
  status: string;
  priority: number;
  amount: number;
  etag: string;
  created_at: string;
}

interface UploadedFile {
  id: string;
  filename: string;
  content_type: string;
  size_bytes: number;
  sha256: string;
  download_url: string;
}

export const TablesFilesLab: React.FC = () => {
  const { namespace, theme, pushToast } = useTestMode();

  // Table state
  const [items, setItems] = useState<TestItem[]>([]);
  const [page, setPage] = useState(1);
  const [totalPages, setTotalPages] = useState(1);
  const [search, setSearch] = useState('');
  const [statusFilter, setStatusFilter] = useState('');
  const [sortBy, setSortBy] = useState('created_at');
  const [sortDir, setSortDir] = useState<'asc' | 'desc'>('desc');
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [newTitle, setNewTitle] = useState('');
  const [newCategory, setNewCategory] = useState('e2e');
  const [newAmount, setNewAmount] = useState('99.5');

  // File Upload/Download state
  const [files, setFiles] = useState<UploadedFile[]>([]);
  const [dragging, setDragging] = useState(false);

  const loadItems = useCallback(async () => {
    const params = new URLSearchParams({
      page: String(page),
      limit: '8',
      sort_by: sortBy,
      sort_dir: sortDir,
    });
    if (search.trim()) params.set('search', search.trim());
    if (statusFilter) params.set('status', statusFilter);

    const res = await apiRequest<{ items: TestItem[]; total_pages: number }>(
      `/api/v1/items?${params.toString()}`,
      { namespace }
    );
    if (res.ok && res.data) {
      setItems(res.data.items);
      setTotalPages(res.data.total_pages);
    }
  }, [namespace, page, search, statusFilter, sortBy, sortDir]);

  const loadFiles = useCallback(async () => {
    const res = await apiRequest<UploadedFile[]>('/api/v1/files', { namespace });
    if (res.ok && res.data) setFiles(res.data);
  }, [namespace]);

  useEffect(() => {
    loadItems();
    loadFiles();
  }, [loadItems, loadFiles]);

  const createItem = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTitle.trim()) return;
    const res = await apiRequest('/api/v1/items', {
      method: 'POST',
      namespace,
      headers: {
        'Content-Type': 'application/json',
        'Idempotency-Key': `ui-${Date.now()}`,
      },
      body: JSON.stringify({
        title: newTitle,
        category: newCategory,
        status: 'active',
        priority: 2,
        amount: Number(newAmount) || 0,
      }),
    });
    if (res.ok) {
      setNewTitle('');
      pushToast('Item created in Postgres', 'success');
      loadItems();
    }
  };

  const toggleSort = (col: string) => {
    if (sortBy === col) setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
    else {
      setSortBy(col);
      setSortDir('asc');
    }
  };

  const updateStatus = async (item: TestItem, nextStatus: string) => {
    const res = await apiRequest(`/api/v1/items/${item.id}`, {
      method: 'PATCH',
      namespace,
      headers: {
        'Content-Type': 'application/json',
        'If-Match': item.etag,
      },
      body: JSON.stringify({ status: nextStatus }),
    });
    if (res.ok) {
      pushToast('Status updated (ETag verified)', 'success');
      loadItems();
    } else {
      pushToast('ETag conflict or update failed', 'error');
    }
  };

  const uploadFileList = async (fileList: FileList | null) => {
    if (!fileList || fileList.length === 0) return;
    const fd = new FormData();
    fd.append('source', 'testpod-dropzone');
    Array.from(fileList).forEach((f) => fd.append('files', f, f.name));
    const res = await apiRequest('/api/v1/payloads/multipart', {
      method: 'POST',
      namespace,
      body: fd,
    });
    if (res.ok) {
      pushToast(`Uploaded ${fileList.length} file(s) to Postgres`, 'success');
      loadFiles();
    } else {
      pushToast('File upload failed', 'error');
    }
  };

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';
  const inputClass =
    theme === 'dark'
      ? 'bg-slate-950 border-slate-700 text-slate-100'
      : 'bg-white border-slate-300 text-slate-900';

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold">Data Tables, File Uploads &amp; Downloads Lab</h1>
        <p className="text-sm text-slate-400 mt-1">
          Postgres-backed CRUD table (search, sort, paginate, inline edit, ETag, bulk delete) + multipart drag-and-drop &amp; binary file transfers.
        </p>
      </div>

      {/* Data Table Section */}
      <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 className="font-semibold text-base">Postgres Test Items Table</h2>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              data-testid="btn-seed-items"
              onClick={async () => {
                await apiRequest('/api/v1/items/seed', { method: 'POST', namespace });
                loadItems();
                pushToast('Seeded 8 sample items', 'success');
              }}
              className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs flex items-center gap-1"
            >
              <RefreshCw className="w-3.5 h-3.5" /> Seed Sample Rows
            </button>
            {selectedIds.length > 0 && (
              <button
                type="button"
                data-testid="btn-bulk-delete"
                onClick={async () => {
                  await apiRequest('/api/v1/items/bulk-delete', {
                    method: 'POST',
                    namespace,
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify({ ids: selectedIds }),
                  });
                  setSelectedIds([]);
                  loadItems();
                }}
                className="px-3 py-1.5 rounded-lg bg-rose-600 text-white text-xs flex items-center gap-1"
              >
                <Trash2 className="w-3.5 h-3.5" /> Delete Selected ({selectedIds.length})
              </button>
            )}
          </div>
        </div>

        {/* Create Item Form */}
        <form onSubmit={createItem} className="flex flex-wrap gap-2">
          <input
            data-testid="table-new-title"
            value={newTitle}
            onChange={(e) => setNewTitle(e.target.value)}
            placeholder="New test item title..."
            className={`flex-1 min-w-48 px-3 py-1.5 rounded-lg border text-xs ${inputClass}`}
          />
          <select
            data-testid="table-new-category"
            value={newCategory}
            onChange={(e) => setNewCategory(e.target.value)}
            className={`px-2.5 py-1.5 rounded-lg border text-xs ${inputClass}`}
          >
            <option value="e2e">e2e</option>
            <option value="performance">performance</option>
            <option value="security">security</option>
            <option value="api">api</option>
          </select>
          <input
            data-testid="table-new-amount"
            type="number"
            step="0.01"
            value={newAmount}
            onChange={(e) => setNewAmount(e.target.value)}
            className={`w-24 px-2.5 py-1.5 rounded-lg border text-xs ${inputClass}`}
          />
          <button
            type="submit"
            data-testid="btn-add-table-item"
            className="px-3 py-1.5 rounded-lg bg-indigo-600 text-white text-xs font-medium flex items-center gap-1"
          >
            <Plus className="w-3.5 h-3.5" /> Add Item
          </button>
        </form>

        {/* Search & Filter */}
        <div className="flex flex-wrap gap-2">
          <div className="relative flex-1 min-w-48">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-2.5" />
            <input
              data-testid="table-search-input"
              value={search}
              onChange={(e) => {
                setSearch(e.target.value);
                setPage(1);
              }}
              placeholder="Search title..."
              className={`w-full pl-8 pr-3 py-1.5 rounded-lg border text-xs ${inputClass}`}
            />
          </div>
          <select
            data-testid="table-status-filter"
            value={statusFilter}
            onChange={(e) => {
              setStatusFilter(e.target.value);
              setPage(1);
            }}
            className={`px-3 py-1.5 rounded-lg border text-xs ${inputClass}`}
          >
            <option value="">All Statuses</option>
            <option value="active">active</option>
            <option value="paused">paused</option>
            <option value="completed">completed</option>
          </select>
        </div>

        {/* Table */}
        <div className="overflow-x-auto">
          <table data-testid="items-data-table" className="w-full text-left text-xs">
            <thead className="border-b border-slate-800 text-slate-400">
              <tr>
                <th className="py-2 pr-2">
                  <input
                    type="checkbox"
                    aria-label="Select all rows"
                    checked={items.length > 0 && selectedIds.length === items.length}
                    onChange={(e) =>
                      setSelectedIds(e.target.checked ? items.map((i) => i.id) : [])
                    }
                  />
                </th>
                <th className="py-2 cursor-pointer" onClick={() => toggleSort('title')}>
                  Title {sortBy === 'title' ? (sortDir === 'asc' ? '↑' : '↓') : ''}
                </th>
                <th className="py-2 cursor-pointer" onClick={() => toggleSort('category')}>
                  Category
                </th>
                <th className="py-2 cursor-pointer" onClick={() => toggleSort('status')}>
                  Status (Inline)
                </th>
                <th className="py-2 cursor-pointer" onClick={() => toggleSort('amount')}>
                  Amount
                </th>
                <th className="py-2">ETag</th>
                <th className="py-2 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {items.map((item) => (
                <tr key={item.id} data-testid={`table-row-${item.id}`}>
                  <td className="py-2 pr-2">
                    <input
                      type="checkbox"
                      checked={selectedIds.includes(item.id)}
                      onChange={(e) =>
                        setSelectedIds((prev) =>
                          e.target.checked
                            ? [...prev, item.id]
                            : prev.filter((x) => x !== item.id)
                        )
                      }
                    />
                  </td>
                  <td className="py-2 font-medium">{item.title}</td>
                  <td className="py-2 font-mono text-slate-400">{item.category}</td>
                  <td className="py-2">
                    <select
                      aria-label={`Status for ${item.title}`}
                      value={item.status}
                      onChange={(e) => updateStatus(item, e.target.value)}
                      className={`px-2 py-0.5 rounded border text-xs ${inputClass}`}
                    >
                      <option value="active">active</option>
                      <option value="paused">paused</option>
                      <option value="completed">completed</option>
                    </select>
                  </td>
                  <td className="py-2 font-mono">${item.amount.toFixed(2)}</td>
                  <td className="py-2 font-mono text-[11px] text-slate-400">{item.etag}</td>
                  <td className="py-2 text-right">
                    <button
                      type="button"
                      onClick={async () => {
                        await apiRequest(`/api/v1/items/${item.id}`, {
                          method: 'DELETE',
                          namespace,
                        });
                        loadItems();
                      }}
                      className="text-rose-400 hover:text-rose-300"
                    >
                      Delete
                    </button>
                  </td>
                </tr>
              ))}
              {items.length === 0 && (
                <tr>
                  <td colSpan={7} className="py-6 text-center text-slate-400">
                    No items in this namespace. Add an item or click &quot;Seed Sample Rows&quot;.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>

        {/* Pagination */}
        <div className="flex items-center justify-between text-xs pt-2">
          <span className="text-slate-400">
            Page {page} of {totalPages}
          </span>
          <div className="flex gap-2">
            <button
              type="button"
              data-testid="table-prev-page"
              disabled={page <= 1}
              onClick={() => setPage((p) => Math.max(1, p - 1))}
              className="px-2.5 py-1 rounded border border-slate-700 disabled:opacity-40"
            >
              Prev
            </button>
            <button
              type="button"
              data-testid="table-next-page"
              disabled={page >= totalPages}
              onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
              className="px-2.5 py-1 rounded border border-slate-700 disabled:opacity-40"
            >
              Next
            </button>
          </div>
        </div>
      </div>

      {/* File Upload & Download */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
          <h2 className="font-semibold text-base">Multipart &amp; Drag-and-Drop File Upload</h2>
          <div
            data-testid="file-dropzone"
            onDragOver={(e) => {
              e.preventDefault();
              setDragging(true);
            }}
            onDragLeave={() => setDragging(false)}
            onDrop={(e) => {
              e.preventDefault();
              setDragging(false);
              uploadFileList(e.dataTransfer.files);
            }}
            className={`border-2 border-dashed rounded-xl p-6 text-center transition-colors ${
              dragging ? 'border-indigo-500 bg-indigo-500/10' : 'border-slate-700'
            }`}
          >
            <Upload className="w-7 h-7 mx-auto text-indigo-400 mb-2" />
            <p className="text-xs text-slate-400 mb-3">
              Drag &amp; drop files here, or choose one or multiple files below
            </p>
            <input
              data-testid="file-upload-input"
              type="file"
              multiple
              onChange={(e) => uploadFileList(e.target.files)}
              className="text-xs"
            />
          </div>

          <div className="pt-2 border-t border-slate-800">
            <div className="text-xs font-semibold mb-2">Sample File Downloads (Content-Disposition)</div>
            <div className="flex flex-wrap gap-2">
              {['json', 'csv', 'xml', 'txt', 'bin'].map((fmt) => (
                <a
                  key={fmt}
                  data-testid={`download-sample-${fmt}`}
                  href={`/api/v1/payloads/sample/${fmt}`}
                  download
                  className="px-2.5 py-1.5 rounded-lg border border-slate-700 text-xs flex items-center gap-1 hover:bg-slate-800"
                >
                  <Download className="w-3.5 h-3.5" /> .{fmt}
                </a>
              ))}
            </div>
          </div>
        </div>

        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <h2 className="font-semibold text-base">Uploaded Files in Postgres ({files.length})</h2>
          <div className="divide-y divide-slate-800 max-h-72 overflow-y-auto text-xs">
            {files.map((f) => (
              <div key={f.id} className="py-2.5 flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <div className="font-medium truncate">{f.filename}</div>
                  <div className="text-[11px] font-mono text-slate-400 truncate">
                    {f.size_bytes} bytes • sha256:{f.sha256.slice(0, 12)}...
                  </div>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <a
                    href={f.download_url}
                    download
                    className="px-2 py-1 rounded bg-indigo-600 text-white"
                  >
                    Download
                  </a>
                  <button
                    type="button"
                    onClick={async () => {
                      await apiRequest(`/api/v1/files/${f.id}`, { method: 'DELETE', namespace });
                      loadFiles();
                    }}
                    className="text-rose-400"
                  >
                    Delete
                  </button>
                </div>
              </div>
            ))}
            {files.length === 0 && (
              <div className="py-6 text-center text-slate-400">No files uploaded yet.</div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};

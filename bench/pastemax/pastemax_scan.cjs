// Runs PasteMax's real scanner (electron/file-processor.js) under plain Node.
// Usage: node pastemax_scan.cjs <pastemax-dir> <repo> [automatic|global]
const Module = require('module');
const path = require('path');

const [pastemaxDir, repo, mode = 'automatic'] = process.argv.slice(2);

// The scanner only needs electron's `app.getAppPath()`: provide a stub.
const origLoad = Module._load;
Module._load = function (request, parent, isMain) {
  if (request === 'electron') {
    return { app: { getAppPath: () => path.join(pastemaxDir, '__not_a_scanned_path__') } };
  }
  return origLoad.apply(this, arguments);
};

const fp = require(path.join(pastemaxDir, 'electron', 'file-processor.js'));
const im = require(path.join(pastemaxDir, 'electron', 'ignore-manager.js'));

(async () => {
  const window = { webContents: { send() {} }, isDestroyed: () => false };
  const t0 = process.hrtime.bigint();
  const filter =
    mode === 'global'
      ? im.createGlobalIgnoreFilter([])
      : await im.loadAutomaticModeIgnoreFilter(repo, window);
  fp.startFileProcessing();
  const { results } = await fp.readFilesRecursively(repo, repo, filter, window, { directories: 0, files: 0 }, repo, mode, null);
  const ms = Number(process.hrtime.bigint() - t0) / 1e6;
  fp.stopFileProcessing();
  const rel = (f) => (f.relativePath || path.relative(repo, f.path)).split(path.sep).join('/');
  const files = results.map((f) => ({ rel: rel(f), binary: !!f.isBinary, skipped: !!f.isSkipped, tokens: f.tokenCount || 0 }));
  files.sort((a, b) => a.rel.localeCompare(b.rel));
  const mem = process.memoryUsage();
  require('fs').writeSync(1, JSON.stringify({ tool: 'pastemax', ms, rss_mb: mem.rss / 1048576, files }) + '\n');
  process.exit(0);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});

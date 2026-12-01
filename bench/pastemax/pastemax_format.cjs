// Scan a repo with PasteMax's scanner, select every usable text file, format with PasteMax's
// real formatter, and dump both the output and the exact file data used.
// Usage: node pastemax_format.cjs <pastemax-dir> <pm_format.cjs> <repo> <out-prefix>
const Module = require('module');
const path = require('path');
const fs = require('fs');
const [pastemaxDir, formatBundle, repo, outPrefix] = process.argv.slice(2);
const origLoad = Module._load;
Module._load = function (request) {
  if (request === 'electron') return { app: { getAppPath: () => path.join(pastemaxDir, '__none__') } };
  return origLoad.apply(this, arguments);
};
const fp = require(path.join(pastemaxDir, 'electron', 'file-processor.js'));
const im = require(path.join(pastemaxDir, 'electron', 'ignore-manager.js'));
const { formatBaseFileContent, formatUserInstructionsBlock } = require(formatBundle);

(async () => {
  const win = { webContents: { send() {} }, isDestroyed: () => false };
  const filter = await im.loadAutomaticModeIgnoreFilter(repo, win);
  fp.startFileProcessing();
  const { results } = await fp.readFilesRecursively(repo, repo, filter, win, { directories: 0, files: 0 }, repo, 'automatic', null);
  fp.stopFileProcessing();
  // Deterministic tie order (code-unit order of paths), as RepoCrate breaks ties by path.
  const files = results
    .filter((f) => !f.isSkipped && !f.isBinary)
    .sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
  const selected = files.map((f) => f.path);
  const instructions = 'Explain the architecture.';
  const base = formatBaseFileContent({
    files, selectedFiles: selected, sortOrder: 'tokens-desc',
    includeFileTree: true, includeBinaryPaths: false, selectedFolder: repo,
  });
  const block = formatUserInstructionsBlock(instructions);
  const full = base + (base && block ? '\n\n' : '') + block;
  fs.writeFileSync(outPrefix + '.pastemax.txt', full);
  fs.writeFileSync(outPrefix + '.files.json', JSON.stringify({
    root: repo, instructions,
    files: files.map((f) => ({ path: f.path, name: f.name, content: f.content, tokens: f.tokenCount, size: f.size })),
  }));
  require('fs').writeSync(1, `pastemax files=${files.length} bytes=${Buffer.byteLength(full)}\n`);
  process.exit(0);
})().catch((e) => { console.error(e); process.exit(1); });

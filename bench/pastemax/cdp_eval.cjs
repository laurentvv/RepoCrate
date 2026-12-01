// Evaluate a JS expression in PasteMax's renderer through the local Chromium debug port.
// Usage: node cdp_eval.cjs <port> <expression>
const [port, expression] = process.argv.slice(2);
(async () => {
  let pages = [];
  for (let i = 0; i < 100 && !pages.length; i++) {
    try {
      pages = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).filter((p) => p.type === 'page');
    } catch {}
    if (!pages.length) await new Promise((r) => setTimeout(r, 100));
  }
  if (!pages.length) throw new Error('no page');
  const ws = new WebSocket(pages[0].webSocketDebuggerUrl);
  await new Promise((r) => ws.addEventListener('open', r, { once: true }));
  ws.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression, awaitPromise: true, returnByValue: true } }));
  const msg = await new Promise((r) => ws.addEventListener('message', (e) => r(JSON.parse(e.data)), { once: true }));
  console.log(JSON.stringify(msg.result?.result?.value ?? msg.result ?? msg.error));
  ws.close();
  process.exit(0);
})().catch((e) => { console.error(String(e)); process.exit(1); });

const HOST = "com.floating.island";

function sendToIsland(message) {
  return new Promise((resolve) => {
    let settled = false;
    let port;
    const finish = (ok) => {
      if (settled) return;
      settled = true;
      try {
        port?.disconnect();
      } catch {
        // A closed port is already finished.
      }
      resolve(ok);
    };
    try {
      port = chrome.runtime.connectNative(HOST);
      port.onMessage.addListener(() => finish(true));
      port.onDisconnect.addListener(() => {
        if (chrome.runtime.lastError) console.warn(`Floating native host: ${chrome.runtime.lastError.message}`);
        finish(false);
      });
      port.postMessage(message);
    } catch (error) {
      console.warn(`Floating native host post failed: ${error.message}`);
      finish(false);
    }
  });
}

async function forwardDownload(delta) {
  let enriched = delta;
  try {
    const items = await chrome.downloads.search({ id: delta.id });
    if (items[0]) enriched = { ...items[0], ...delta };
  } catch (error) {
    console.warn(`Floating download lookup failed: ${error.message}`);
  }
  await sendToIsland({ kind: "floating:download", delta: enriched });
}

// onChanged is the only downloads event stream; state.current marks completion and failure.
chrome.downloads.onChanged.addListener((delta) => {
  void forwardDownload(delta);
});

chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
  if (message?.kind !== "floating:report") return false;
  void sendToIsland(message).then((ok) => sendResponse({ ok }));
  return true;
});

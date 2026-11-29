window.__FLOATING_CONTENT__ = true;

window.addEventListener("message", (event) => {
  if (event.source !== window) return;
  const data = event.data;
  if (!data || data.type !== "floating:report" || data.version !== 1) return;
  if (typeof data.title !== "string" || data.title.length === 0 || data.title.length > 500) {
    console.log("SKIP floating report: invalid title");
    return;
  }
  chrome.runtime.sendMessage({
    kind: "floating:report",
    payload: { ...data, origin: location.origin },
  });
});

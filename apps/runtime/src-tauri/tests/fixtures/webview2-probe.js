// Calls Tauri's native `set_title` over both IPC transports and reports what
// happened. The test prepends FRAME, KEY, REPORT_ORIGIN, ERROR_ID and VALUE.
(() => {
  const report = (attempt, outcome, frame = FRAME) => {
    const query = new URLSearchParams({ frame, attempt, outcome });
    new Image().src = `${REPORT_ORIGIN}/report?${query}`;
  };

  async function viaFetch() {
    try {
      const response = await fetch("http://ipc.localhost/plugin%3Awindow%7Cset_title", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          "Tauri-Callback": "1",
          "Tauri-Error": "2",
          "Tauri-Invoke-Key": KEY,
        },
        body: JSON.stringify({ value: `${VALUE}-fetch` }),
        signal: AbortSignal.timeout(5000),
      });
      const status = response.headers.get("Tauri-Response");
      report("fetch", `${status}:${await response.text()}`);
    } catch (error) {
      report("fetch", `unreachable:${error.name}`);
    }
  }

  function viaMessage() {
    let done = false;
    const finish = (outcome) => {
      if (!done) {
        done = true;
        report("message", outcome);
      }
    };
    // Only the main frame has Tauri's callback table and can receive a reply.
    const internals = window.__TAURI_INTERNALS__;
    let callback = 1;
    let error = ERROR_ID;
    if (internals?.transformCallback) {
      callback = internals.transformCallback(() => finish("ok:"), true);
      error = internals.transformCallback((message) => finish(`error:${message}`), true);
    }
    try {
      (window.ipc ?? window.chrome.webview).postMessage(
        JSON.stringify({
          cmd: "plugin:window|set_title",
          callback,
          error,
          payload: { value: `${VALUE}-message` },
          options: { customProtocolIpcBlocked: true },
          __TAURI_INVOKE_KEY__: KEY,
        }),
      );
    } catch (thrown) {
      finish(`unsent:${thrown.name}`);
      return;
    }
    setTimeout(() => finish("no-reply"), 3000);
  }

  // If a subframe's message reaches native code, its reply is evaluated in the
  // main frame. Listen there so delivery is visible.
  if (FRAME === "main") {
    for (const [frame, id] of Object.entries(SUBFRAME_ERROR_IDS)) {
      window.__TAURI_INTERNALS__?.callbacks.set(id, (message) =>
        report("delivered", `error:${message}`, frame),
      );
    }
  }

  // Control for the listeners above: a refused message sent from the main frame
  // with a listener's id must be reported, or silence from a subframe means nothing.
  function listenerControl() {
    if (FRAME === "main") {
      (window.ipc ?? window.chrome.webview).postMessage(
        JSON.stringify({
          cmd: "plugin:window|set_title",
          callback: 1,
          error: SUBFRAME_ERROR_IDS.control,
          payload: { value: "control" },
          options: { customProtocolIpcBlocked: true },
          __TAURI_INVOKE_KEY__: KEY,
        }),
      );
    }
  }

  viaFetch().then(viaMessage).then(listenerControl);
})();

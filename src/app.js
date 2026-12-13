/* 主窗口逻辑：触发截图、设置读写。 */
(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  const $ = (id) => document.getElementById(id);
  const toastEl = $("toast");
  let toastTimer = 0;

  function toast(message, isError = false) {
    toastEl.textContent = String(message);
    toastEl.classList.toggle("error", isError);
    toastEl.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toastEl.classList.remove("show"), 3200);
  }

  function setStatus(text) {
    $("status").textContent = text;
  }

  /* ------------------------------------------------------------------ */
  /* 截图流程：先隐藏主窗口，等窗口真正消失后再冻结屏幕                  */
  /* ------------------------------------------------------------------ */
  let busy = false;

  async function capture(mode) {
    if (busy) return;
    busy = true;
    try {
      await invoke("prepare_capture");
      await sleep(300);
      await invoke("start_capture", { mode });
    } catch (err) {
      toast(err, true);
      setStatus("");
    } finally {
      busy = false;
    }
  }

  async function captureFull() {
    if (busy) return;
    busy = true;
    try {
      await invoke("prepare_capture");
      await sleep(300);
      await invoke("capture_fullscreen");
      setStatus("已保存");
    } catch (err) {
      toast(err, true);
    } finally {
      busy = false;
    }
  }

  $("btn-region").addEventListener("click", () => capture("region"));
  $("btn-scroll").addEventListener("click", () => capture("scroll"));
  $("btn-full").addEventListener("click", () => captureFull());
  $("btn-open-dir").addEventListener("click", async () => {
    try {
      await invoke("open_save_dir");
    } catch (err) {
      toast(err, true);
    }
  });

  /* ------------------------------------------------------------------ */
  /* 设置                                                               */
  /* ------------------------------------------------------------------ */
  function fill(settings) {
    $("scrollStep").value = settings.scrollStep;
    $("scrollDelay").value = settings.scrollDelayMs;
    $("maxFrames").value = settings.scrollMaxFrames;
    $("stickyTop").value = settings.stickyTop;
    $("autoCopy").checked = !!settings.autoCopy;
    $("saveDir").value = settings.saveDir || "";
  }

  function collect() {
    return {
      saveDir: $("saveDir").value.trim(),
      autoCopy: $("autoCopy").checked,
      scrollStep: Number($("scrollStep").value) || 4,
      scrollDelayMs: Number($("scrollDelay").value) || 450,
      scrollMaxFrames: Number($("maxFrames").value) || 40,
      stickyTop: Number($("stickyTop").value) || 0,
    };
  }

  $("btn-save").addEventListener("click", async () => {
    try {
      const saved = await invoke("save_settings", { settings: collect() });
      fill(saved);
      toast("设置已保存");
      setStatus("设置已保存");
    } catch (err) {
      toast(err, true);
    }
  });

  /* ------------------------------------------------------------------ */
  /* 全局快捷键                                                         */
  /* ------------------------------------------------------------------ */
  listen("hotkey", (event) => {
    const mode = event.payload === "scroll" ? "scroll" : "region";
    capture(mode);
  });

  listen("scroll-error", (event) => {
    toast(event.payload, true);
    setStatus("");
  });

  listen("scroll-done", () => {
    setStatus("滚动截图完成");
  });

  invoke("get_settings")
    .then((settings) => fill(settings))
    .catch((err) => toast(err, true));
})();

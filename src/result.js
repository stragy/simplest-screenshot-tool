/* 结果窗口：预览 + 复制 / 定位文件。 */
(() => {
  const { invoke, convertFileSrc } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const $ = (id) => document.getElementById(id);

  const preview = $("preview");
  const metaEl = $("meta");
  const toastEl = $("toast");
  let toastTimer = 0;
  let info = null;

  function toast(message, isError = false) {
    toastEl.textContent = String(message);
    toastEl.classList.toggle("error", isError);
    toastEl.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toastEl.classList.remove("show"), 2800);
  }

  function load(el, url) {
    return new Promise((resolve, reject) => {
      el.addEventListener("load", () => resolve(), { once: true });
      el.addEventListener("error", () => reject(new Error("加载失败")), { once: true });
      el.src = url;
    });
  }

  async function boot() {
    info = await invoke("get_last_result");
    if (!info) {
      metaEl.textContent = "没有截图";
      preview.style.display = "none";
      return;
    }
    preview.style.display = "";
    const kindText =
      { region: "区域截图", scroll: "滚动截图", fullscreen: "全屏截图" }[info.kind] || "截图";
    metaEl.textContent = `${kindText} · ${info.width} × ${info.height}${info.copied ? " · 已复制到剪贴板" : ""}`;

    try {
      await load(preview, convertFileSrc(info.path));
    } catch (err) {
      const b64 = await invoke("read_file_base64", { path: info.path });
      await load(preview, "data:image/png;base64," + b64);
    }
  }

  $("btn-copy").addEventListener("click", async () => {
    try {
      await invoke("copy_result");
      toast("已复制到剪贴板");
    } catch (err) {
      toast(err, true);
    }
  });

  $("btn-reveal").addEventListener("click", async () => {
    try {
      await invoke("reveal_result");
    } catch (err) {
      toast(err, true);
    }
  });

  $("btn-close").addEventListener("click", () => invoke("close_window", { label: "result" }));

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") invoke("close_window", { label: "result" });
    if (e.key === "c" && (e.ctrlKey || e.metaKey)) $("btn-copy").click();
  });

  // 第二次截图时窗口会被复用而不是重建，后端发送 result-updated 通知刷新内容。
  listen("result-updated", () => {
    boot().catch((err) => toast(err, true));
  });

  boot().catch((err) => toast(err, true));
})();

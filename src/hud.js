/* 滚动截图时的悬浮进度窗。 */
(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const meta = document.getElementById("hud-meta");

  listen("scroll-progress", (event) => {
    const p = event.payload || {};
    if (p.status === "stitching") {
      meta.textContent = `正在拼接 ${p.frames} 帧…`;
    } else {
      meta.textContent = `${p.frames} 帧 · ${p.height} px`;
    }
  });

  listen("scroll-error", () => {
    meta.textContent = "已停止";
  });

  document.getElementById("hud-stop").addEventListener("click", () => {
    invoke("stop_scroll").catch(() => {});
    meta.textContent = "正在结束…";
  });
})();

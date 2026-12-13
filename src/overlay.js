/* 选区覆盖层：显示冻结的屏幕截图，支持拖拽框选、缩放调整、放大镜。 */
(() => {
  const { invoke, convertFileSrc } = window.__TAURI__.core;
  const meta = window.__SNAPFLOW__ || {
    index: 0,
    mode: "region",
    path: "",
    width: window.innerWidth,
    height: window.innerHeight,
    scale: 1,
  };

  const shot = document.getElementById("shot");
  const dim = document.getElementById("dim");
  const ctx = dim.getContext("2d");
  const selEl = document.getElementById("sel");
  const toolbar = document.getElementById("toolbar");
  const sizeText = document.getElementById("size-text");
  const hint = document.getElementById("hint");
  const magWrap = document.getElementById("mag-wrap");
  const mag = document.getElementById("magnifier");
  const mctx = mag.getContext("2d");
  const magPos = document.getElementById("mag-pos");
  const btnOk = document.getElementById("btn-ok");
  const btnCancel = document.getElementById("btn-cancel");

  const isScroll = meta.mode === "scroll";
  const MAG_CSS = 132;
  const MAG_ZOOM = 8;

  if (isScroll) {
    hint.textContent = "拖动选择需要滚动截图的区域（页面主体）· Enter 开始";
    btnOk.textContent = "开始滚动";
  }

  let sel = { x: 0, y: 0, w: 0, h: 0 };
  let drag = null;
  let ready = false;
  let pointerSeen = false;
  let busy = false;
  let pointer = { x: window.innerWidth / 2, y: window.innerHeight / 2 };

  /* ---------------------------------------------------------------- */
  /* 加载屏幕快照                                                      */
  /* ---------------------------------------------------------------- */
  function loadImage(el, url) {
    return new Promise((resolve, reject) => {
      el.addEventListener("load", () => resolve(), { once: true });
      el.addEventListener("error", () => reject(new Error("图片加载失败")), { once: true });
      el.src = url;
    });
  }

  async function boot() {
    try {
      await loadImage(shot, convertFileSrc(meta.path));
    } catch (err) {
      const b64 = await invoke("read_file_base64", { path: meta.path });
      await loadImage(shot, "data:image/png;base64," + b64);
    }
    ready = true;
    resizeCanvas();
    setupMagnifier();
    render();
  }

  /* ---------------------------------------------------------------- */
  /* 渲染                                                              */
  /* ---------------------------------------------------------------- */
  function resizeCanvas() {
    const dpr = window.devicePixelRatio || 1;
    dim.width = Math.max(1, Math.round(window.innerWidth * dpr));
    dim.height = Math.max(1, Math.round(window.innerHeight * dpr));
    dim.style.width = window.innerWidth + "px";
    dim.style.height = window.innerHeight + "px";
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }

  function physScale() {
    const rect = shot.getBoundingClientRect();
    if (!rect.width || !shot.naturalWidth) return meta.scale || 1;
    return shot.naturalWidth / rect.width;
  }

  function hasSelection() {
    return sel.w >= 1 && sel.h >= 1;
  }

  function render() {
    if (!ready) return;
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    ctx.clearRect(0, 0, vw, vh);
    ctx.fillStyle = "rgba(6, 9, 14, 0.46)";
    ctx.fillRect(0, 0, vw, vh);

    const has = hasSelection();
    if (has) {
      ctx.clearRect(sel.x, sel.y, sel.w, sel.h);
      selEl.style.display = "block";
      selEl.style.transform = `translate(${Math.round(sel.x)}px, ${Math.round(sel.y)}px)`;
      selEl.style.width = `${Math.round(sel.w)}px`;
      selEl.style.height = `${Math.round(sel.h)}px`;
    } else {
      selEl.style.display = "none";
    }

    hint.style.display = has ? "none" : "block";
    layoutToolbar(has);
    updateMagnifier();
  }

  function layoutToolbar(has) {
    if (!has) {
      toolbar.hidden = true;
      return;
    }
    toolbar.hidden = false;
    const s = physScale();
    sizeText.textContent = `${Math.round(sel.w * s)} × ${Math.round(sel.h * s)}`;

    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const bw = toolbar.offsetWidth;
    const bh = toolbar.offsetHeight;

    let tx = sel.x + sel.w - bw;
    tx = Math.min(Math.max(8, tx), Math.max(8, vw - bw - 8));
    let ty = sel.y + sel.h + 12;
    if (ty + bh > vh - 8) ty = sel.y - bh - 12;
    if (ty < 8) ty = Math.min(Math.max(8, vh - bh - 8), Math.max(8, sel.y + sel.h - bh - 12));
    if (ty < 8) ty = 8;

    toolbar.style.transform = `translate(${Math.round(tx)}px, ${Math.round(ty)}px)`;
  }

  function setupMagnifier() {
    const dpr = window.devicePixelRatio || 1;
    mag.width = Math.round(MAG_CSS * dpr);
    mag.height = Math.round(MAG_CSS * dpr);
    mag.style.width = MAG_CSS + "px";
    mag.style.height = MAG_CSS + "px";
    mctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    mctx.imageSmoothingEnabled = false;
  }

  function updateMagnifier() {
    if (!ready || !pointerSeen) {
      magWrap.hidden = true;
      return;
    }
    if (!toolbar.hidden) {
      const r = toolbar.getBoundingClientRect();
      if (pointer.x >= r.left && pointer.x <= r.right && pointer.y >= r.top && pointer.y <= r.bottom) {
        magWrap.hidden = true;
        return;
      }
    }

    const rect = shot.getBoundingClientRect();
    const scale = rect.width ? shot.naturalWidth / rect.width : 1;
    const sx = (pointer.x - rect.left) * scale;
    const sy = (pointer.y - rect.top) * scale;
    const srcSize = MAG_CSS / MAG_ZOOM;

    mctx.clearRect(0, 0, MAG_CSS, MAG_CSS);
    mctx.drawImage(
      shot,
      sx - srcSize / 2,
      sy - srcSize / 2,
      srcSize,
      srcSize,
      0,
      0,
      MAG_CSS,
      MAG_CSS
    );

    // 中心像素高亮 + 十字线
    const cell = Math.floor(MAG_CSS / 2 / MAG_ZOOM) * MAG_ZOOM;
    mctx.strokeStyle = "rgba(91,140,255,.95)";
    mctx.lineWidth = 1;
    mctx.strokeRect(cell + 0.5, cell + 0.5, MAG_ZOOM, MAG_ZOOM);

    mctx.beginPath();
    mctx.moveTo(MAG_CSS / 2, 0);
    mctx.lineTo(MAG_CSS / 2, MAG_CSS);
    mctx.moveTo(0, MAG_CSS / 2);
    mctx.lineTo(MAG_CSS, MAG_CSS / 2);
    mctx.strokeStyle = "rgba(255,255,255,.18)";
    mctx.stroke();

    magPos.textContent = `${Math.round(sx)}, ${Math.round(sy)}`;

    const totalH = MAG_CSS + 20;
    let mx = pointer.x + 20;
    let my = pointer.y + 20;
    if (mx + MAG_CSS > window.innerWidth - 8) mx = pointer.x - MAG_CSS - 20;
    if (my + totalH > window.innerHeight - 8) my = pointer.y - totalH - 20;
    magWrap.style.transform = `translate(${Math.max(4, Math.round(mx))}px, ${Math.max(4, Math.round(my))}px)`;
    magWrap.hidden = false;
  }

  /* ---------------------------------------------------------------- */
  /* 交互                                                              */
  /* ---------------------------------------------------------------- */
  const clamp = (v, lo, hi) => Math.min(Math.max(v, lo), hi);

  function pointInSel(x, y) {
    return x >= sel.x && x <= sel.x + sel.w && y >= sel.y && y <= sel.y + sel.h;
  }

  function onPointerDown(e) {
    if (e.button !== 0) return;
    if (e.target.closest("#toolbar")) return;
    if (!ready) return;

    const handle = e.target.closest(".handle");
    if (handle) {
      drag = {
        kind: "resize",
        dir: handle.dataset.dir,
        sx: e.clientX,
        sy: e.clientY,
        rect: { ...sel },
      };
    } else if (hasSelection() && pointInSel(e.clientX, e.clientY)) {
      drag = { kind: "move", sx: e.clientX, sy: e.clientY, rect: { ...sel } };
    } else {
      drag = { kind: "new", sx: e.clientX, sy: e.clientY };
      sel = { x: e.clientX, y: e.clientY, w: 0, h: 0 };
    }
    e.preventDefault();
    render();
  }

  function onPointerMove(e) {
    pointer = { x: e.clientX, y: e.clientY };
    pointerSeen = true;

    if (drag) {
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      if (drag.kind === "new") {
        const x1 = clamp(Math.min(drag.sx, e.clientX), 0, vw);
        const y1 = clamp(Math.min(drag.sy, e.clientY), 0, vh);
        const x2 = clamp(Math.max(drag.sx, e.clientX), 0, vw);
        const y2 = clamp(Math.max(drag.sy, e.clientY), 0, vh);
        sel = { x: x1, y: y1, w: x2 - x1, h: y2 - y1 };
      } else if (drag.kind === "move") {
        const dx = e.clientX - drag.sx;
        const dy = e.clientY - drag.sy;
        sel = {
          x: clamp(drag.rect.x + dx, 0, Math.max(0, vw - drag.rect.w)),
          y: clamp(drag.rect.y + dy, 0, Math.max(0, vh - drag.rect.h)),
          w: drag.rect.w,
          h: drag.rect.h,
        };
      } else {
        const dx = e.clientX - drag.sx;
        const dy = e.clientY - drag.sy;
        const r = drag.rect;
        let { x, y, w, h } = r;
        if (drag.dir.includes("e")) w = clamp(r.w + dx, 4, vw - r.x);
        if (drag.dir.includes("s")) h = clamp(r.h + dy, 4, vh - r.y);
        if (drag.dir.includes("w")) {
          const nx = clamp(r.x + dx, 0, r.x + r.w - 4);
          w = r.x + r.w - nx;
          x = nx;
        }
        if (drag.dir.includes("n")) {
          const ny = clamp(r.y + dy, 0, r.y + r.h - 4);
          h = r.y + r.h - ny;
          y = ny;
        }
        sel = { x, y, w, h };
      }
      document.body.style.cursor = "";
    } else if (hasSelection() && pointInSel(e.clientX, e.clientY)) {
      document.body.style.cursor = "move";
    } else {
      document.body.style.cursor = "crosshair";
    }

    render();
  }

  function onPointerUp(e) {
    if (!drag) return;
    const wasNew = drag.kind === "new";
    drag = null;
    if (wasNew && (sel.w < 4 || sel.h < 4)) {
      sel = { x: 0, y: 0, w: 0, h: 0 };
    }
    if (e && e.clientX != null) pointer = { x: e.clientX, y: e.clientY };
    render();
  }

  async function confirm() {
    if (busy || !hasSelection()) return;
    const s = physScale();
    const payload = {
      index: meta.index,
      x: Math.round(sel.x * s),
      y: Math.round(sel.y * s),
      width: Math.max(1, Math.round(sel.w * s)),
      height: Math.max(1, Math.round(sel.h * s)),
    };
    busy = true;
    hint.textContent = isScroll ? "正在准备滚动截图…" : "正在保存…";
    hint.style.display = "block";
    try {
      await invoke("overlay_confirm", { payload });
    } catch (err) {
      busy = false;
    }
  }

  async function cancel() {
    if (busy) return;
    busy = true;
    try {
      await invoke("overlay_cancel");
    } catch (err) {
      /* 窗口关闭时的报错可以忽略 */
    }
  }

  window.addEventListener("pointerdown", onPointerDown);
  window.addEventListener("pointermove", onPointerMove);
  window.addEventListener("pointerup", onPointerUp);
  window.addEventListener("pointercancel", onPointerUp);

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      cancel();
    } else if (e.key === "Enter") {
      e.preventDefault();
      confirm();
    } else if (e.key === "a" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      sel = { x: 0, y: 0, w: window.innerWidth, h: window.innerHeight };
      render();
    }
  });

  window.addEventListener("dblclick", (e) => {
    if (e.target.closest("#toolbar")) return;
    if (hasSelection() && pointInSel(e.clientX, e.clientY)) {
      confirm();
    }
  });

  window.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    cancel();
  });

  window.addEventListener("resize", () => {
    resizeCanvas();
    render();
  });

  btnOk.addEventListener("click", () => confirm());
  btnCancel.addEventListener("click", () => cancel());

  boot().catch((err) => {
    hint.textContent = "截图加载失败：" + (err && err.message ? err.message : err);
    hint.style.display = "block";
  });
})();

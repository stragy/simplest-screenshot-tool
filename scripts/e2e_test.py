# -*- coding: utf-8 -*-
"""SnapFlow 端到端功能测试（Windows GUI 自动化，仅用 ctypes + Pillow）。

前置：程序已在运行。本机 WebView2 131 在沙箱/虚拟 GPU 环境下会崩溃，启动前需设置：
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--no-sandbox --disable-features=RendererCodeIntegrity"

用法：
    python scripts/e2e_test.py --only main,windows,full,region,settings,cancel,scroll_error
    python scripts/e2e_test.py                      # 全部用例（程序需已在运行）
滚动截图完整链路需配合 scripts/scroll_fixture.py（见 report.json 中的手工用例记录）。
"""
import argparse
import ctypes
import json
import sys
import time
from ctypes import wintypes
from pathlib import Path

from PIL import Image, ImageGrab

U = ctypes.WinDLL("user32", use_last_error=True)
U.EnumWindows.argtypes = [ctypes.c_void_p, wintypes.LPARAM]
U.EnumWindows.restype = wintypes.BOOL
U.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
U.GetWindowTextW.restype = ctypes.c_int
U.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
U.GetClassNameW.restype = ctypes.c_int
U.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
U.IsWindowVisible.argtypes = [wintypes.HWND]
U.SetCursorPos.argtypes = [ctypes.c_int, ctypes.c_int]
U.SetForegroundWindow.argtypes = [wintypes.HWND]
U.GetForegroundWindow.restype = wintypes.HWND
U.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
U.mouse_event.argtypes = [wintypes.DWORD, ctypes.c_int, ctypes.c_int, ctypes.c_uint, ctypes.c_void_p]
U.keybd_event.argtypes = [wintypes.BYTE, wintypes.BYTE, wintypes.DWORD, ctypes.c_void_p]
U.OpenClipboard.argtypes = [wintypes.HWND]
U.OpenClipboard.restype = wintypes.BOOL
U.EmptyClipboard.restype = wintypes.BOOL
U.CloseClipboard.restype = wintypes.BOOL

WNDENUMPROC = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_WHEEL = 0x0002, 0x0004, 0x0800
KEYEVENTF_KEYUP = 0x0002
VK_CONTROL, VK_SHIFT, VK_RETURN, VK_ESCAPE = 0x11, 0x10, 0x0D, 0x1B


def windows():
    out = []

    @WNDENUMPROC
    def cb(hwnd, _):
        if U.IsWindowVisible(hwnd):
            title = ctypes.create_unicode_buffer(512)
            cls = ctypes.create_unicode_buffer(256)
            U.GetWindowTextW(hwnd, title, 512)
            U.GetClassNameW(hwnd, cls, 256)
            r = wintypes.RECT()
            U.GetWindowRect(hwnd, ctypes.byref(r))
            out.append({"hwnd": int(hwnd), "title": title.value, "class": cls.value,
                        "rect": (r.left, r.top, r.right, r.bottom)})
        return True

    U.EnumWindows(cb, 0)
    return out


def find_window(title, timeout=0.0):
    end = time.time() + timeout
    while True:
        for w in windows():
            if title in w["title"]:
                return w
        if time.time() >= end:
            return None
        time.sleep(0.2)


def wait_overlay(timeout=10):
    """动态创建的选区窗口会延迟出现，必须轮询等待。"""
    end = time.time() + timeout
    while time.time() < end:
        for w in windows():
            if w["title"] == "SnapFlow" and w["class"] == "Tauri Window" \
                    and w["rect"][2] - w["rect"][0] >= 1300:
                return w
        time.sleep(0.25)
    return None


def foreground(hwnd):
    U.SetForegroundWindow(hwnd)
    time.sleep(0.35)


def click(x, y, delay=0.35):
    U.SetCursorPos(int(x), int(y))
    time.sleep(0.12)
    U.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, None)
    time.sleep(0.06)
    U.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, None)
    time.sleep(delay)


def drag(x1, y1, x2, y2, steps=14, delay=0.35):
    U.SetCursorPos(int(x1), int(y1))
    time.sleep(0.15)
    U.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, None)
    for i in range(1, steps + 1):
        U.SetCursorPos(int(x1 + (x2 - x1) * i / steps), int(y1 + (y2 - y1) * i / steps))
        time.sleep(0.025)
    time.sleep(0.15)
    U.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, None)
    time.sleep(delay)


def key(vk, ctrl=False, shift=False, delay=0.3):
    if ctrl:
        U.keybd_event(VK_CONTROL, 0, 0, None)
    if shift:
        U.keybd_event(VK_SHIFT, 0, 0, None)
    U.keybd_event(vk, 0, 0, None)
    time.sleep(0.05)
    U.keybd_event(vk, 0, KEYEVENTF_KEYUP, None)
    if shift:
        U.keybd_event(VK_SHIFT, 0, KEYEVENTF_KEYUP, None)
    if ctrl:
        U.keybd_event(VK_CONTROL, 0, KEYEVENTF_KEYUP, None)
    time.sleep(delay)


def wheel(x, y, notches=1, delay=0.4):
    U.SetCursorPos(int(x), int(y))
    time.sleep(0.15)
    d = -120 if notches > 0 else 120
    for _ in range(abs(notches)):
        U.mouse_event(MOUSEEVENTF_WHEEL, 0, 0, ctypes.c_uint(d).value, None)
        time.sleep(0.05)
    time.sleep(delay)


def pngs(save_dir):
    p = Path(save_dir)
    return {f.name for f in p.glob("*.png")} if p.exists() else set()


def image_size(path, timeout=15):
    # 大图 PNG 压缩可能持续数秒，文件先出现再写完，需要重试
    end = time.time() + timeout
    while True:
        try:
            with Image.open(path) as im:
                return im.size
        except Exception:
            if time.time() >= end:
                raise
            time.sleep(0.4)


def clipboard_image_size():
    try:
        obj = ImageGrab.grabclipboard()
        if isinstance(obj, Image.Image):
            return obj.size
    except Exception as e:
        return "error: %s" % e
    return None


def clear_clipboard():
    if U.OpenClipboard(None):
        U.EmptyClipboard()
        U.CloseClipboard()


def shot(path):
    ImageGrab.grab().save(path)


class Suite:
    def __init__(self, args):
        self.args = args
        self.save_dir = Path(args.save_dir)
        self.out = Path(args.out)
        self.out.mkdir(parents=True, exist_ok=True)
        self.results = []

    def record(self, name, ok, detail):
        self.results.append({"case": name, "ok": bool(ok), "detail": str(detail)})
        print(("[PASS] " if ok else "[FAIL] ") + name + " :: " + str(detail), flush=True)

    def snap(self, label):
        p = self.out / (label + ".png")
        shot(p)
        return p

    def wait_new_png(self, before, prefix, timeout=18):
        end = time.time() + timeout
        while time.time() < end:
            new = sorted(n for n in pngs(self.save_dir) - before if n.startswith(prefix))
            if new:
                return new[-1]
            time.sleep(0.4)
        return None

    # ------------------------------------------------------------------
    def case_main(self):
        w = find_window("SnapFlow 截图工具", timeout=8)
        self.record("主窗口启动", w is not None, w["rect"] if w else "未找到主窗口")
        if w:
            foreground(w["hwnd"])
            wheel(340, 400, -6)  # 内容滚回顶部，保证按钮位置稳定
            time.sleep(0.5)
            self.snap("01_main")
        return w

    def case_windows(self):
        ws = [w for w in windows() if w["title"] and ("SnapFlow" in w["title"] or "截图结果" in w["title"])]
        self.record("窗口枚举", bool(ws), json.dumps(ws, ensure_ascii=False))

    def case_full(self, main):
        before = pngs(self.save_dir)
        r = main["rect"]
        click(r[0] + 236, r[1] + 299)  # 「全屏截图」按钮中心（相对窗口 rect）
        f = self.wait_new_png(before, "Fullscreen_")
        detail = {"file": f}
        if f:
            detail["size"] = image_size(self.save_dir / f)
            detail["clipboard"] = clipboard_image_size()
        detail["result_window"] = bool(find_window("截图结果 - SnapFlow", timeout=8))
        self.record("全屏截图", bool(f) and detail["result_window"], json.dumps(detail, ensure_ascii=False))
        self.snap("02_full_result")
        return f

    def case_region(self):
        before = pngs(self.save_dir)
        key(0x41, ctrl=True, shift=True)  # Ctrl+Shift+A
        ov = wait_overlay(10)
        if ov:
            foreground(ov["hwnd"])
        self.snap("03_overlay")
        drag(300, 200, 900, 600)
        self.snap("04_selection")
        key(0x41, ctrl=True)  # Ctrl+A 兜底确保有有效选区
        key(VK_RETURN)
        f = self.wait_new_png(before, "Screenshot_")
        detail = {"overlay": bool(ov), "file": f}
        if f:
            detail["size"] = image_size(self.save_dir / f)
            detail["clipboard"] = clipboard_image_size()
        # 大图保存耗时数秒，结果窗口在保存完成后才创建，需额外等待
        detail["result_window"] = bool(find_window("截图结果 - SnapFlow", timeout=12))
        self.record("区域截图(快捷键+选区+Enter)", bool(f) and detail["result_window"],
                    json.dumps(detail, ensure_ascii=False))
        self.snap("05_region_result")
        return f

    def case_settings(self):
        cfg = Path.home() / "AppData" / "Roaming" / "com.snapflow.desktop" / "settings.json"
        main = find_window("SnapFlow 截图工具", timeout=4)
        if main:
            foreground(main["hwnd"])
            wheel(340, 500, 4)  # 滚到「保存设置」按钮
            r = main["rect"]
            click(r[0] + 138, r[1] + 649)
            time.sleep(1.2)
        ok, detail = False, str(cfg)
        if cfg.exists():
            data = json.loads(cfg.read_text(encoding="utf-8"))
            ok = all(k in data for k in ("saveDir", "autoCopy", "scrollStep", "scrollDelayMs",
                                         "scrollMaxFrames", "stickyTop"))
            detail = json.dumps(data, ensure_ascii=False)
        self.record("设置持久化(settings.json)", ok, detail)
        self.snap("06_settings")

    def case_cancel(self):
        key(0x41, ctrl=True, shift=True)
        ov = wait_overlay(10)
        if ov:
            foreground(ov["hwnd"])
        self.snap("07_overlay_before_cancel")
        key(VK_ESCAPE)
        time.sleep(1.2)
        main = find_window("SnapFlow 截图工具", timeout=5)
        gone = wait_overlay(1) is None
        self.record("Esc 取消并恢复主窗口", bool(ov) and main is not None and gone,
                    json.dumps({"overlay": bool(ov), "main": main["rect"] if main else None,
                                "overlay_closed": gone}, ensure_ascii=False))
        self.snap("08_after_cancel")

    def case_scroll_error(self):
        """无可滚动内容时应优雅报错、恢复主窗口，不产生错误长图。"""
        before = pngs(self.save_dir)
        key(0x53, ctrl=True, shift=True)  # Ctrl+Shift+S
        ov = wait_overlay(10)
        if ov:
            foreground(ov["hwnd"])
        drag(300, 200, 900, 600)
        key(0x41, ctrl=True)
        key(VK_RETURN)
        time.sleep(7)
        new = sorted(pngs(self.save_dir) - before)
        main = find_window("SnapFlow 截图工具", timeout=4)
        ok = main is not None and not any(n.startswith("Scrolling_") for n in new)
        self.record("滚动截图-静态画面容错", ok,
                    json.dumps({"overlay": bool(ov), "main_restored": bool(main), "new": new},
                               ensure_ascii=False))
        self.snap("09_scroll_static")

    def run(self, only):
        cases = {
            "main": self.case_main,
            "windows": self.case_windows,
            "full": lambda: self.case_full(self.case_main()),
            "region": self.case_region,
            "settings": self.case_settings,
            "cancel": self.case_cancel,
            "scroll_error": self.case_scroll_error,
        }
        names = only.split(",") if only else list(cases)
        for n in names:
            try:
                cases[n]()
            except Exception as e:
                self.record(n, False, "异常: %r" % e)
        report = self.out / "report.json"
        report.write_text(json.dumps(self.results, ensure_ascii=False, indent=2), encoding="utf-8")
        passed = sum(1 for r in self.results if r["ok"])
        print("\n== %d/%d passed, report: %s ==" % (passed, len(self.results), report), flush=True)
        return 0 if passed == len(self.results) else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--save-dir", default=str(Path.home() / "Pictures" / "ScreenshotTool"))
    ap.add_argument("--out", default=str(Path(__file__).resolve().parent.parent / ".workbuddy" / "e2e"))
    ap.add_argument("--only", default="")
    args = ap.parse_args()
    return Suite(args).run(args.only)


if __name__ == "__main__":
    sys.exit(main())

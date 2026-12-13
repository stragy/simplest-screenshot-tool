# -*- coding: utf-8 -*-
"""滚动截图端到端测试夹具：一个内容可控、滚轮可滚动的长页面窗口。

用 tkinter 画 2400px 高的彩色条带（每行带编号），滚轮每格固定滚动 40px，
保证相邻截图帧有稳定的重叠区域，便于验证 stitch 拼接算法与滚轮注入链路。
"""
import os
import tkinter as tk

GO_FILE = r"G:\build\snapflow-scroll-go"
W, VIEW_H, PAGE_H = 880, 480, 2400
STEP = 40  # 每格滚轮滚动的像素

root = tk.Tk()
root.title("SnapFlow Scroll Fixture")
root.geometry("%dx%d+220+120" % (W + 20, VIEW_H + 40))
root.resizable(False, False)

canvas = tk.Canvas(root, width=W, height=VIEW_H, bg="#ffffff", highlightthickness=0)
canvas.pack(padx=10, pady=10)

for y in range(0, PAGE_H, 20):
    r = (y * 3 + 17) % 256
    g = (y * 7 + 53) % 256
    b = (y * 11 + 97) % 256
    color = "#%02x%02x%02x" % (r, g, b)
    canvas.create_rectangle(0, y, W, y + 20, fill=color, outline="")
    canvas.create_text(12, y + 10, text="LINE %03d  y=%d" % (y // 20, y),
                       anchor="w", fill="#111111", font=("Consolas", 11))

canvas.config(scrollregion=(0, 0, W, PAGE_H))
offset = [0]


def on_wheel(event):
    delta = int(-event.delta / 120)
    offset[0] = min(PAGE_H - VIEW_H, max(0, offset[0] + delta * STEP))
    canvas.yview_moveto(offset[0] / PAGE_H)
    return "break"


canvas.bind_all("<MouseWheel>", on_wheel)
root.attributes("-topmost", True)


def keep_focus():
    # 只有收到测试信号后才抢焦点，避免干扰选区覆盖层的键盘事件
    if os.path.exists(GO_FILE):
        try:
            root.focus_force()
        except tk.TclError:
            pass
    root.after(200, keep_focus)


root.after(400, keep_focus)
root.mainloop()

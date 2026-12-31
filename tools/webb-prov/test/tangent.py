"""Real keys and clicks in the X server of DISPLAY, by its XTEST extension (tangenter.mjs).

tangent.py ned:Control_L ned:w upp:w vanta:300 klick:600:500
"""
import ctypes
import sys
import time

x11 = ctypes.CDLL("libX11.so.6")
xtst = ctypes.CDLL("libXtst.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XStringToKeysym.restype = ctypes.c_ulong
display = ctypes.c_void_p(x11.XOpenDisplay(None))

for step in sys.argv[1:]:
    kind, *rest = step.split(":")
    if kind in ("ned", "upp"):
        code = x11.XKeysymToKeycode(display, ctypes.c_ulong(x11.XStringToKeysym(rest[0].encode())))
        xtst.XTestFakeKeyEvent(display, code, int(kind == "ned"), 0)
    elif kind == "klick":
        xtst.XTestFakeMotionEvent(display, -1, int(rest[0]), int(rest[1]), 0)
        x11.XFlush(display)
        time.sleep(0.1)
        xtst.XTestFakeButtonEvent(display, 1, 1, 0)
        x11.XFlush(display)
        time.sleep(0.05)
        xtst.XTestFakeButtonEvent(display, 1, 0, 0)
    elif kind == "vanta":
        x11.XFlush(display)
        time.sleep(int(rest[0]) / 1000)
    x11.XFlush(display)
    time.sleep(0.03)
x11.XSync(display, 0)

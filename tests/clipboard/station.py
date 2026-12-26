"""A hidden Windows session part with its own clipboard, for tests.

The clipboard belongs to a "window station". Programs started here never see
or change what the person at this PC copied.

  station.py run <program> [arguments]   start a program there and wait for it
  station.py set <text>                  copy a text there ("@file" reads a file)
  station.py get                         print the text that is there

Windows keeps the station while a program started with "run" is open.
"""
import ctypes
import msvcrt
import os
import subprocess
import sys
import time
from ctypes import wintypes as w

user, kernel = ctypes.WinDLL("user32", use_last_error=True), ctypes.WinDLL("kernel32", use_last_error=True)
TEXT, MOVEABLE, ALL = 13, 2, 0x10000000
for name, result, arguments in [
    ("CreateWindowStationW", w.HANDLE, [w.LPCWSTR, w.DWORD, w.DWORD, w.LPVOID]),
    ("SetProcessWindowStation", w.BOOL, [w.HANDLE]),
    ("GetProcessWindowStation", w.HANDLE, []),
    ("GetUserObjectInformationW", w.BOOL, [w.HANDLE, ctypes.c_int, w.LPVOID, w.DWORD, w.LPVOID]),
    ("CreateDesktopW", w.HANDLE, [w.LPCWSTR, w.LPVOID, w.LPVOID, w.DWORD, w.DWORD, w.LPVOID]),
    ("OpenClipboard", w.BOOL, [w.HWND]),
    ("GetClipboardData", w.HANDLE, [w.UINT]),
    ("SetClipboardData", w.HANDLE, [w.UINT, w.HANDLE]),
]:
    function = getattr(user, name)
    function.restype, function.argtypes = result, arguments
for name, result, arguments in [
    ("GlobalAlloc", w.HANDLE, [w.UINT, ctypes.c_size_t]),
    ("GlobalLock", w.LPVOID, [w.HANDLE]),
    ("GlobalUnlock", w.BOOL, [w.HANDLE]),
    ("WaitForSingleObject", w.DWORD, [w.HANDLE, w.DWORD]),
    ("GetExitCodeProcess", w.BOOL, [w.HANDLE, w.LPVOID]),
]:
    function = getattr(kernel, name)
    function.restype, function.argtypes = result, arguments


def need(value):
    if not value:
        raise ctypes.WinError(ctypes.get_last_error())
    return value


def enter():
    """Move this process to the hidden station, and return its name."""
    need(user.SetProcessWindowStation(need(user.CreateWindowStationW(None, 0, ALL, None))))
    name = ctypes.create_unicode_buffer(200)
    need(user.GetUserObjectInformationW(user.GetProcessWindowStation(), 2, name, 400, None))
    assert name.value.lower() != "winsta0", "this is the real one"
    return name.value


def open_clipboard():
    for _ in range(50):
        if user.OpenClipboard(None):
            return
        time.sleep(0.05)
    raise ctypes.WinError(ctypes.get_last_error())


class StartupInfo(ctypes.Structure):
    _fields_ = [
        ("cb", w.DWORD), ("reserved", w.LPWSTR), ("desktop", w.LPWSTR), ("title", w.LPWSTR),
        ("numbers", w.DWORD * 7), ("flags", w.DWORD), ("show", w.WORD), ("reserved2", w.WORD),
        ("reserved3", w.LPVOID), ("input", w.HANDLE), ("output", w.HANDLE), ("error", w.HANDLE),
    ]  # fmt: skip


class ProcessInfo(ctypes.Structure):
    _fields_ = [("process", w.HANDLE), ("thread", w.HANDLE), ("process_id", w.DWORD), ("thread_id", w.DWORD)]


def start(command, desktop):
    """Python's own subprocess can't name the desktop, and the child would use the real one."""
    outputs = [msvcrt.get_osfhandle(stream.fileno()) for stream in (sys.stdout, sys.stderr)]
    for handle in outputs:
        os.set_handle_inheritable(handle, True)
    info = StartupInfo(desktop=desktop, flags=0x100, output=outputs[0], error=outputs[1])
    info.cb = ctypes.sizeof(info)
    child = ProcessInfo()
    line = ctypes.create_unicode_buffer(subprocess.list2cmdline(command))
    need(kernel.CreateProcessW(None, line, None, None, True, 0, None, None, ctypes.byref(info), ctypes.byref(child)))
    print("started", child.process_id, "in", desktop, flush=True)
    kernel.WaitForSingleObject(child.process, 0xFFFFFFFF)
    code = w.DWORD()
    kernel.GetExitCodeProcess(child.process, ctypes.byref(code))
    return code.value


def main():
    what, rest = sys.argv[1], sys.argv[2:]
    station = enter()
    if what == "run":
        need(user.CreateDesktopW("Default", None, None, 0, ALL, None))
        return start(rest, station + r"\Default")
    if what == "set":
        text = open(rest[0][1:], encoding="utf8", newline="").read() if rest[0].startswith("@") else rest[0]
        data = text.encode("utf-16-le") + b"\0\0"
        memory = need(kernel.GlobalAlloc(MOVEABLE, len(data)))
        ctypes.memmove(need(kernel.GlobalLock(memory)), data, len(data))
        kernel.GlobalUnlock(memory)
        open_clipboard()
        need(user.EmptyClipboard())
        need(user.SetClipboardData(TEXT, memory))
        user.CloseClipboard()
    elif what == "get":
        open_clipboard()
        memory = user.GetClipboardData(TEXT)
        text = ctypes.wstring_at(need(kernel.GlobalLock(memory))) if memory else ""
        user.CloseClipboard()
        sys.stdout.buffer.write(text.encode("utf8"))
    else:
        raise SystemExit(__doc__ + station)


if __name__ == "__main__":
    sys.exit(main())

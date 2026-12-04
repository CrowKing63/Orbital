import ctypes, os, subprocess, sys, tempfile, time

u = ctypes.windll.user32
k = ctypes.windll.kernel32
ctypes.windll.shcore.SetProcessDpiAwareness(2)

class MOUSEINPUT(ctypes.Structure):
    _fields_ = [('dx', ctypes.c_long), ('dy', ctypes.c_long), ('mouseData', ctypes.c_ulong),
                ('dwFlags', ctypes.c_ulong), ('time', ctypes.c_ulong), ('dwExtraInfo', ctypes.c_uint64)]

class KEYBDINPUT(ctypes.Structure):
    _fields_ = [('wVk', ctypes.c_ushort), ('wScan', ctypes.c_ushort), ('dwFlags', ctypes.c_ulong),
                ('time', ctypes.c_ulong), ('dwExtraInfo', ctypes.c_uint64)]

class INPUT(ctypes.Structure):
    class _U(ctypes.Union):
        _fields_ = [('mi', MOUSEINPUT), ('ki', KEYBDINPUT)]
    _fields_ = [('type', ctypes.c_ulong), ('pad', ctypes.c_ulong), ('u', _U)]

class RECT(ctypes.Structure):
    _fields_ = [('l', ctypes.c_long), ('t', ctypes.c_long), ('r', ctypes.c_long), ('b', ctypes.c_long)]

u.FindWindowW.argtypes = [ctypes.c_wchar_p, ctypes.c_wchar_p]
u.FindWindowW.restype = ctypes.c_void_p
u.EnumWindows.argtypes = [ctypes.c_void_p, ctypes.c_int64]
u.GetWindowRect.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
u.GetClassNameW.argtypes = [ctypes.c_void_p, ctypes.c_wchar_p, ctypes.c_int]
u.GetWindowTextW.argtypes = [ctypes.c_void_p, ctypes.c_wchar_p, ctypes.c_int]
u.SetForegroundWindow.argtypes = [ctypes.c_void_p]
u.GetForegroundWindow.restype = ctypes.c_void_p
u.SetCursorPos.argtypes = [ctypes.c_int, ctypes.c_int]
u.PostMessageW.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_uint64, ctypes.c_int64]

BASE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP = os.path.join(BASE, 'target', 'release', 'ToastBar.exe')
LOG = os.path.join(tempfile.gettempdir(), 'toastbar-phase1.log')
DOC = os.path.join(tempfile.gettempdir(), 'toastbar-phase1-%d.txt' % int(time.time()))
TEXT = 'ToastBar phase one proof text'
SW, SH = u.GetSystemMetrics(0), u.GetSystemMetrics(1)

def send(inp):
    arr = (INPUT * 1)(inp)
    if u.SendInput(1, arr, ctypes.sizeof(INPUT)) != 1:
        print('SendInput failed', k.GetLastError())
        sys.exit(1)

def key(vk):
    i = INPUT(); i.type = 1; i.u.ki.wVk = vk
    send(i)
    time.sleep(0.03)
    i = INPUT(); i.type = 1; i.u.ki.wVk = vk; i.u.ki.dwFlags = 2
    send(i)

def hotkey(*vks):
    for vk in vks:
        i = INPUT(); i.type = 1; i.u.ki.wVk = vk
        send(i)
    time.sleep(0.03)
    for vk in reversed(vks):
        i = INPUT(); i.type = 1; i.u.ki.wVk = vk; i.u.ki.dwFlags = 2
        send(i)

def move_abs(x, y):
    i = INPUT(); i.type = 0
    i.u.mi.dx = int(x * 65535 / (SW - 1))
    i.u.mi.dy = int(y * 65535 / (SH - 1))
    i.u.mi.dwFlags = 0x8001
    send(i)

def tap(x, y):
    move_abs(x, y)
    i = INPUT(); i.type = 0; i.u.mi.dwFlags = 2
    send(i)
    time.sleep(0.03)
    i = INPUT(); i.type = 0; i.u.mi.dwFlags = 4
    send(i)

def windows():
    out = []
    CB = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_int64)
    def cb(hwnd, lp):
        cls = ctypes.create_unicode_buffer(256)
        txt = ctypes.create_unicode_buffer(512)
        u.GetClassNameW(hwnd, cls, 256)
        u.GetWindowTextW(hwnd, txt, 512)
        out.append((hwnd, cls.value, txt.value))
        return True
    f = CB(cb)
    u.EnumWindows(f, 0)
    return out

def wait_for(fn, timeout=10.0):
    end = time.time() + timeout
    while time.time() < end:
        value = fn()
        if value:
            return value
        time.sleep(0.15)
    return None

def readlog():
    if not os.path.exists(LOG):
        return ''
    with open(LOG, 'r', encoding='utf-8', errors='replace') as f:
        return f.read()

def classname(hwnd):
    buf = ctypes.create_unicode_buffer(256)
    u.GetClassNameW(hwnd, buf, 256)
    return buf.value

def close_notepad():
    for h, c, t in windows():
        if c == 'Notepad' or t in ('검색', 'Search'):
            u.PostMessageW(h, 0x0010, 0, 0)
    time.sleep(0.6)
    CB = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_int64)
    for h, c, t in windows():
        if c != '#32770' or 'Notepad' not in t:
            continue
        buttons = []
        def cb(hwnd, lp):
            cls = ctypes.create_unicode_buffer(256)
            u.GetClassNameW(hwnd, cls, 256)
            if cls.value == 'Button':
                label = ctypes.create_unicode_buffer(256)
                u.GetWindowTextW(hwnd, label, 256)
                buttons.append((hwnd, label.value))
            return True
        f = CB(cb)
        u.EnumChildWindows(h, f, 0)
        for bh, label in buttons:
            if 'Save' in label or '저장' in label or "Don't" in label or '않' in label:
                u.SendMessageW(bh, 0x00F5, 0, 0)
                break
    time.sleep(0.3)

def width_of(hwnd):
    r = RECT(); u.GetWindowRect(hwnd, ctypes.byref(r))
    return r.r - r.l

results = []
def check(name, ok, detail=''):
    results.append(ok)
    print(('PASS' if ok else 'FAIL'), name, detail)

subprocess.run('taskkill /F /IM ToastBar.exe /T', capture_output=True, shell=True)
close_notepad()
time.sleep(0.4)
if os.path.exists(LOG):
    os.remove(LOG)
env = os.environ.copy()
env['TOASTBAR_LOG'] = LOG
parent = subprocess.Popen([APP], cwd=os.path.dirname(APP), env=env,
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
check('parent hooks installed', bool(wait_for(lambda: 'hooks installed' in readlog())))

open(DOC, 'a').close()
subprocess.Popen(['notepad.exe', DOC])
np = wait_for(lambda: next((h for h, c, t in windows() if c == 'Notepad' and width_of(h) > 500), None))
if not np:
    print('ABORT: notepad not found', windows())
    sys.exit(2)

def pid_of(hwnd):
    pid = ctypes.c_ulong()
    u.GetWindowThreadProcessId.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_ulong)]
    u.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    return pid.value

u.AllowSetForegroundWindow(0xFFFFFFFF)
key(0x1B)
time.sleep(0.3)
u.SetForegroundWindow(np)
time.sleep(0.5)
fg = u.GetForegroundWindow()
if pid_of(fg) != pid_of(np):
    fgtxt = ctypes.create_unicode_buffer(512)
    u.GetWindowTextW(fg, fgtxt, 512)
    print('ABORT: foreground not notepad', classname(fg), repr(fgtxt.value), pid_of(fg), pid_of(np))
    sys.exit(2)

subprocess.run(['powershell', '-NoProfile', '-Command', 'Set-Clipboard -Value "%s"' % TEXT],
               check=True, capture_output=True)
hotkey(0x11, 0x56)
time.sleep(0.5)
r = RECT()
u.GetWindowRect(np, ctypes.byref(r))
u.SetCursorPos(1100, 600)
time.sleep(0.2)

before = len([line for line in readlog().splitlines() if 'decision=' in line])
tap(r.l + 70, r.t + 153)
time.sleep(0.15)
tap(r.l + 70, r.t + 153)
overlay = wait_for(lambda: next((h for h, c, t in windows() if t == 'ToastBar action bar'), None))
check('overlay spawned on double-click', overlay is not None)
check('trigger logged', any('DoubleClickRelease' in line for line in readlog().splitlines()))
decisions = [line for line in readlog().splitlines() if 'decision=' in line]
check('decision classified input field',
      len(decisions) > before and any('InputField' in line for line in decisions),
      repr(decisions[-1]) if decisions else 'none')

subprocess.run(['powershell', '-NoProfile', '-Command', 'Set-Clipboard -Value "sentinel"'],
               check=True, capture_output=True)
if overlay:
    ov = RECT(); u.GetWindowRect(overlay, ctypes.byref(ov))
    otitle = ctypes.create_unicode_buffer(512)
    u.GetWindowTextW(overlay, otitle, 512)
    print('overlay handle=%s rect %d,%d,%d,%d visible=%s class=%s title=%r' % (
        hex(overlay or 0), ov.l, ov.t, ov.r, ov.b,
        u.IsWindowVisible(overlay), classname(overlay), otitle.value))
    for h, c, t in windows():
        if 'toastbar' in t.lower() or 'egui' in c.lower() or 'winit' in c.lower():
            rr = RECT(); u.GetWindowRect(h, ctypes.byref(rr))
            print('WINDOW', hex(h or 0), c, repr(t), (rr.l, rr.t, rr.r, rr.b), u.IsWindowVisible(h))
    tap(ov.l + 120, (ov.t + ov.b) // 2)
    time.sleep(0.5)

clip = subprocess.run(['powershell', '-NoProfile', '-Command', 'Get-Clipboard -Raw'],
                      capture_output=True).stdout.decode('utf-8', 'replace').strip()
check('copy action wrote selection', clip == 'ToastBar', 'clipboard=' + repr(clip))
check('action execution logged', any('executed Copy ok=true' in line for line in readlog().splitlines()))

u.PostMessageW(np, 0x0010, 0, 0)
time.sleep(0.4)
for h, c, t in windows():
    if c == '#32770' and 'Notepad' in t:
        CB = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_int64)
        buttons = []
        def cb(hwnd, lp):
            cls = ctypes.create_unicode_buffer(256)
            u.GetClassNameW(hwnd, cls, 256)
            if cls.value == 'Button':
                label = ctypes.create_unicode_buffer(256)
                u.GetWindowTextW(hwnd, label, 256)
                buttons.append((hwnd, label.value))
            return True
        f = CB(cb)
        u.EnumChildWindows(h, f, 0)
        for bh, label in buttons:
            if 'Save' in label or '저장' in label or "Don't" in label or '않' in label:
                u.SendMessageW(bh, 0x00F5, 0, 0)
                break
        break

subprocess.run('taskkill /F /IM ToastBar.exe /T', capture_output=True, shell=True)
time.sleep(0.3)
passed = sum(results)
print('RESULT: %d/%d passed' % (passed, len(results)))
sys.exit(0 if passed == len(results) else 1)

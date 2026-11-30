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
u.SendMessageW.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_uint64, ctypes.c_void_p]
u.SendMessageW.restype = ctypes.c_int64
u.PostMessageW.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_uint64, ctypes.c_int64]

BASE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SPIKE = os.path.join(BASE, 'target', 'release', 'orbital-spike.exe')
LOG = os.path.join(BASE, 'target', 'release', 'orbital-spike-trace.log')
DOC = os.path.join(tempfile.gettempdir(), 'orbital-uia-e2e-%d.txt' % int(time.time()))
TEXT = 'Orbital UIA spike proof text'
WORD = 'Orbital'
SW, SH = u.GetSystemMetrics(0), u.GetSystemMetrics(1)

def send(inp):
    arr = (INPUT * 1)(inp)
    if u.SendInput(1, arr, ctypes.sizeof(INPUT)) != 1:
        print('SendInput failed err=', k.GetLastError())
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

def paste_text(s):
    subprocess.run(['powershell', '-NoProfile', '-Command', 'Set-Clipboard -Value "%s"' % s],
                   check=True, capture_output=True)
    hotkey(0x11, 0x56)
    time.sleep(0.4)

def move_abs(x, y):
    i = INPUT(); i.type = 0
    i.u.mi.dx = int(x * 65535 / (SW - 1))
    i.u.mi.dy = int(y * 65535 / (SH - 1))
    i.u.mi.dwFlags = 0x8001
    send(i)

def tap(x, y, gap=0.03):
    move_abs(x, y)
    i = INPUT(); i.type = 0; i.u.mi.dwFlags = 0x0002
    send(i)
    time.sleep(gap)
    i = INPUT(); i.type = 0; i.u.mi.dwFlags = 0x0004
    send(i)

def double_tap(x, y):
    tap(x, y)
    time.sleep(0.15)
    tap(x, y)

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

def wait_for(fn, timeout=6.0):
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

def focus(hwnd):
    u.keybd_event(0x12, 0, 0, 0)
    u.keybd_event(0x12, 0, 2, 0)
    u.SetForegroundWindow(hwnd)
    time.sleep(0.2)
    return u.GetForegroundWindow() == hwnd

def window_width(hwnd):
    r = RECT(); u.GetWindowRect(hwnd, ctypes.byref(r))
    return r.r - r.l

results = []
def check(name, ok, detail=''):
    results.append(ok)
    print(('PASS' if ok else 'FAIL'), name, detail)

subprocess.run('taskkill /F /IM orbital-spike.exe /T', capture_output=True, shell=True)
time.sleep(0.4)
if os.path.exists(LOG):
    os.remove(LOG)

parent = subprocess.Popen([SPIKE], cwd=os.path.dirname(SPIKE),
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
check('spike hooks installed', bool(wait_for(lambda: 'hooks installed' in readlog())))

open(DOC, 'a').close()
subprocess.Popen(['notepad.exe', DOC])
np = wait_for(lambda: next((h for h, c, t in windows()
                            if c == 'Notepad' and window_width(h) > 500), None))
if not np:
    print('ABORT: notepad window not found', windows())
    sys.exit(2)

r = RECT()
u.GetWindowRect(np, ctypes.byref(r))
print('notepad rect %d,%d,%d,%d class=%s' % (r.l, r.t, r.r, r.b, classname(np)))
check('notepad foreground', focus(np), 'fg=' + classname(u.GetForegroundWindow()))
time.sleep(0.4)
if u.GetForegroundWindow() != np:
    print('ABORT: foreground is not the test notepad; refusing to inject input')
    sys.exit(2)

paste_text(TEXT)
u.SetCursorPos(r.l + 900, r.t + 500)
time.sleep(0.1)
hotkey(0x11, 0x41)
check('ctrl+a capture logged', bool(wait_for(lambda: 'capture:' in readlog())))

def capture_count():
    return sum(1 for line in readlog().splitlines() if 'capture:' in line)

before_clicks = capture_count()
double_tap(r.l + 70, r.t + 153)
time.sleep(0.6)
check('double-click capture logged', capture_count() > before_clicks,
      'before=%d after=%d' % (before_clicks, capture_count()))

caplines = [line for line in readlog().splitlines() if 'capture:' in line]
for line in caplines:
    print('LOG', line)
for line in readlog().splitlines():
    if 'trigger:' in line:
        print('TRIGGER', line)

check('selection text extracted', any(TEXT in line for line in caplines), 'expected ' + repr(TEXT))
check('document text extracted', any('document="' + TEXT + '"' in line for line in caplines))
check('double-click word selected', any('selected="' + WORD + '"' in line for line in caplines))
check('control type decoded', any('type=' in line for line in caplines))

u.PostMessageW(np, 0x0010, 0, 0)
time.sleep(0.5)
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
    break

subprocess.run('taskkill /F /IM orbital-spike.exe /T', capture_output=True, shell=True)
time.sleep(0.3)
passed = sum(results)
print('RESULT: %d/%d passed' % (passed, len(results)))
sys.exit(0 if passed == len(results) else 1)

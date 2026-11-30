#!/usr/bin/env python3
import re
import sys
from pathlib import Path

SKIP_DIRS = {'bin', 'obj', 'dist', 'target', 'target-portable', '.git', '.vs', '.dotnet-cli', '.dotnet-home', '.nuget', 'TestResults', 'Wiki', 'docs', 'skills', 'msix', 'installer', 'node_modules', '__pycache__', 'logs', 'publish-portable', 'publish'}
EXTRA_SKIP_DIRS = set()
TARGET_EXTS = {'.cs', '.rs', '.xaml', '.csproj', '.ps1', '.py', '.yml', '.yaml', '.html', '.htm', '.js', '.css'}


def try_string_cs(text, i):
    ch = text[i]
    if ch == '"':
        if text[i:i + 3] == '"""':
            return consume_raw(text, i, '')
        return consume_dq(text, i, '')
    if ch == "'":
        if text[i:i + 3] == "'''":
            return consume_raw_char(text, i, '')
        return consume_char(text, i, '')
    if ch == '$' or ch == '@':
        j = i
        prefix = ''
        while j < len(text) and text[j] in '$@':
            prefix += text[j]
            j += 1
        rest = text[j:]
        if rest.startswith('"""'):
            return consume_raw(text, i, prefix)
        if rest.startswith('"'):
            return consume_dq(text, j, prefix)
        if rest.startswith("'"):
            if rest.startswith("'''"):
                return consume_raw_char(text, i, prefix)
            return consume_char(text, j, prefix)
        return None
    return None


def consume_raw_char(text, i, prefix):
    open_len = len(prefix) + 3
    j = i + open_len
    n = len(text)
    while j < n:
        if text[j:j + 3] == "'''":
            return j + 3
        j += 1
    return n


def consume_dq(text, q, prefix):
    interp = '$' in prefix
    verbatim = '@' in prefix
    i = q + 1
    n = len(text)
    while i < n:
        ch = text[i]
        if not verbatim and ch == '\\':
            i += 2
            continue
        if ch == '"':
            if verbatim and text[i + 1:i + 2] == '"':
                i += 2
                continue
            return i + 1
        if interp and ch == '{':
            i = skip_hole_cs(text, i)
            continue
        i += 1
    return n


def consume_raw(text, i, prefix):
    open_len = len(prefix) + 3
    j = i + open_len
    n = len(text)
    interp = '$' in prefix
    while j < n:
        if interp and text[j] == '{':
            j = skip_hole_cs(text, j)
            continue
        if text[j:j + 3] == '"""':
            return j + 3
        j += 1
    return n


def consume_char(text, q, prefix):
    verbatim = '@' in prefix
    i = q + 1
    n = len(text)
    while i < n:
        ch = text[i]
        if not verbatim and ch == '\\':
            i += 2
            continue
        if ch == "'":
            if verbatim and text[i + 1:i + 2] == "'":
                i += 2
                continue
            return i + 1
        i += 1
    return n


def skip_hole_cs(text, i):
    depth = 1
    i += 1
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '{':
            depth += 1
            i += 1
            continue
        if ch == '}':
            depth -= 1
            if depth == 0:
                return i + 1
            i += 1
            continue
        new_i = try_string_cs(text, i)
        if new_i is not None:
            i = new_i
            continue
        if ch == '/' and text[i + 1:i + 2] == '/':
            j = text.find('\n', i)
            i = n if j == -1 else j
            continue
        if ch == '/' and text[i + 1:i + 2] == '*':
            j = text.find('*/', i + 2)
            i = n if j == -1 else j + 2
            continue
        i += 1
    return n


def cs_regions(text):
    regions = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '/' and text[i + 1:i + 2] == '/':
            j = text.find('\n', i)
            if j == -1:
                j = n
            if j > i and text[j - 1] == '\r':
                j -= 1
            regions.append((i, j))
            i = j
            continue
        if ch == '/' and text[i + 1:i + 2] == '*':
            j = text.find('*/', i + 2)
            if j == -1:
                j = n
            else:
                j += 2
            regions.append((i, j))
            i = j
            continue
        new_i = try_string_cs(text, i)
        if new_i is not None:
            i = new_i
            continue
        i += 1
    return regions


def xml_regions(text):
    regions = []
    for m in re.finditer(r'<!--[\s\S]*?-->', text):
        regions.append((m.start(), m.end()))
    return regions


def skip_single_quoted_ps1(text, i):
    i += 1
    n = len(text)
    while i < n:
        if text[i] == "'":
            if text[i + 1:i + 2] == "'":
                i += 2
                continue
            return i + 1
        i += 1
    return n


def skip_double_quoted_ps1(text, i):
    i += 1
    n = len(text)
    while i < n:
        if text[i] == '`':
            i += 2
            continue
        if text[i] == '"':
            return i + 1
        i += 1
    return n


def ps1_regions(text):
    regions = []
    i = 0
    n = len(text)
    in_block = False
    block_start = 0
    while i < n:
        if in_block:
            j = text.find('#>', i)
            if j == -1:
                regions.append((block_start, n))
                return regions
            regions.append((block_start, j + 2))
            i = j + 2
            in_block = False
            continue
        ch = text[i]
        if ch == '<' and text[i + 1:i + 2] == '#':
            in_block = True
            block_start = i
            i += 2
            continue
        if ch == '#':
            j = text.find('\n', i)
            if j == -1:
                j = n
            if j > i and text[j - 1] == '\r':
                j -= 1
            regions.append((i, j))
            i = j
            continue
        if ch == "'":
            i = skip_single_quoted_ps1(text, i)
            continue
        if ch == '"':
            i = skip_double_quoted_ps1(text, i)
            continue
        i += 1
    return regions


def skip_quoted(text, i, quote):
    i += 1
    n = len(text)
    while i < n:
        if text[i] == '\\':
            i += 2
            continue
        if text[i] == quote:
            return i + 1
        i += 1
    return n


def py_regions(text):
    regions = []
    lines = text.split('\n')
    if lines and lines[0].startswith('#!'):
        lines = lines[1:]
        text = '\n'.join(lines)
    i = 0
    n = len(text)
    in_triple = None
    while i < n:
        if in_triple:
            k = text.find(in_triple, i)
            if k == -1:
                return regions
            i = k + 3
            in_triple = None
            continue
        ch = text[i]
        if ch == '#':
            j = text.find('\n', i)
            if j == -1:
                j = n
            if j > i and text[j - 1] == '\r':
                j -= 1
            regions.append((i, j))
            i = j
            continue
        if text[i:i + 3] in ('"""', "'''"):
            in_triple = text[i:i + 3]
            j = text.find(in_triple, i + 3)
            if j == -1:
                return regions
            i = j + 3
            in_triple = None
            continue
        if ch == '"':
            i = skip_quoted(text, i, '"')
            continue
        if ch == "'":
            i = skip_quoted(text, i, "'")
            continue
        i += 1
    return regions


def yaml_regions(text):
    regions = []
    lines = text.split('\n')
    offsets = []
    pos = 0
    for ln in lines:
        offsets.append(pos)
        pos += len(ln) + 1

    block_spans = []
    for idx, line in enumerate(lines):
        m = re.match(r'^(\s*)[A-Za-z0-9_.-]+:\s*[|>][-+]?\s*(?:#[^\n]*)?$', line.rstrip('\r'))
        if m:
            indent = len(m.group(1))
            is_run = 'run' in line[:line.index(':')]
            block_spans.append((idx, indent, is_run))

    in_block = {}
    for idx, indent, is_run in block_spans:
        end = idx + 1
        while end < len(lines):
            ln = lines[end]
            stripped_ln = ln.rstrip('\r')
            if stripped_ln.strip() == '':
                end += 1
                continue
            cur_indent = len(stripped_ln) - len(stripped_ln.lstrip())
            if cur_indent <= indent:
                break
            end += 1
        for j in range(idx, end):
            in_block[j] = is_run

    for idx, line in enumerate(lines):
        if idx in in_block and not in_block[idx]:
            continue
        ln = line
        if ln.endswith('\r'):
            ln = ln[:-1]
        if idx in in_block:
            regions.extend(ps1_style_regions(ln, offsets[idx]))
        else:
            regions.extend(yaml_comment_regions(ln, offsets[idx]))
    return regions


def yaml_comment_regions(line, offset):
    regions = []
    quote = None
    i = 0
    n = len(line)
    while i < n:
        ch = line[i]
        if quote == "'":
            if ch == "'":
                quote = None
            i += 1
            continue
        if quote == '"':
            if ch == '"':
                quote = None
            i += 1
            continue
        if ch == "'" or ch == '"':
            quote = ch
            i += 1
            continue
        if ch == '#':
            if i == 0 or line[i - 1] in ' \t':
                regions.append((offset + i, offset + n))
                return regions
            i += 1
            continue
        i += 1
    return regions


def ps1_style_regions(line, offset):
    regions = []
    quote = None
    i = 0
    n = len(line)
    while i < n:
        ch = line[i]
        if quote == "'":
            if ch == "'":
                if line[i + 1:i + 2] == "'":
                    i += 2
                    continue
                quote = None
            i += 1
            continue
        if quote == '"':
            if ch == '`':
                i += 2
                continue
            if ch == '"':
                quote = None
            i += 1
            continue
        if ch == "'":
            quote = "'"
            i += 1
            continue
        if ch == '"':
            quote = '"'
            i += 1
            continue
        if ch == '#':
            if i == 0 or line[i - 1] in ' \t':
                regions.append((offset + i, offset + n))
                return regions
            i += 1
            continue
        i += 1
    return regions


def js_try_string(text, i):
    ch = text[i]
    if ch == '"' or ch == "'":
        return js_skip_string(text, i, ch)
    if ch == '`':
        return js_skip_template(text, i)
    return None


def js_skip_string(text, q, quote):
    i = q + 1
    n = len(text)
    while i < n:
        if text[i] == '\\':
            i += 2
            continue
        if text[i] == quote:
            return i + 1
        i += 1
    return n


def js_skip_template(text, q):
    i = q + 1
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '\\':
            i += 2
            continue
        if ch == '`':
            return i + 1
        if ch == '$' and text[i + 1:i + 2] == '{':
            i = js_skip_hole(text, i + 1)
            continue
        i += 1
    return n


def js_skip_hole(text, i):
    depth = 1
    i += 1
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '{':
            depth += 1
            i += 1
            continue
        if ch == '}':
            depth -= 1
            if depth == 0:
                return i + 1
            i += 1
            continue
        new_i = js_try_string(text, i)
        if new_i is not None:
            i = new_i
            continue
        if ch == '/' and text[i + 1:i + 2] == '/':
            j = text.find('\n', i)
            i = n if j == -1 else j
            continue
        if ch == '/' and text[i + 1:i + 2] == '*':
            j = text.find('*/', i + 2)
            i = n if j == -1 else j + 2
            continue
        i += 1
    return n


def js_regions(text):
    regions = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '/' and text[i + 1:i + 2] == '/':
            j = text.find('\n', i)
            if j == -1:
                j = n
            if j > i and text[j - 1] == '\r':
                j -= 1
            regions.append((i, j))
            i = j
            continue
        if ch == '/' and text[i + 1:i + 2] == '*':
            j = text.find('*/', i + 2)
            if j == -1:
                j = n
            else:
                j += 2
            regions.append((i, j))
            i = j
            continue
        new_i = js_try_string(text, i)
        if new_i is not None:
            i = new_i
            continue
        i += 1
    return regions


def css_regions(text):
    regions = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '/' and text[i + 1:i + 2] == '*':
            j = text.find('*/', i + 2)
            if j == -1:
                j = n
            else:
                j += 2
            regions.append((i, j))
            i = j
            continue
        if ch == '"' or ch == "'":
            i = js_skip_string(text, i, ch)
            continue
        i += 1
    return regions


DETECTORS = {
    '.cs': cs_regions,
    '.rs': cs_regions,
    '.xaml': xml_regions,
    '.csproj': xml_regions,
    '.ps1': ps1_regions,
    '.py': py_regions,
    '.yml': yaml_regions,
    '.yaml': yaml_regions,
    '.html': xml_regions,
    '.htm': xml_regions,
    '.js': js_regions,
    '.css': css_regions,
}


def collect_targets(root):
    for p in root.rglob('*'):
        if not p.is_file():
            continue
        parts = set(p.parts)
        if parts & (SKIP_DIRS | EXTRA_SKIP_DIRS):
            continue
        if p.suffix.lower() in TARGET_EXTS:
            yield p


def main():
    root = Path(__file__).resolve().parent.parent
    bad = []
    for p in collect_targets(root):
        ext = p.suffix.lower()
        detector = DETECTORS[ext]
        text = p.open('r', encoding='utf-8', newline='').read()
        regions = detector(text)
        if not regions:
            continue
        lines = text.split('\n')
        for s, e in regions:
            line_no = 1 + text[:s].count('\n')
            snippet = (lines[line_no - 1].strip() if line_no - 1 < len(lines) else '')[:120]
            print(f'{p.relative_to(root)}:{line_no}: {snippet}')
        bad.append(p)
    if bad:
        print()
        print(f'주석이 남아 있는 파일 {len(bad)}개입니다. 주석을 삭제하세요.')
        return 1
    print('주석 없음 — 모두 통과')
    return 0


if __name__ == '__main__':
    sys.exit(main())

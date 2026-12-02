"""The balance editor for data/ (ADR-0002 §6): python tools/balance/server.py, then open http://127.0.0.1:8790

No dependencies beyond Python 3.11. Saving rewrites only the line of each changed value, so the comments,
the order and the blank lines of the TOML files stay as they are. Every change is checked against
data/schema/fields.toml before it is written, and the file is parsed again after; a file that would not
parse is left untouched.
"""
import http.server
import json
import pathlib
import re
import sys
import tomllib
import webbrowser

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import validate  # noqa: E402

HERE = pathlib.Path(__file__).parent
DATA = validate.DATA
PORT = 8790


def tv(v):
    """A value as TOML."""
    if isinstance(v, bool):
        return 'true' if v else 'false'
    if isinstance(v, (int, float)):
        return repr(v)
    if isinstance(v, str):
        return json.dumps(v, ensure_ascii=False)
    if isinstance(v, list):
        return '[' + ', '.join(tv(x) for x in v) + ']'
    raise TypeError(f'cannot write {v!r}')


def value_end(text, i):
    """Index just past the TOML value that starts at text[i] (a string, a list or a bare word)."""
    if text[i] == '"':
        j = i + 1
        while j < len(text) and text[j] != '"':
            j += 2 if text[j] == '\\' else 1
        return j + 1
    if text[i] == '[':
        depth, j, ins = 0, i, False
        while j < len(text):
            c = text[j]
            if ins:
                if c == '\\':
                    j += 1
                elif c == '"':
                    ins = False
            elif c == '"':
                ins = True
            elif c == '[':
                depth += 1
            elif c == ']':
                depth -= 1
                if depth == 0:
                    return j + 1
            j += 1
        return len(text)
    m = re.match(r'[^\s#]+', text[i:])
    return i + (m.end() if m else 0)


def set_line(lines, table, key, value):
    """Set `key` in [table] (table None: the top level, as in locale/*.toml, whose keys are quoted)."""
    start, end = 0, len(lines)
    if table is not None:
        hdr = f'[{table}]'
        try:
            start = next(i for i, l in enumerate(lines) if l.strip() == hdr) + 1
        except StopIteration:
            raise KeyError(f'no [{table}]')
        end = next((i for i in range(start, len(lines)) if lines[i].lstrip().startswith('[')), len(lines))
    name = key if table is not None else json.dumps(key, ensure_ascii=False)
    rx = re.compile(r'^(\s*' + re.escape(name) + r'\s*=\s*)')
    for i in range(start, end):
        m = rx.match(lines[i])
        if m:
            vs = m.end()
            lines[i] = lines[i][:vs] + tv(value) + lines[i][value_end(lines[i], vs):]
            return lines
    # a new field: before the entry's status line, else after its last line
    at = next((i for i in range(start, end) if lines[i].startswith('status =')), None)
    if at is None:
        at = end
        while at > start and not lines[at - 1].strip():
            at -= 1
    lines.insert(at, f'{name} = {tv(value)}')
    return lines


def check_value(path, v, schema):
    s = schema.get(path)
    if s is None:
        return f'{path}: field not in the schema'
    t = s.get('type')
    if t in ('int', 'float'):
        if isinstance(v, bool) or not isinstance(v, (int, float)):
            return f'{path}: {v!r} is not a number'
        if t == 'int' and not float(v).is_integer():
            return f'{path}: {v} must be a whole number'
        if ('min' in s and v < s['min']) or ('max' in s and v > s['max']):
            return f'{path}: {v} outside {s.get("min")}..{s.get("max")}'
    return None


def save(changes):
    """changes: [{file, table, key, value}] -> {saved: [files], errors: [...]}."""
    schema = tomllib.loads((DATA / 'schema' / 'fields.toml').read_text(encoding='utf8'))
    errors, by_file = [], {}
    for c in changes:
        f, table, key, v = c['file'], c.get('table'), c['key'], c['value']
        p = (DATA / f).resolve()
        if DATA.resolve() not in p.parents or p.suffix != '.toml' or f.startswith('schema/'):
            errors.append(f'{f}: not a data file')
            continue
        if key == 'status' and v not in validate.STATUS:
            errors.append(f'{f} [{table}] status: {v}')
            continue
        if '/locale/' not in '/' + f and key not in validate.COMMON:
            path = f'rules.{table}.{key}' if '/rules/' in '/' + f else f'{table.split(".")[0]}.{key}'
            e = check_value(path, v, schema)
            if e:
                errors.append(f'{f} [{table}] {e}')
                continue
        by_file.setdefault(p, []).append((table, key, v))
    saved = []
    for p, edits in by_file.items():
        lines = p.read_text(encoding='utf8').split('\n')
        try:
            for table, key, v in edits:
                lines = set_line(lines, table, key, v)
            new = '\n'.join(lines)
            tomllib.loads(new)
        except (KeyError, TypeError, tomllib.TOMLDecodeError) as e:
            errors.append(f'{p.relative_to(DATA).as_posix()}: not saved ({e})')
            continue
        p.write_text(new, encoding='utf8', newline='\n')
        saved.append(p.relative_to(DATA).as_posix())
    return {'saved': saved, 'errors': errors}


def snapshot():
    files = []
    for p in sorted(DATA.rglob('*.toml')):
        rel = p.relative_to(DATA).as_posix()
        if rel.startswith('schema/'):
            continue
        kind = 'pack' if p.name == 'pack.toml' else 'locale' if '/locale/' in '/' + rel else 'rules' if '/rules/' in '/' + rel else 'entries'
        files.append({'path': rel, 'kind': kind, 'doc': tomllib.loads(p.read_text(encoding='utf8'))})
    return {'files': files, 'schema': tomllib.loads((DATA / 'schema' / 'fields.toml').read_text(encoding='utf8'))}


class Handler(http.server.BaseHTTPRequestHandler):
    def _send(self, code, body, ctype='application/json; charset=utf-8'):
        data = body if isinstance(body, bytes) else json.dumps(body, ensure_ascii=False).encode('utf8')
        self.send_response(code)
        self.send_header('Content-Type', ctype)
        self.send_header('Cache-Control', 'no-store')
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path in ('/', '/index.html'):
            self._send(200, (HERE / 'index.html').read_bytes(), 'text/html; charset=utf-8')
        elif self.path == '/api/data':
            self._send(200, snapshot())
        elif self.path == '/api/check':
            self._send(200, validate.check())
        else:
            self._send(404, {'error': 'not found'})

    def do_POST(self):
        if self.path != '/api/save':
            return self._send(404, {'error': 'not found'})
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])).decode('utf8'))
        self._send(200, save(body.get('changes', [])))

    def log_message(self, fmt, *args):
        pass


if __name__ == '__main__':
    srv = http.server.ThreadingHTTPServer(('127.0.0.1', PORT), Handler)
    url = f'http://127.0.0.1:{PORT}'
    print(f'Editor dei dati: {url}  (Ctrl+C per chiudere)')
    if '--no-browser' not in sys.argv:
        webbrowser.open(url)
    srv.serve_forever()

"""Check every pack in data/ against data/schema/fields.toml (ADR-0002 §4).

Loads the packs in dependency order, merges them entry by entry and field by field, then reports unknown
fields, wrong types, values outside the limits, references to entries that do not exist and missing texts.
    python tools/balance/validate.py            # exit 1 on errors
The editor (server.py) calls check() for its "Prova" button.
"""
import pathlib
import sys
import tomllib

DATA = pathlib.Path(__file__).resolve().parents[2] / 'data'
STATUS = {'draft', 'tested', 'balanced'}
COMMON = {'status', 'source', 'removed', 'replaces'}
# (kind, field) -> kind of entry it names (a list names one per item; a list of lists too)
REFS = {
    ('unit', 'weapon'): 'weapon', ('unit', 'coax'): 'weapon', ('unit', 'armour'): 'armour',
    ('job', 'unit'): 'unit', ('job', 'next'): 'job', ('hull', 'weapon'): 'weapon', ('hull', 'kit'): 'unit',
    ('hull', 'armour'): 'armour', ('faction', 'figure'): 'unit', ('system', 'look'): 'module', ('system', 'module'): 'module',
    ('obstacle', 'armour'): 'armour',
}
TYPES = {'int': (int,), 'float': (int, float), 'bool': (bool,), 'string': (str,), 'list': (list,), 'table': (dict,)}


def packs():
    """Pack folders in load order: base first, then the others after what they depend on."""
    found = {}
    for p in sorted(DATA.iterdir()):
        if (p / 'pack.toml').exists():
            meta = tomllib.loads((p / 'pack.toml').read_text(encoding='utf8'))
            found[meta.get('id', p.name)] = (p, meta)
    order, seen = [], set()

    def visit(pid, chain=()):
        if pid in seen:
            return
        if pid in chain:
            raise ValueError(f'packs depend on each other in a ring: {" -> ".join(chain + (pid,))}')
        for d in found[pid][1].get('depends', []):
            if d not in found:
                raise ValueError(f'pack {pid} needs pack {d}, which is not in data/')
            visit(d, chain + (pid,))
        seen.add(pid)
        order.append(pid)
    for pid in (['base'] if 'base' in found else []) + sorted(found):
        visit(pid)
    return [(pid, found[pid][0], found[pid][1]) for pid in order]


def load():
    """(entries {kind: {id: fields}}, rules {area: {key: value}}, texts {key: text}, where {(kind, id): file}, errors)."""
    entries, rules, texts, where, errors = {}, {}, {}, {}, []
    for pid, folder, meta in packs():
        for f in sorted(folder.rglob('*.toml')):
            rel = f.relative_to(DATA).as_posix()
            if f.name == 'pack.toml':
                continue
            try:
                doc = tomllib.loads(f.read_text(encoding='utf8'))
            except tomllib.TOMLDecodeError as e:
                errors.append(f'{rel}: not valid TOML: {e}')
                continue
            if '/locale/' in '/' + rel:
                texts.update(doc)
            elif '/rules/' in '/' + rel:
                for area, keys in doc.items():
                    rules.setdefault(area, {}).update(keys)
            else:
                for kind, items in doc.items():
                    for eid, fields in items.items():
                        if not isinstance(fields, dict):
                            errors.append(f'{rel}: [{kind}.{eid}] is not a table')
                            continue
                        if fields.get('removed'):
                            entries.setdefault(kind, {}).pop(eid, None)
                            continue
                        old = entries.setdefault(kind, {}).get(eid)
                        entries[kind][eid] = {**old, **fields} if old else dict(fields)
                        where[(kind, eid)] = rel
    return entries, rules, texts, where, errors


def check():
    """{'errors': [...], 'warnings': [...], 'counts': {...}}."""
    schema = tomllib.loads((DATA / 'schema' / 'fields.toml').read_text(encoding='utf8'))
    try:
        entries, rules, texts, where, errors = load()
    except ValueError as e:
        return {'errors': [str(e)], 'warnings': [], 'counts': {}}
    warnings = []

    def value_ok(path, v, at):
        s = schema.get(path)
        if s is None:
            errors.append(f'{at}: field not in the schema ({path})')
            return
        t = s.get('type', 'float')
        if t in TYPES and (not isinstance(v, TYPES[t]) or (t in ('int', 'float') and isinstance(v, bool))):
            errors.append(f'{at}: {v!r} is not a {t}')
            return
        if t in ('int', 'float'):
            if 'min' in s and v < s['min']:
                errors.append(f'{at}: {v} is below the minimum {s["min"]}')
            if 'max' in s and v > s['max']:
                errors.append(f'{at}: {v} is above the maximum {s["max"]}')

    def flat(v):
        for x in (v if isinstance(v, list) else [v]):
            yield from (flat(x) if isinstance(x, list) else [x])

    for kind, items in entries.items():
        for eid, fields in items.items():
            at0 = f'{where.get((kind, eid), "?")} [{kind}.{eid}]'
            for k, v in fields.items():
                at = f'{at0} {k}'
                if k in COMMON:
                    if k == 'status' and v not in STATUS:
                        errors.append(f'{at}: status must be draft, tested or balanced')
                    continue
                value_ok(f'{kind}.{k}', v, at)
                target = REFS.get((kind, k))
                for x in (flat(v) if target else []):
                    if x not in entries.get(target, {}):
                        errors.append(f'{at}: "{x}" is not a {target} (no [{target}.{x}])')
            if 'status' not in fields:
                warnings.append(f'{at0}: no status')
            named = kind in ('unit', 'weapon', 'system', 'hull', 'faction', 'round') and not eid.startswith('horde_')
            if named and f'{kind}.{eid}.name' not in texts:
                warnings.append(f'{at0}: no name in locale ("{kind}.{eid}.name")')
    for area, keys in rules.items():
        for k, v in keys.items():
            value_ok(f'rules.{area}.{k}', v, f'rules/{area}.toml {k}')
    counts = {kind: len(items) for kind, items in entries.items()}
    counts['rules'] = sum(len(k) for k in rules.values())
    counts['texts'] = len(texts)
    return {'errors': errors, 'warnings': warnings, 'counts': counts}


if __name__ == '__main__':
    r = check()
    for w in r['warnings']:
        print('warning:', w)
    for e in r['errors']:
        print('ERROR:', e)
    print('counts:', ', '.join(f'{k} {v}' for k, v in r['counts'].items()))
    print(f'{len(r["errors"])} errors, {len(r["warnings"])} warnings')
    sys.exit(1 if r['errors'] else 0)

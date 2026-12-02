"""Turn the JS prototype's snapshot into data/base/ (ADR-0002, step D1).

Inputs: js_snapshot_d96207a.json (made by extract_from_js.js in the browser) and the prototype's
config.js, read for its sections, order and comments. Output: data/base/*.toml, data/base/rules/*.toml,
data/base/locale/it.toml, data/schema/fields.toml and data/EXTRACTION.md.

A config.js key that an entry reads moves into that entry, unless code outside the entry tables reads it
too: then it stays a rule and EXTRACTION.md names it. Run it once; after that data/ is the source.
    python tools/balance/extract_from_js.py
"""
import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
JS = ROOT / 'prototypes' / 'rustline-commander'
DATA = ROOT / 'data'
SRC = 'JS @d96207a'
SNAP = json.loads((pathlib.Path(__file__).parent / 'js_snapshot_d96207a.json').read_text(encoding='utf8'))

# ---- config.js: sections, keys, comments -------------------------------------------------------------
AREAS = [  # config.js section header (start) -> rules area
    ('Core: seed', 'core'), ('World: map', 'world'), ("Iteration 138, the director's building", 'world'),
    ('Camera and orders', 'camera'), ('Fog, sight', 'sight'), ('Command tank: hull', 'tank'),
    ('Command tank: turret', 'tank'), ('Command vehicle hulls', 'tank'), ('Radio', 'tank'),
    ('Main weapons, coax', 'tank_weapons'), ('Advanced systems', 'upgrades'), ('The 9 standard', 'upgrades'),
    ('Friendly soldiers', 'soldiers'), ('Experience and ranks', 'progression'), ('Soldier trades', 'jobs'),
    ('Squads, orders', 'squads'), ('Friendly vehicles', 'vehicles'), ('Damage types', 'damage'), ('Fire (', 'fire'),
    ('Directional armour', 'damage'), ("The Horde's band AI", 'ai'), ('The Horde: enemies', 'horde'),
    ('Tactics:', 'tactics'), ('Campaign, waves', 'campaign'), ('Factions (', 'factions'),
    ('Economy and barracks', 'economy'), ('Effects (', 'effects'),
]
RX = re.compile(r'^\s*(\w+):\s*\{\s*value:\s*([^,]+),\s*min:\s*([^,]+),\s*max:\s*([^,]+),\s*step:\s*([^ }]+)\s*\},?\s*(?://\s*(.*))?$')


def read_config():
    """[(area, [('head', text) | ('key', name, comment) | ('note', text)])], in file order."""
    out, cur = [], None
    for line in (JS / 'config.js').read_text(encoding='utf8').split('\n'):
        s = line.strip()
        m = re.match(r'^// ---- (.*) ----$', s)
        if m:
            area = next((a for h, a in AREAS if m.group(1).startswith(h)), None)
            assert area, m.group(1)
            if not out or out[-1][0] != area:
                out.append((area, []))
            cur = out[-1][1]
            cur.append(('head', m.group(1)))
            continue
        if cur is None:
            continue
        m = RX.match(line)
        if m:
            cur.append(('key', m.group(1), (m.group(6) or '').strip()))
        elif s.startswith('//'):
            cur.append(('note', s[2:].strip()))
    return out


CONFIG = SNAP['config']
SECTIONS = read_config()

# ---- where is a key read outside the entry tables? -----------------------------------------------------
ENTRY_SRC = {  # file -> line ranges that build entries (a read there is the entry's own)
    'js/systems/units.js': [(9, 49)], 'js/loadout.js': [(21, 36), (100, 100), (151, 151), (176, 176)],
    'js/systems/entities.js': [(56, 83)], 'js/content/base/raiders.js': [(1, 99999)],
    'js/content/base/enemies.js': [(1, 99999)], 'js/systems/horde.js': [(36, 39)],
}
_SOURCES = {p.relative_to(JS).as_posix(): p.read_text(encoding='utf8').split('\n')
            for p in (JS / 'js').rglob('*.js')}
_SOURCES['index.html'] = (JS / 'index.html').read_text(encoding='utf8').split('\n')


def readers_elsewhere(key):
    """Files that read `key` outside the entry tables."""
    rx = re.compile(r'\b' + re.escape(key) + r'\b')
    found = set()
    for f, lines in _SOURCES.items():
        for i, line in enumerate(lines, 1):
            if rx.search(line) and not any(a <= i <= b for a, b in ENTRY_SRC.get(f, [])):
                found.add(f)
    return sorted(found)


# keys read by an entry that are formulas for every unit, not one unit's number: always rules
SHARED = {'tier_scale', 'rank_hp', 'rank_speed', 'rank_acc', 'rank_rate', 'raider_acc'}

# ---- TOML writing ----------------------------------------------------------------------------------------


def tv(v):
    """A TOML value."""
    if isinstance(v, bool):
        return 'true' if v else 'false'
    if isinstance(v, (int, float)):
        return repr(v)
    if isinstance(v, str):
        return json.dumps(v, ensure_ascii=False)
    if isinstance(v, list):
        return '[' + ', '.join(tv(x) for x in v) + ']'
    if isinstance(v, dict):
        return '{ ' + ', '.join(f'{k} = {tv(x)}' for k, x in v.items()) + ' }'
    if v is None:
        return '""'
    raise TypeError(v)


def snake(k):
    return re.sub(r'(?<!^)([A-Z])', r'_\1', k).lower()


HEADER = ('# Rustline Commander - game data (ADR-0002). Edit by hand or with tools/balance/ (python tools/balance/server.py).\n'
          '# Units are in the field names: _m metres, _s seconds, _deg degrees, _mm millimetres, _mps metres a second, _k a multiplier.\n')

LOCALE = {}      # 'unit.rifle.name' -> text
SCHEMA = {}      # 'weapon.range_m' -> {type, min, max, step, desc}
MOVED = {}       # config key -> 'weapon.rifle.range_m'
KEPT = {}        # config key -> (entry field, [files])
DERIVED = []     # (entry field, value, [keys]) values computed in code from several keys
SEEN = {}        # schema path -> every number written under it


def schema(path, value, desc, key=None):
    """Note a field in the schema; a field fed by a config key takes (and widens to) its limits."""
    c = CONFIG.get(key) if key else None
    c = c if isinstance(c, dict) else None
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        SEEN.setdefault(path, []).append(value)
    if path in SCHEMA:
        s = SCHEMA[path]
        if c:
            s['min'] = min(s.get('min', c['min']), c['min'])
            s['max'] = max(s.get('max', c['max']), c['max'])
            s.setdefault('step', c['step'])
        return
    integral = isinstance(value, int) and (not c or float(c['step']).is_integer()) and path.startswith('rules.')
    t = ('bool' if isinstance(value, bool) else 'int' if integral else 'float' if isinstance(value, (int, float))
         else 'string' if isinstance(value, str) else 'list' if isinstance(value, list) else 'table')
    s = {'type': t, 'desc': desc}
    if c:
        s.update(min=c['min'], max=c['max'], step=c['step'])
    SCHEMA[path] = s


TEXT_FIELDS = {'name', 'short', 'desc', 'sign', 'place', 'death_say'}


def write(path, blocks, intro):
    p = DATA / 'base' / path
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(HEADER + intro + '\n' + '\n'.join(blocks), encoding='utf8', newline='\n')


def entry_block(kind, eid, fields, comment=None):
    """One [kind.id] table. `fields`: [(name, value, source key or None, description)]."""
    lines = [f'[{kind}.{eid}]']
    if comment:
        lines.insert(0, f'# {comment}')
    for name, value, key, desc in fields:
        if value is None:
            continue
        if name in TEXT_FIELDS and isinstance(value, (str, list)):
            LOCALE[f'{kind}.{eid}.{name}'] = ' '.join(value) if isinstance(value, list) else value
            continue
        src = f'  # {key}' if key else ''
        lines.append(f'{name} = {tv(value)}{src}')
        schema(f'{kind}.{name}', value, desc, key)
    lines += ['status = "tested"', f'source = "{SRC}"', '']
    return '\n'.join(lines)


def claim(key, field):
    """An entry took config key `key` into `field`: move it, or keep it as a rule when other code reads it."""
    if key not in CONFIG or not isinstance(CONFIG[key], dict) or key in SHARED:
        return
    others = readers_elsewhere(key)
    if others:
        KEPT.setdefault(key, (field, others))
    else:
        MOVED.setdefault(key, field)


def from_reads(kind, eid, field, value, reads):
    """The source key of a value when it is one key read as is; else None (derived)."""
    reads = [r for r in reads if r not in SHARED]
    direct = [r for r in reads if isinstance(CONFIG.get(r), dict) and CONFIG[r]['value'] == value]
    if len(direct) == 1:
        claim(direct[0], f'{kind}.{eid}.{field}')
        return direct[0]
    if reads:
        for r in reads:
            claim(r, f'{kind}.{eid}.{field}')
        DERIVED.append((f'{kind}.{eid}.{field}', value, reads))
    return None


# ---- weapons -----------------------------------------------------------------------------------------------
W_FIELDS = {  # js name -> (toml name, description); None: dropped
    'kind': ('kind', 'what it fires: bullet, rpg, shell, ap, bite, flame, rail, laser, howitzer, salvo...'),
    'dtype': ('damage_type', 'damage type (js/damage.js): he, ap, heat, frag, inc'),
    'range': ('range_m', 'longest range'), 'min': ('min_range_m', 'shortest range (indirect fire)'),
    'dmg': ('damage', 'damage a hit (a flamer or a laser: a second)'),
    'rate': ('interval_s', 'seconds between shots'), 'reload': ('reload_s', 'seconds to reload'),
    'acc': ('accuracy', 'chance to hit at mid range, 0-1'), 'blast': ('blast_m', 'blast radius'),
    'pen': ('pen_mm', 'armour it goes through at range 0'), 'spreadK': ('spread_k', 'shot spread against the base gun'),
    'barrel': ('barrel_m', 'barrel length (the model and the muzzle)'), 'ammo': ('ammo', 'rounds carried (0: unlimited)'),
    'weight': ('weight_k', 'weight on the hull: slows it'), 'moveK': ('move_k', 'accuracy kept on the move'),
    'speedK': ('speed_k', 'hull speed with it mounted'), 'snd': ('sound', 'sound id'),
    'chip': ('chip_k', 'damage to cover and walls'), 'arc': ('arc_deg', 'arc of fire on a tripod'),
    'turn': ('turn_dps', 'how fast the gunner swings it'), 'heavy': ('heavy', 'a heavy round: hurts light vehicles'),
    'move': ('fires_moving', 'fires while it moves'), 'noVeh': ('no_vehicles', 'cannot hurt vehicles'),
    'cost': ('cost', 'price in scrap'), 'id': None,
}


TOKENS = {  # a weapon field -> words in the names of the config keys that can feed it
    'damage': ('damage', 'dps'), 'range_m': ('range',), 'interval_s': ('rate', 'reload', 'ripple'),
    'reload_s': ('reload', 'ripple', 'how_l1'), 'accuracy': ('acc',), 'pen_mm': ('pen',), 'blast_m': ('blast',),
    'ammo': ('ammo',), 'weight_k': ('weight',), 'move_k': ('move',), 'speed_k': ('speed',), 'min_range_m': ('min', 'how_l2'),
    'arc_deg': ('arc',), 'turn_dps': ('turn',), 'cost': ('cost',),
}


def field_reads(name, reads):
    """The keys among a weapon's reads that can feed field `name`, by their names (plus any *_k multiplier)."""
    words = TOKENS.get(name, ())
    hits = [r for r in reads if any(w in r for w in words)]
    others = {w for k, ws in TOKENS.items() if k != name for w in ws} - set(words)
    mult = [r for r in reads if r.endswith('_k') and r not in hits and '_g_' not in r and not any(w in r for w in others)]
    return hits + mult if hits else []


def weapon_fields(f, reads, eid):
    out = []
    for k, v in f.items():
        if k in TEXT_FIELDS:
            out.append((k, v, None, 'text (locale)'))
            continue
        spec = W_FIELDS[k] if k in W_FIELDS else (snake(k), 'TODO: describe')
        if not spec:
            continue
        name, desc = spec
        num = isinstance(v, (int, float)) and not isinstance(v, bool)
        key = from_reads('weapon', eid, name, v, field_reads(name, reads)) if num else None
        out.append((name, v, key, desc))
    return out


def weapons():
    blocks = []
    for eid, w in SNAP['weapons'].items():
        mount = 'horde' if eid.startswith('horde_') else 'vehicle' if eid in ('ltgun', 'ltcoax', 'hmg', 'tdgun', 'jeepmg') else 'infantry'
        fields = [('mount', mount, None, 'who carries it: infantry, vehicle, tank, horde')]
        # each value gets the keys read by the whole weapon; only an exact single match is its source
        fields += weapon_fields(dict(w['fields'] or {}), w['reads'].get('*', []), eid)
        blocks.append(entry_block('weapon', eid, fields))
    for eid, w in SNAP['tank_weapons'].items():
        wid = 'tank_coax' if eid == 'coax' else eid
        fields = [('mount', 'tank', None, 'who carries it: infantry, vehicle, tank, horde')]
        fields += weapon_fields(dict(w['fields']), w['reads'].get('*', []) + w['reads'].get('cost', []), wid)
        blocks.append(entry_block('weapon', wid, fields))
    write('weapons.toml', blocks, "# Every weapon: our soldiers', our vehicles', the command tank's main guns and the Horde's.\n")


# ---- units ---------------------------------------------------------------------------------------------------
ENEMY_FIELDS = {  # an enemy table's own fields -> (toml name, description)
    'turret': ('turret_dps', 'turret turn speed, degrees a second'), 'eye': ('eye_m', 'height it sees from'),
    'alignTol': ('align_tol', 'how close the turret must be to the target to fire (radians)'),
    'hullTurnMove': ('hull_turn_move_deg', 'it drives on while the hull is off its course by less than this'),
    'muzzle': ('muzzle_m', 'the gun muzzle: [forward, up]'), 'deathSay': ('death_say', 'text'),
    'tally': ('tally', 'campaign counter its kills add to'), 'close': ('close_m', 'it closes to this distance'),
    'standoff': ('standoff_m', 'it keeps this far from its target'),
}


def units():
    blocks = []
    for eid, u in SNAP['units'].items():
        f, r = u['fields'], u['reads']
        team = {0: 'ours', 1: 'horde'}.get(f.get('team'), 'neutral')
        fields = [('team', team, None, 'ours, horde or neutral'), ('vehicle', bool(f.get('veh')), None, 'a vehicle (armour, no cover)')]
        fields += [(t, f[t], None, 'text') for t in ('name', 'short') if t in f]
        if f.get('rad'):
            fields.append(('radius_m', f['rad'], None, 'collision radius'))
        if f.get('w'):
            wid = f['w'] if f['w'] in SNAP['weapons'] else 'horde_' + f['w']
            fields.append(('weapon', wid, None, 'weapon id (weapons.toml)'))
        if f.get('coax'):
            fields.append(('coax', f['coax'], None, 'second weapon id'))
        if eid in SNAP['armour']:
            fields.append(('armour', eid, None, 'armour id (armour.toml)'))
        if isinstance(f.get('cost'), str) and f['cost'] in CONFIG:
            key = f['cost']
            fields.append(('cost', CONFIG[key]['value'], key, 'price in scrap at the barracks'))
            claim(key, f'unit.{eid}.cost')
        for k, name, desc in (('hp', 'hp', 'health at tier 1, rank 0'), ('speed', 'speed_mps', 'top speed')):
            if isinstance(f.get(k), (int, float)) and eid != 'tank':  # the command tank's numbers: rules/tank.toml
                fields.append((name, f[k], from_reads('unit', eid, name, f[k], r.get(k, [])), desc))
        en = u.get('enemy')
        if en:
            ef = en['fields']
            if not f.get('rad') and ef.get('rad'):
                fields.insert(3, ('radius_m', ef['rad'], None, 'collision radius'))
            traits = [snake(k) for k, v in ef.items() if v is True and k != 'veh']
            if traits:
                fields.append(('traits', traits, None, 'capabilities the rules read (charge, beast, ...)'))
            for k, v in ef.items():
                if k in ('name', 'short', 'w', 'speed', 'hp', 'hpOf', 'rad') or isinstance(v, bool):
                    continue
                if isinstance(v, (int, float, str, list)):
                    name, desc = ENEMY_FIELDS.get(k, (snake(k), 'TODO: describe'))
                    num = isinstance(v, (int, float))
                    fields.append((name, v, from_reads('unit', eid, name, v, en['reads'].get(k, [])) if num else None, desc))
            hooks = [h for h in en['hooks'] if h not in ('model', 'hpOf')]
            if hooks:
                fields.append(('code_hooks', hooks, None, 'JS behaviour functions to port as code keyed to traits'))
        blocks.append(entry_block('unit', eid, fields))
    write('units.toml', blocks, "# Every unit: our soldiers and vehicles, the Horde's men, beasts and vehicles, the depot, civilians.\n")


# ---- rounds, armour, jobs ----------------------------------------------------------------------------------
def rounds():
    blocks = []
    for eid, s in SNAP['rounds'].items():
        f = s['fields']
        fields = [(k, v, None, 'text') for k, v in f.items() if k in TEXT_FIELDS]
        fields.append(('damage_type', f.get('dtype'), None, 'damage type (js/damage.js)'))
        if 'cost' in f:
            fields.append(('cost', f['cost'], from_reads('round', eid, 'cost', f['cost'], s['reads'].get('cost', [])), 'price of one round'))
        blocks.append(entry_block('round', eid, fields))
    write('rounds.toml', blocks, "# The command tank's rounds. Their effect by damage type: rules/damage.toml.\n")


def armour():
    blocks = []
    faces = {'f': 'front', 's': 'side', 'r': 'rear', 't': 'top', 'b': 'bottom'}
    for eid, a in SNAP['armour'].items():
        fields = []
        for part, pname in (('h', 'hull'), ('t', 'turret')):
            if a.get(part):
                for fk, fname in faces.items():
                    if fk in a[part]:
                        fields.append((f'{pname}_{fname}', a[part][fk], None, f'{pname} {fname} plate: [mm, slope in degrees from the vertical]'))
        fields.append(('hull_height_m', a.get('H'), None, 'hull height (where a hit strikes the turret)'))
        blocks.append(entry_block('armour', eid, fields))
    write('armour.toml', blocks, '# Plates per vehicle, [mm, slope deg]; no turret_* lines: no turret. Scaled by rules.damage.arm_scale.\n'
          '# Rule: design/armour-model.md. Our hulls by id (apc, light, mbt), the rest by unit id.\n')


def jobs():
    blocks = []
    for eid, j in SNAP['jobs'].items():
        fields = [('unit', eid, None, 'the unit a soldier of this job becomes'), ('stage', j['stage'], None, '0 recruit, 1 job, 2 specialisation'),
                  ('next', j['next'], None, 'jobs it can train into')]
        blocks.append(entry_block('job', eid, fields))
    write('jobs.toml', blocks, '# Soldier jobs and the tree between them. XP gates: rank.*.xp and rules.progression.spec_level.\n')


# ---- upgrades, factions, progression -----------------------------------------------------------------------
SLOT = {'f': 'front', 's': 'side', 'd': 'drive', 't': 'turret', 'c': 'cannon', 'g': 'gun', 'r': 'radio', 'b': 'bay'}


def upgrades():
    blocks = []
    for eid, h in SNAP['hulls'].items():
        f = h['fields']
        fields = [(k, f[k], None, 'text') for k in ('name', 'short', 'desc') if k in f]
        fields += [('weapon', f.get('weapon'), None, 'main weapon id at the start'), ('slots', f.get('slots'), None, 'advanced system slots'),
                   ('weight_k', f.get('weightK'), None, "how much a weapon's weight slows it"), ('radius_m', f.get('rad'), None, 'collision radius'),
                   ('kit', f.get('kit'), None, 'soldiers it starts with (unit ids)'), ('armour', eid, None, 'armour id')]
        blocks.append(entry_block('hull', eid, fields, comment="the command vehicle's hulls; their multipliers on the tank: rules/tank.toml"))
    for eid, s in SNAP['std_systems'].items():
        f = s['fields']
        fields = [(k, f[k], None, 'text') for k in ('name', 'short', 'desc') if k in f]
        fields += [('kind', 'standard', None, 'standard (levels 1-3, the workshop) or advanced (a slot)'), ('icon', f.get('icon'), None, 'icon id'),
                   ('look', f.get('look'), None, 'module ids shown at each level')]
        blocks.append(entry_block('system', eid, fields))
    for eid, s in SNAP['systems'].items():
        f = s['fields']
        fields = [(k, f[k], None, 'text') for k in ('name', 'short', 'desc') if k in f]
        fields.append(('kind', 'advanced', None, 'standard or advanced'))
        for k, v in f.items():
            if k in TEXT_FIELDS:
                continue
            name = {'cd': 'cooldown_s', 'look': 'module'}.get(k, snake(k))
            num = isinstance(v, (int, float)) and not isinstance(v, bool)
            key = from_reads('system', eid, name, v, s['reads'].get(k, [])) if num else None
            desc = {'cost': 'price in scrap', 'active': 'used with a key, with a cooldown', 'cooldown_s': 'seconds before it can be used again', 'module': 'module id shown on the hull'}.get(name, 'TODO: describe')
            fields.append((name, v, key, desc))
        blocks.append(entry_block('system', eid, fields))
    for eid, m in SNAP['modules'].items():
        fields = [('name', m['fields'].get('name'), None, 'text'), ('slot', SLOT.get(eid[0], 'other'), None, 'where it sits on the hull')]
        blocks.append(entry_block('module', eid, fields))
    write('upgrades.toml', blocks, '# Hulls, systems (standard by level, advanced in a slot) and the visible modules.\n'
          '# Level numbers of the standard systems: rules/upgrades.toml.\n')


def factions():
    blocks = []
    for eid, fa in SNAP['factions'].items():
        f = fa['fields']
        fields = [(k, v, None, 'text') for k, v in f.items() if k in TEXT_FIELDS]
        fields += [('colour', f.get('col'), None, 'colour on the map'), ('figure', f.get('fig'), None, 'unit id that stands for it')]
        blocks.append(entry_block('faction', eid, fields))
    for eid, d in SNAP['doctrines'].items():
        f = d['fields']
        fields = [('name', f.get('name'), None, 'text'), ('quality_min', f.get('min'), None, 'lowest band quality (1-5)'),
                  ('quality_max', f.get('max'), None, 'highest band quality (1-5)'), ('k', f.get('k'), None, 'TODO: describe')]
        blocks.append(entry_block('doctrine', eid, fields))
    for eid, fo in SNAP['formations'].items():
        f = fo['fields']
        fields = [(k, v, None, 'text') for k, v in f.items() if k in TEXT_FIELDS] + [('colour', f.get('col'), None, 'colour of its badge')]
        blocks.append(entry_block('formation', eid, fields))
    write('factions.toml', blocks, "# Factions met on the road, the Horde's doctrines (band quality) and our squads' formations.\n")


def progression():
    blocks = []
    names = {1: 'Esperto', 2: 'Veterano', 3: 'Elite'}
    for n in (1, 2, 3):
        key = f'rank_xp_{n}'
        blocks.append(entry_block('rank', str(n), [('name', names[n], None, 'text'), ('xp', CONFIG[key]['value'], key, 'XP to reach this rank')]))
        MOVED[key] = f'rank.{n}.xp'
    for n, train in SNAP['q_train'].items():
        fq = SNAP['foe_q'][int(n)] if int(n) < len(SNAP['foe_q']) else ''
        blocks.append(entry_block('quality', n, [('name', fq or None, None, 'text'),
                                                 ('training', train, None, "training of the band's men: rabble, raider, regular, elite")]))
    write('progression.toml', blocks, "# Our soldiers' ranks and the Horde bands' qualities. Bonuses per rank: rules/progression.toml (rank_*).\n")


# ---- rules, locale, schema, pack, report ---------------------------------------------------------------------
def rules():
    by_area = {}
    for area, items in SECTIONS:
        by_area.setdefault(area, []).extend(items)
    for area, items in by_area.items():
        lines = [f'# Rules: {area}. From config.js ({SRC}); the keys an entry took are listed in data/EXTRACTION.md.', f'[{area}]']
        for it in items:
            if it[0] == 'head':
                lines.append(f'\n# ---- {it[1]} ----')
            elif it[0] == 'note':
                lines.append(f'# {it[1]}')
            else:
                k = it[1]
                if k in MOVED:
                    continue
                c = CONFIG[k]
                v = c['value'] if isinstance(c, dict) else c
                lines.append(f'{k} = {tv(v)}' + (f'  # {it[2]}' if it[2] else ''))
                schema(f'rules.{area}.{k}', v, it[2] or 'TODO: describe', k)
        write(f'rules/{area}.toml', ['\n'.join(lines) + '\n'], '')
    # the seed is a plain number in config.js, with no limits
    p = DATA / 'base' / 'rules' / 'core.toml'
    p.write_text(p.read_text(encoding='utf8').replace('[core]\n', '[core]\nseed = 0  # every random call reads it; 0 = a new seed each campaign\n', 1), encoding='utf8', newline='\n')
    SCHEMA['rules.core.seed'] = {'type': 'int', 'min': 0, 'max': 2147483647, 'step': 1, 'desc': 'campaign seed; 0 = a new one each campaign'}


# our weapons have no name in the JS (the soldier's job names them); the names the editor and the HUD show
WEAPON_NAMES = {
    'rifle': 'Fucile', 'sniper': 'Fucile di precisione', 'mg': 'Mitragliatrice', 'bazooka': 'Lanciarazzi controcarro',
    'ltgun': 'Cannone del carro leggero', 'ltcoax': 'Mitragliatrice coassiale', 'recruit': 'Fucile della recluta',
    'carbine': 'Carabina', 'scout': "Fucile dell'esploratore", 'pistol': 'Pistola', 'hmg': 'Mitragliatrice pesante',
    'tdgun': 'Cannone del cacciacarri', 'jeepmg': 'Mitragliatrice montata', 'tank_coax': 'Mitragliatrice coassiale del carro',
}


UI = [  # (key, value, min, max, step, meaning) - the layout skeleton of ADR-0002 §7, from the JS HUD (js/hud.js, js/systems/bandai.js)
    ('# ---- Whole interface ----',),
    ('scale', 1.0, 0.5, 2.5, 0.05, 'every panel and text, x (the player sets it in the options)'),
    ('text_px', 13, 9, 24, 1, 'body text size'),
    ('label_px', 12, 8, 20, 1, 'labels over units and panel titles'),
    ('small_px', 10, 7, 16, 1, 'small print: counters, hints'),
    ('# ---- Colours by side and state (one place, so a colour-blind palette is one file) ----',),
    ('colour_ours', '#9fe3a0', None, None, None, 'our units, our tracers'),
    ('colour_horde', '#ff4a3a', None, None, None, 'the Horde'),
    ('colour_warn', '#ffd36a', None, None, None, 'warnings, the cage, a band that suspects'),
    ('colour_pinned', '#ff9a7a', None, None, None, 'a pinned man on his squad card'),
    ('# ---- Band symbols over the leader (F3 shows more) ----',),
    ('band_symbol_px', 26, 12, 48, 1, 'size of ? and ! over a band leader'),
    ('band_symbol_lift_px', 26, 0, 80, 1, "how far over a leader's head (a man who is not the leader: 16)"),
    ('colour_band_suspicious', '#ffd84a', None, None, None, '? of a band that heard something'),
    ('colour_band_engaged', '#ff4a3a', None, None, None, '! of a band in a fight'),
    ('colour_band_search', '#ff4a3a', None, None, None, '? of a band that lost us'),
    ('colour_band_retreat', '#ffffff', None, None, None, 'arrow of a band that falls back'),
]


def ui():
    lines = ['# Rules: ui. The interface layout (ADR-0002 §7): sizes and colours the presentation reads; it never changes the',
             "# game's rules. Texts are in locale/<language>.toml by key. Grows as the HUD and the menus are ported.", '[ui]']
    for row in UI:
        if len(row) == 1:
            lines.append('\n' + row[0])
            continue
        k, v, lo, hi, step, desc = row
        lines.append(f'{k} = {tv(v)}  # {desc}')
        sch = {'type': 'string' if isinstance(v, str) else 'int' if isinstance(v, int) else 'float', 'desc': desc}
        if lo is not None:
            sch.update(min=lo, max=hi, step=step)
        SCHEMA[f'rules.ui.{k}'] = sch
    write('rules/ui.toml', ['\n'.join(lines) + '\n'], '')


def locale():
    for k, v in WEAPON_NAMES.items():
        LOCALE.setdefault(f'weapon.{k}.name', v)
    lines = ['# Testi del gioco in italiano (ADR-0002 §7): chiave = testo. Il codice usa la chiave, mai il testo.',
             '# Chiavi delle voci: <tipo>.<id>.<campo> (name, short, desc, ...). Interfaccia: ui.<schermata>.<elemento>.', '']
    lines += [f'"{k}" = {tv(LOCALE[k])}' for k in sorted(LOCALE)]
    lines += ['', "# ---- interfaccia (D5: i testi nuovi vanno qui; quelli del JS si spostano quando l'HUD viene portato) ----",
              '"ui.hud.pinned" = "Inchiodati"', '"ui.hud.radio_out" = "Fuori portata radio"', '"ui.band.found_us" = "L\'Orda ci ha trovati"', '']
    p = DATA / 'base' / 'locale' / 'it.toml'
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text('\n'.join(lines), encoding='utf8', newline='\n')


def widen():
    """An entry field's limits cover every value the JS gave it (a hardcoded or derived number may lie outside its key's)."""
    for path, vals in SEEN.items():
        s = SCHEMA[path]
        if s['type'] not in ('int', 'float'):
            continue
        if not all(float(v).is_integer() for v in vals) and s['type'] == 'int':
            s['type'] = 'float'
        if 'min' in s:
            s['min'] = min(s['min'], *vals)
            s['max'] = max(s['max'], *vals)
        elif not path.startswith('rules.'):
            lo, hi = min(vals), max(vals)
            s['min'] = 0 if lo >= 0 else lo
            s['max'] = max(hi * 2, 1) if hi > 0 else 1


def schema_file():
    widen()
    lines = ['# Schema of every field in data/ (ADR-0002 §4): type, unit (in the name), min, max, step, meaning.',
             '# The game rejects a value outside it; tools/balance/ uses the same limits. Entry fields: ["<kind>.<field>"];',
             '# rules: ["rules.<area>.<key>"]. A pack may add fields only with a schema line of its own.',
             '# Every entry also has: status (draft, tested, balanced), source (where the number comes from), removed, replaces.', '']
    for path in sorted(SCHEMA):
        s = SCHEMA[path]
        lines.append(f'["{path}"]')
        lines += [f'{k} = {tv(s[k])}' for k in ('type', 'min', 'max', 'step', 'desc') if s.get(k) is not None]
        lines.append('')
    p = DATA / 'schema' / 'fields.toml'
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text('\n'.join(lines), encoding='utf8', newline='\n')


def pack():
    (DATA / 'base' / 'pack.toml').write_text(
        '# The base game: a pack like any expansion (ADR-0002 §3).\n'
        'id = "base"\nname = "Rustline Commander"\nversion = "0.1.0"\nschema = 1\ndepends = []\n'
        'files = ["units.toml", "weapons.toml", "rounds.toml", "armour.toml", "progression.toml", "jobs.toml", "upgrades.toml", "factions.toml"]\n'
        'rules = "rules"\nlocale = "locale"\n', encoding='utf8', newline='\n')


def report():
    rust = (ROOT / 'config' / 'game.toml').read_text(encoding='utf8') if (ROOT / 'config' / 'game.toml').exists() else ''
    L = ['# Estrazione dei dati dal JS (ADR-0002, D1)', '',
         'Fotografia del prototipo JS al commit `d96207a`, presa dal gioco in esecuzione (`tools/balance/extract_from_js.js`,',
         'che registra quali chiavi di `config.js` legge ogni valore) e convertita da `tools/balance/extract_from_js.py`.',
         'Da qui in avanti la fonte è `data/`: il JS è congelato e non legge questi file.', '', "## Cosa c'è", '']
    for f in sorted((DATA / 'base').rglob('*.toml')):
        rel = f.relative_to(DATA).as_posix()
        txt = f.read_text(encoding='utf8')
        if '/rules/' in '/' + rel or 'locale' in rel or f.name == 'pack.toml':
            n, what = len(re.findall(r'^"?[a-z_0-9.]+"? = ', txt, re.M)), 'valori'
        else:
            n, what = len(re.findall(r'^\[[a-z_]+\.[^\]]+\]', txt, re.M)), 'voci'
        L.append(f'- `{rel}`: {n} {what}')
    L += ['', f'Schema: {len(SCHEMA)} campi in `data/schema/fields.toml`. Testi: {len(LOCALE)} in `data/base/locale/it.toml`.', '',
          '## Tutte le voci sono `status = "tested"`', '',
          "Il JS non dice cosa è solo abbozzato. Il direttore segna `draft` le voci abbozzate (nell'editor: la colonna Stato).", '',
          f'## Chiavi di config.js passate in una voce ({len(MOVED)})', '',
          'Non stanno più nelle regole: il numero è nella voce.', '', '| Chiave JS | Ora in |', '|---|---|']
    L += [f'| `{k}` | `{v}` |' for k, v in sorted(MOVED.items())]
    L += ['', f'## Chiavi lette da una voce e anche da altro codice ({len(KEPT)})', '',
          'Restano regole (il loro numero serve anche altrove); la voce ha il suo numero esplicito. Nel porting: decidere se',
          "l'altro codice deve leggere la voce.", '', '| Chiave JS | Voce | Letta anche da |', '|---|---|---|']
    L += [f'| `{k}` | `{f}` | {", ".join(fs)} |' for k, (f, fs) in sorted(KEPT.items())]
    L += ['', f'## Numeri calcolati nel codice JS ({len(DERIVED)})', '',
          'Valori che il JS ricava da più chiavi o con moltiplicatori scritti nel codice (per esempio il fucile della recluta',
          "= gittata del fucile × 0,9). Nella voce c'è il risultato, esplicito.", '', '| Campo | Valore | Da |', '|---|---|---|']
    L += [f'| `{f}` | {v} | {", ".join(f"`{x}`" for x in ks)} |' for f, v, ks in DERIVED]
    hard = [f'`weapon.{k}`: tutti i numeri sono scritti nel codice JS' for k, w in SNAP['weapons'].items() if not w['reads'].get('*')]
    L += ['', '## Numeri scritti nel codice JS, senza chiave', ''] + [f'- {h}' for h in hard] + [
        "- `weapon.*`: `spread_k` e `barrel_m` delle armi del carro, `blast_m` di bazooka, ltgun e tdgun (loadout.js, units.js)",
        '- `system.*.cost`: i sistemi attivi costano `sys_cost` × 1,35; `round.*.cost`: AP, schegge e incendiari `ammo_cost` × 1,4',
        '- le formule (rango, livello, scala dei tier) restano regole: `rules/progression.toml` (`rank_*`), `rules/horde.toml` (`tier_scale`)',
        "- `code_hooks` nelle unità dell'Orda: comportamenti scritti come funzioni JS (cani, kamikaze, mortai...). Nel Rust diventano",
        '  codice legato a una capacità (`traits`), non al nome dell\'unità (ADR-0002 §5).', '',
        '## Confronto con il Rust (`config/game.toml`)', '']
    roles = re.findall(r'^\[\[role\]\][^\[]*?^id\s*=\s*"(\w+)"', rust, re.M | re.S)
    shells = re.findall(r'^\[\[shell\]\][^\[]*?^id\s*=\s*"(\w+)"', rust, re.M | re.S)
    L += [f"- `[[role]]` nel Rust: {', '.join(roles) or 'nessuno trovato'}. In `data/` l'arma è una voce a parte (`unit.<id>.weapon`).",
          f"- `[[shell]]` nel Rust: {', '.join(shells) or 'nessuno trovato'}; in `data/`: `round.*` (he, ap, frag, inc).",
          '- Dove i numeri del Rust e del JS non coincidono vince quello deciso nel porting: il caricatore (D3) li confronta e',
          '  li elenca. Finché il Rust non legge `data/`, `config/game.toml` resta la fonte per i sistemi già portati.', '']
    (DATA / 'EXTRACTION.md').write_text('\n'.join(L), encoding='utf8', newline='\n')


if __name__ == '__main__':
    units(); weapons(); rounds(); armour(); jobs(); upgrades(); factions(); progression()
    rules(); ui(); locale(); schema_file(); pack(); report()
    print(f'moved {len(MOVED)} kept {len(KEPT)} derived {len(DERIVED)} schema {len(SCHEMA)} texts {len(LOCALE)}')

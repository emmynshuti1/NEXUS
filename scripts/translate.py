"""Translates the texts of the interface with a free model, Gemma 4 E4B through llama.cpp, on a machine of GitHub
(see .github/workflows/languages.yml).

  python scripts/translate.py de,sw [part/parts]     languages the model writes well: every text, or those of the screens
  python scripts/translate.py xh,mi check            others: short texts only, each translated back into English and
                                                     kept only when the meaning has survived

  python scripts/translate.py merge folder           puts the results of a run into the folder languages

Only texts without a translation are asked for, so a later run costs little. What is left out stays in English.
"""
import json, re, subprocess, sys, time, urllib.request
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / 'languages'
KEYS = [k for k in (ROOT / 'keys.txt').read_text(encoding='utf8').split('\n') if k]
LIST = [l.split('|') for l in (ROOT / 'list.txt').read_text(encoding='utf8').strip().split('\n')]
NAMES, OWN = {p[0]: p[2] for p in LIST}, {p[0]: p[1] for p in LIST}
# What a short text means. Without it a word such as “free” is anybody's guess.
HINTS = dict(l.split('|') for l in (ROOT / 'hints.txt').read_text(encoding='utf8').strip().split('\n'))
# The most visible words, written with care. They go before what a machine says.
COMMON = [l.split('|') for l in (ROOT / 'common.txt').read_text(encoding='utf8').strip().split('\n')]
LLAMA = 'https://github.com/ggml-org/llama.cpp/releases/download/b13722/llama-b13722-bin-ubuntu-arm64.tar.gz'
GEMMA = 'https://huggingface.co/unsloth/gemma-4-E4B-it-GGUF/resolve/main/gemma-4-E4B-it-Q4_K_M.gguf'
# Everything is translated for these. The others get the texts of the screens, which come first in the list.
WIDE = set('ar bg bn ca cs da de el es et fa fi fil gu he hi hr hu id is it ja kn ko lt lv ml mr nl no pa pl pt ro ru sk sl sr sv sw ta te th tr uk ur vi zh zh-TW zu'.split())
SCREENS = 1900


def number(s):
    h, b = 0x811C9DC5, s.encode('utf-16-le')
    for i in range(0, len(b), 2):
        h = ((h ^ (b[i] | b[i + 1] << 8)) * 0x01000193) & 0xFFFFFFFF
    return f'{h:08x}'


def holes(s):
    return sorted(re.findall(r'\{\w+\}', s))


def small(k):
    """Headings in capital letters are rare in what a model has read, so it sees them in small ones."""
    return k[:1] + k[1:].lower() if k.isupper() and len(k) > 3 and 'NEXUS' not in k and not holes(k) else k


def script(c):
    """The script of a letter, 0 for Latin and signs. See the same in languages.rs."""
    c = ord(c)
    for n, (a, b) in enumerate(((0x370, 0x3FF), (0x400, 0x52F), (0x530, 0x58F), (0x590, 0x5FF), (0x600, 0x8FF), (0x1000, 0x109F), (0x10A0, 0x10FF), (0x1200, 0x139F), (0x1780, 0x17FF), (0x2E80, 0xFAFF)), 1):
        if a <= c <= b:
            return n
    return 100 + c // 0x80 if 0x900 <= c < 0xF00 else 0


def spelled(key, t, lang):
    """Small models slip into a neighbour's script, such as Tamil in the middle of Kannada."""
    own, used = {script(c) for c in OWN[lang] if c.isalpha()}, {script(c) for c in t if c.isalpha()}
    if not used <= {0} | own | {script(c) for c in key if c.isalpha()}:
        return False
    # Without a single letter of its own script it is another language, unless only names such as USB are left.
    return 0 in own or used & own or lang == 'ja' or all(w in key for w in re.findall(r'[A-Za-z]+', t))


def cyrillic(key, t):
    """Serbian is written in both scripts, and one follows from the other. Names, keys and placeholders stay."""
    two = {'lj': 'љ', 'nj': 'њ', 'dž': 'џ'}
    one = dict(zip('abvgdđežzijklmnoprstćufhcčš', 'абвгдђежзијклмнопрстћуфхцчш'))
    stay = set(re.findall(r'[A-Za-z]+', key.lower())) | {'nexus', 'windows', 'ctrl', 'alt', 'shift'}

    def word(m):
        w = m[0]
        if w[0] == '{' or w.lower() in stay or not re.fullmatch('[a-zđžćčš]+', w.lower()) or re.search('[qwxy]', w.lower()):
            return w
        low = re.sub('lj|nj|dž', lambda x: two[x[0]], w.lower())
        out = ''.join(one.get(c, c) for c in low)
        return out.upper() if w.isupper() and len(w) > 1 else out[:1].upper() + out[1:] if w[0].isupper() else out
    return re.sub(r'\{\w+\}|[^\W\d_]+', word, t)


def common(lang):
    """Texts of the interface that common.txt knows, with the capital letters each of them needs."""
    row = next((l for l in COMMON if l[0] == lang), None)
    if not row or lang == 'en':
        return {}
    known = dict(zip(COMMON[0][1:], row[1:]))
    low = {k.lower(): v for k, v in known.items()}
    small_ = lambda v: v if lang in ('de', 'lb') else v[:1].lower() + v[1:]
    return {k: known.get(k) or (low[k.lower()].upper() if k.isupper() else small_(low[k.lower()]) if k[0].islower() else low[k.lower()]) for k in KEYS if k.lower() in low}


def tidy(key, t, lang):
    """Brings a translation into the form of its text, or gives nothing."""
    t = re.sub(r'\s+', ' ', t).strip().strip('|').strip()
    if lang == 'sr':
        t = cyrillic(key, t)
    if key in HINTS:
        t = re.sub(r'\s*[\[［【].*$', '', t)
    # A model that does not stop says the same twice.
    m = re.match(r'^(.{2,}?)[\s.,;:]*(?:\1[\s.,;:]*)+$', t)
    if m:
        t = m[1].strip() + ('.' if key.endswith('.') else '')
    if not key.endswith(('.', '!', '?', '…', ':')):
        t = re.sub(r'(?<!\.)[.。।።]$', '', t)
    if len(key) > 1 and t.startswith('"') and t.endswith('"') and not key.startswith('"'):
        t = t[1:-1]
    if key.isupper() and len(key) > 2:
        t = t.upper() if holes(t) == [] else t
    elif key[:1].isupper() and t[:1].islower():
        t = t[:1].upper() + t[1:]
    # Far too short means that a line has slipped and this is the translation of another text.
    good = t and (len(key) <= 25 or len(t) * 7 >= len(key)) and holes(t) == holes(key) and len(t) <= len(key) * 4 + 40 and ('NEXUS' not in key or 'NEXUS' in t) and spelled(key, t, lang)
    return t if good else ''


def chrf(a, b):
    a, b, s = (re.sub(r'\W+', '', a.lower()), re.sub(r'\W+', '', b.lower()), [])
    for k in range(1, 7):
        x, y = Counter(a[i:i + k] for i in range(len(a) - k + 1)), Counter(b[i:i + k] for i in range(len(b) - k + 1))
        if x and y:
            m = sum((x & y).values()); p, r = m / sum(x.values()), m / sum(y.values())
            s.append(0 if p + r == 0 else 5 * p * r / (4 * p + r))
    return sum(s) / len(s) if s else 0


def missing(lang):
    f = ROOT / f'{lang}.tsv'
    have = {l.split('\t')[0] for l in f.read_text(encoding='utf8').split('\n')} if f.exists() else set()
    return [k for k in KEYS if number(k) not in have]


def store(lang, pairs, part=''):
    out = Path('out'); out.mkdir(exist_ok=True)
    (out / f'{lang}{part}.tsv').write_text(''.join(f'{number(k)}\t{v}\n' for k, v in pairs if v), encoding='utf8', newline='\n')


def translate(langs, part):
    get = lambda url, to: subprocess.check_call(['curl', '-sSfL', '--retry', '5', '-o', to, url])
    get(LLAMA, 'l.tgz'); subprocess.check_call('mkdir -p l && tar xzf l.tgz -C l', shell=True); get(GEMMA, 'm.gguf')
    exe = subprocess.check_output('find l -name llama-server -type f', shell=True, text=True).strip()
    subprocess.Popen([exe, '-m', 'm.gguf', '--port', '8099', '-c', '16384', '-t', '4', '--jinja', '--reasoning', 'off', '-np', '4', '--no-ui'], stdout=open('srv.log', 'w'), stderr=subprocess.STDOUT)
    for _ in range(600):
        try:
            urllib.request.urlopen('http://127.0.0.1:8099/health'); break
        except Exception:
            time.sleep(1)

    def ask(batch, lang, heat=0.1, back=False):
        name = NAMES[lang]
        q = (f'Translate these {name} texts of a computer program into English. Answer with one line for each text, in the same order, in the form "number|translation", and nothing else.\n\n' + '\n'.join(f'{i + 1}|{x}' for i, x in enumerate(batch))) if back else (f'Translate the interface texts of NEXUS, a Windows desktop assistant with AI, from English into {name}. They are buttons, titles, hints and messages. Use the wording that {name} software uses, and address the user politely. '
             f'Keep placeholders such as {{name}} and product names unchanged. Keep each text about as short as the original. '
             f'Answer with one line for each text, in the same order, in the form "number|translation", and nothing else. Words in square brackets explain what a text means. Do not translate them and do not repeat them.\n\n'
             + '\n'.join(f'{i + 1}|{small(x)}' + (f'   [{HINTS[x]}]' if x in HINTS else '') for i, x in enumerate(batch)))
        body = json.dumps({'messages': [{'role': 'user', 'content': q}], 'temperature': heat, 'max_tokens': 3500}).encode()
        r = json.load(urllib.request.urlopen(urllib.request.Request('http://127.0.0.1:8099/v1/chat/completions', body, {'content-type': 'application/json'}), timeout=3600))
        got = {int(m[1]): m[2] for m in re.finditer(r'^\s*(\d+)\s*\|\s*(.*)$', r['choices'][0]['message']['content'], re.M)}
        return [got.get(i + 1, '') if back else tidy(k, got.get(i + 1, ''), lang) for i, k in enumerate(batch)]

    check = part == 'check'
    a, n = (1, 1) if check else (int(x) for x in part.split('/'))
    for lang in langs:
        first = {k for k in KEYS[:SCREENS] if len(k) <= 60} if check else set(KEYS if lang in WIDE else KEYS[:SCREENS])
        t0, todo = time.time(), [k for k in missing(lang) if k in first]
        size = -(-len(todo) // n); todo = todo[(a - 1) * size:a * size]
        done = {}
        for size, heat in ((20, 0.1), (6, 0.3)) if check else ((20, 0.1), (6, 0.3), (1, 0.5)):
            rest = [k for k in todo if not done.get(k)]
            if size == 1:
                rest = rest[:60]
            batches = [rest[i:i + size] for i in range(0, len(rest), size)]
            with ThreadPoolExecutor(4) as p:
                for b, r in zip(batches, p.map(lambda b: ask(b, lang, heat), batches)):
                    done.update({k: v for k, v in zip(b, r) if v})
                    if not check:
                        store(lang, done.items(), f'.{a}')
        if check:
            pairs = [(k, v) for k, v in done.items() if v.lower() != k.lower()]
            batches = [pairs[i:i + 20] for i in range(0, len(pairs), 20)]
            with ThreadPoolExecutor(4) as p:
                back = [x for r in p.map(lambda b: ask([v for _, v in b], lang, 0.1, True), batches) for x in r]
            score = [chrf(k, b) for (k, _), b in zip(pairs, back)]
            mean = sum(score) / max(1, len(score))
            # One lucky text says little when the model hardly knows the language.
            done = dict(p for p, s in zip(pairs, score) if s >= (0.45 if mean >= 0.55 else 0.65)) if mean >= 0.35 else {}
            store(lang, done.items())
            json.dump([[k, v, b, round(s, 2)] for (k, v), b, s in zip(pairs, back, score)], open(f'out/{lang}.json', 'w', encoding='utf8'), ensure_ascii=False)
            print('mean', round(mean, 2), end=' ')
        print(lang, part, len(done), 'of', len(todo), round(time.time() - t0), 's', flush=True)


def merge(folder):
    """What stands in the folder already goes before the new results, because people may have written it. Texts that no longer exist go."""
    found = {}
    for f in sorted(Path(folder).rglob('*.tsv')):
        found.setdefault(f.name.split('.')[0], []).append(f)
    for lang in sorted(found):
        own, all_ = ROOT / f'{lang}.tsv', {}
        for f in found[lang] + ([own] if own.exists() else []):
            all_.update(l.split('\t', 1) for l in f.read_text(encoding='utf8').split('\n') if '\t' in l)
        all_.update({number(k): v for k, v in common(lang).items()})
        lines = [(number(k), tidy(k, all_[number(k)], lang)) for k in KEYS if number(k) in all_]
        lines = [x for x in lines if x[1]]
        if not lines:
            continue
        own.write_text(''.join(f'{n}\t{t}\n' for n, t in lines), encoding='utf8', newline='\n')
        print(lang, len(lines), 'of', len(KEYS))


if __name__ == '__main__':
    if sys.argv[1] == 'merge':
        merge(sys.argv[2])
    else:
        translate(sys.argv[1].split(','), sys.argv[2] if len(sys.argv) > 2 else '1/1')

# -*- coding: utf-8 -*-
# OctopusBridge: перевод и читы для Ren'Py. Файл создаёт программа.
# Отдельный модуль, а не код в store: иначе потоки и замки попали бы в сохранения.
# Работает на Python 2 (Ren'Py 6 и 7) и Python 3 (Ren'Py 8).
import ast
import io
import json
import os
import re
import socket
import struct
import threading
import time

import renpy

LINK = __LINK__
LANG = __LANG__
# Язык автора, с которого сделан перевод. None: в игре один язык, "": язык самой игры
FROM = __FROM__
# Шрифт: "" заменять, если нет букв, "always" всегда, "off" никогда, иначе имя своего файла
FONT = __FONT__
OWN = FONT if FONT not in ("", "always", "off") else None
# Буквы языка перевода, которые обязаны быть в шрифте
LETTERS = __LETTERS__

text_type = type(u"")
texts = (text_type, str)
numbers = (int, float) if str is text_type else (int, long, float)  # noqa: F821

table = {}
# Догадки по общему виду: другое число, заглавные буквы. Точный перевод важнее
loose = {}
done = set()
seen = set()
lock = threading.Lock()
box = {"missed": [], "told": [], "cmds": [], "state": None, "want": "", "rev": 0, "redraw": False, "at": 0.0, "last": u""}
frozen = {}
# Имя говорящего вместе с приставками: оригинал и как его показать
names = {}
FILES = (".png", ".jpg", ".jpeg", ".webp", ".avif", ".gif", ".ogg", ".mp3", ".opus", ".wav", ".webm", ".mp4", ".ogv", ".mkv", ".avi", ".ttf", ".otf", ".rpy", ".json")


# Числа в тегах {size=30} и подстановках [day2] к тексту не относятся
RX_NUM = re.compile(r"\{[^{}]*\}|\[[^\[\]]*\]|[0-9]+(?:[.,:][0-9]+)*")


def numbered(s):
    """«Day 5» превращается в «Day {0}» и список чисел."""
    found = []

    def one(m):
        x = m.group(0)
        if x[0] in "{[":
            return x
        found.append(x)
        return u"{%d}" % (len(found) - 1)

    return RX_NUM.sub(one, s), found


def learn(src, tr):
    table[src] = tr
    done.add(tr)
    if not re.search(r"[\[{%]", src) and src.upper() != src:
        loose[src.upper()] = tr.upper()
    k, a = numbered(src)
    t, b = numbered(tr)
    if a and len(set(a)) == len(a) and sorted(a) == sorted(b):
        for i, x in enumerate(b):
            t = t.replace(u"{%d}" % i, u"{=%d}" % a.index(x))
        loose[k] = t.replace(u"{=", u"{")


def by_number(s):
    k, a = numbered(s)
    if not a:
        return None
    r = table.get(k, loose.get(k))
    if r is None:
        return None
    for i, x in enumerate(a):
        r = r.replace(u"{%d}" % i, x)
    done.add(r)
    return r


def load():
    path = os.path.join(renpy.config.basedir, "ob_translation", LANG + ".json")
    if not os.path.exists(path):
        return
    with io.open(path, encoding="utf-8") as f:
        data = json.load(f)
    for e in data.get("entries", []):
        if e.get("status") in ("done", "edited") and e.get("tr"):
            learn(e["src"], e["tr"])


def find(s):
    if not isinstance(s, texts):
        return None
    if not isinstance(s, text_type):
        try:
            s = s.decode("utf-8")
        except Exception:
            return None
    r = table.get(s)
    if r is None:
        k = s.strip()
        if not k:
            return None
        r = table.get(k, loose.get(k))
        if r is None:
            r = by_number(k)
        if r is None:
            return None
        i = s.index(k)
        r = s[:i] + r + s[i + len(k):]
        done.add(r)
    return r


def miss(s):
    if LINK is None or not isinstance(s, texts) or len(s) > 4000:
        return
    if s in seen or s in done:
        return
    seen.add(s)
    # Имя файла или жалоба движка на него: переводить нечего
    if s.strip().lower().endswith(FILES) or s.startswith(("Couldn't find file", "{#file_time}")):
        return
    if not isinstance(s, text_type):
        try:
            s = s.decode("utf-8")
        except Exception:
            return
    # Дни, деньги и очки меняются: одна надпись, а не сотня почти одинаковых
    k = numbered(s)[0]
    if k != s and k in seen:
        return
    seen.add(k)
    if any(c.isalpha() for c in re.sub(r"\{[^}]*\}|\[[^\]]*\]", "", k)):
        with lock:
            box["missed"].append(k)


def hook_text():
    old = box["native"] = renpy.translation.translate_string

    def translate_string(s, *args, **kwargs):
        if box.get("plain"):
            return old(s, *args, **kwargs)
        r = names.get(s) if isinstance(s, texts) else None
        if r is None:
            r = find(s)
        if r is not None:
            return r
        r = old(s, *args, **kwargs)
        # Язык автора выбрали мы сами: его строки переводим дальше
        if r != s and FROM is None:
            return r
        t = find(r) if r != s else None
        if t is not None:
            return t
        # Реплика с добавками персонажа: кавычками или звёздочками вокруг
        last = box["last"]
        if last and isinstance(r, texts) and last in r and not re.search(r"(?u)\w", re.sub(r"\{[^}]*\}", "", r.replace(last, "", 1))):
            t = find(last)
            return r if t is None else r.replace(last, t)
        miss(r)
        return r

    renpy.translation.translate_string = translate_string

    # Реплики с extend склеиваются до показа, поэтому переводим и раньше
    prev = renpy.config.say_menu_text_filter

    def say_filter(s):
        r = find(s)
        if r is not None:
            return r
        if prev is not None:
            s = prev(s)
            r = find(s)
        if r is not None:
            return r
        # Реплики из перевода автора движок второй раз не переводит:
        # другого места поймать их целиком не будет
        box["last"] = s if isinstance(s, texts) else u""
        miss(s)
        return s

    renpy.config.say_menu_text_filter = say_filter


def hook_names():
    """Имя говорящего игра получает настоящим, а переводим мы его при рисовании.

    Автор часто собирает из имени картинку (`who.lower() + "box.png"`) или
    сравнивает его со строкой: с переводом вместо имени это ломается.
    """
    cls = renpy.character.ADVCharacter

    def remember(real, shown):
        if isinstance(real, texts):
            if shown != real:
                names[real] = shown
                done.add(shown)
            else:
                names.pop(real, None)

    if hasattr(cls, "prefix_suffix"):
        old = cls.prefix_suffix

        def prefix_suffix(self, thing, *args, **kwargs):
            shown = old(self, thing, *args, **kwargs)
            if thing != "who":
                return shown
            box["plain"] = True
            try:
                real = old(self, thing, *args, **kwargs)
            finally:
                box["plain"] = False
            remember(real, shown)
            return real

        cls.prefix_suffix = prefix_suffix
    else:
        # Старые версии: имя уже переведено, возвращаем настоящее перед показом
        def wrap(name):
            old = getattr(cls, name)

            def call(self, who, *args, **kwargs):
                for real, shown in list(table.items()):
                    if who and shown == who:
                        names[real] = shown
                        who = real
                        break
                return old(self, who, *args, **kwargs)

            setattr(cls, name, call)

        for name in ("do_add", "do_display", "do_done"):
            if hasattr(cls, name):
                wrap(name)


def hook_screen():
    """`text "[who]"`: подстановка идёт после перевода, поэтому проверяем и её итог.

    Только внутри текста на экране: те же подстановки собирают имена картинок.
    """
    text = renpy.text.text.Text
    old_text, old = text.set_text, renpy.substitutions.substitute

    def swap(x):
        return names.get(x, x) if isinstance(x, texts) else x

    def set_text(self, s, *args, **kwargs):
        # Имя говорящего движок рисует без подстановок и перевода
        s = [swap(x) for x in s] if isinstance(s, list) else swap(s)
        was, box["screen"] = box.get("screen"), True
        try:
            return old_text(self, s, *args, **kwargs)
        finally:
            box["screen"] = was

    def substitute(s, *args, **kwargs):
        r = old(s, *args, **kwargs)
        if box.get("screen") and isinstance(r, tuple) and r[1] and isinstance(r[0], texts):
            t = names.get(r[0])
            if t is None:
                t = find(r[0])
            if t is not None:
                return (t,) + tuple(r[1:])
        return r

    text.set_text = set_text
    renpy.substitutions.substitute = substitute


def hook_language():
    """Показываем язык, с которого сделан перевод, что бы ни было в настройках."""
    old = renpy.translation.change_language

    def change_language(language, *args, **kwargs):
        return old(FROM or None, *args, **kwargs)

    renpy.translation.change_language = change_language
    renpy.exports.change_language = change_language


# ── Шрифты: в чужих играх часто нет наших букв ──
fonts = {}


def read_font(name):
    # В новых версиях шрифты бывают в отдельной папке fonts, а `0@` это номер внутри файла
    if "@" in name:
        name = name.split("@", 1)[1]
    try:
        f = renpy.loader.load(name)
    except Exception:
        f = renpy.loader.load(name, directory="fonts")
    try:
        return f.read()
    finally:
        f.close()


def foreign(name):
    """Каких букв в шрифте нет: "text" наших, "icons" вообще никаких, None: всё на месте."""
    if name in fonts:
        return fonts[name]
    kind = None
    try:
        drawn = [f for k, f in renpy.text.font.image_fonts.items() if k[0] == name]
    except Exception:
        drawn = []
    if drawn:
        # Шрифт-картинка: в нём ровно те буквы, которые нарисовал автор
        has = lambda code: any((chr if str is text_type else unichr)(code) in getattr(f, "chars", {}) for f in drawn)  # noqa: F821
    else:
        try:
            data = read_font(name)
            has = lambda code: cmap_has(data, code)
        except Exception:
            has = lambda code: True
    if not (has(0x41) or has(0x61) or has(0x3042)):
        kind = "icons"
    elif not all(has(ord(c)) for c in LETTERS):
        kind = "text"
    fonts[name] = kind
    return kind


def cmap_has(d, code):
    base = struct.unpack(">I", d[12:16])[0] if d[:4] == b"ttcf" else 0
    if d[base:base + 4] not in (b"\0\1\0\0", b"OTTO", b"true"):
        return True
    n = struct.unpack(">H", d[base + 4:base + 6])[0]
    for i in range(n):
        rec = d[base + 12 + i * 16:base + 28 + i * 16]
        if rec[:4] != b"cmap":
            continue
        at = struct.unpack(">I", rec[8:12])[0]
        for j in range(struct.unpack(">H", d[at + 2:at + 4])[0]):
            sub = at + struct.unpack(">I", d[at + 8 + j * 8:at + 12 + j * 8])[0]
            fmt = struct.unpack(">H", d[sub:sub + 2])[0]
            if fmt == 4:
                seg = struct.unpack(">H", d[sub + 6:sub + 8])[0]
                for k in range(0, seg, 2):
                    end = struct.unpack(">H", d[sub + 14 + k:sub + 16 + k])[0]
                    if end >= code:
                        start = struct.unpack(">H", d[sub + 16 + seg + k:sub + 18 + seg + k])[0]
                        if start <= code:
                            return True
                        break
            elif fmt == 12:
                for k in range(struct.unpack(">I", d[sub + 12:sub + 16])[0]):
                    a, b = struct.unpack(">II", d[sub + 16 + k * 12:sub + 24 + k * 12])
                    if a <= code <= b:
                        return True
        return False
    return True


class FontMap(dict):
    """Отдаёт замену вместо шрифта, которым перевод не нарисовать.

    DejaVuSans есть в любом Ren'Py. Значки не трогаем: вместо них были бы буквы.
    """

    def get(self, k, default=None):
        try:
            r = dict.get(self, k)
            name = (r or k)[0]
            if isinstance(name, texts) and name not in (OWN, "DejaVuSans.ttf", "DejaVuSans-Bold.ttf"):
                kind = foreign(name)
                if kind == "text" or kind is None and FONT:
                    return (OWN or "DejaVuSans.ttf", k[1], k[2])
            elif OWN and name != OWN and isinstance(name, texts):
                return (OWN, k[1], k[2])
            if r is not None:
                return r
        except Exception:
            pass
        return default


# ── Читы ──
def simple(v):
    return isinstance(v, (bool, text_type, str) + numbers)


def store_vars():
    d = renpy.python.store_dicts["store"]
    changed = getattr(d, "ever_been_changed", None)
    names = list(changed) if changed else list(d.keys())
    out = []
    for n in sorted(names):
        if n.startswith("_") or n not in d:
            continue
        v = d[n]
        if simple(v):
            out.append(([n], v))
        elif isinstance(v, dict):
            for k in list(v.keys())[:300]:
                if isinstance(k, texts) and simple(v[k]):
                    out.append(([n, "k", k], v[k]))
        elif type(v).__module__.startswith("store") and hasattr(v, "__dict__"):
            for k in sorted(v.__dict__)[:300]:
                if not k.startswith("_") and simple(v.__dict__[k]):
                    out.append(([n, "a", k], v.__dict__[k]))
    # Постоянные данные: открытые галереи, концовки, достижения
    try:
        for k, v in sorted(renpy.game.persistent.__dict__.items()):
            if not k.startswith("_") and simple(v):
                out.append((["persistent", "a", k], v))
    except Exception:
        pass
    return [(p, v) for p, v in out if not isinstance(v, texts) or len(v) <= 200][:5000]


def put(key, value):
    p = json.loads(key)
    d = renpy.python.store_dicts["store"]
    if p[0] != "persistent" and p[0] not in d:
        return
    if p[0] == "persistent":
        d = {"persistent": renpy.game.persistent}
    old = d[p[0]] if len(p) == 1 else d[p[0]][p[2]] if p[1] == "k" else getattr(d[p[0]], p[2])
    # Тип исходного значения сохраняем: игра может на него рассчитывать
    if isinstance(old, bool):
        value = bool(value)
    elif isinstance(old, float):
        value = float(value)
    elif isinstance(old, numbers):
        value = int(value)
    elif isinstance(old, texts):
        value = text_type(value)
    if len(p) == 1:
        setattr(renpy.store, p[0], value)
    elif p[1] == "k":
        d[p[0]][p[2]] = value
    else:
        setattr(d[p[0]], p[2], value)


def labels():
    """Сцены игры в том порядке, в каком их написал автор. Метки движка не нужны."""
    if box.get("labels") is None:
        out = []
        for name, node in renpy.game.script.namemap.items():
            f = getattr(node, "filename", "") or ""
            if isinstance(name, texts) and not name.startswith("_") and "renpy/common" not in f:
                out.append((f, getattr(node, "linenumber", 0) or 0, name))
        box["labels"] = [n for _, _, n in sorted(out)][:5000]
    return box["labels"]


def goto(name):
    """Переход Ren'Py устроен исключением: оно обязано дойти до движка."""
    if name not in labels():
        return
    if len(renpy.game.contexts) > 1:
        renpy.exports.jump_out_of_context(name)
    renpy.exports.jump(name)



def screens():
    """Экраны, которые добавил автор: галереи, журналы, карты."""
    if box.get("screens") is None:
        known = set(("say", "input", "choice", "quick_menu", "navigation", "main_menu", "game_menu", "about", "save", "load", "file_slots",
                     "preferences", "history", "help", "keyboard_help", "mouse_help", "gamepad_help", "confirm", "skip_indicator", "notify",
                     "nvl", "nvl_dialogue", "bubble", "ctc", "yesno_prompt", "joystick_preferences"))
        out = set()
        for k, s in renpy.display.screen.screens.items():
            name = k[0] if isinstance(k, tuple) else k
            f = getattr(getattr(s, "ast", None), "location", None) or ("",)
            # Экрану с обязательными параметрами нам передать нечего
            p = getattr(s, "parameters", None)
            need = [x for x in getattr(p, "parameters", {}).values() if getattr(x, "default", 0) is getattr(x, "empty", 1)] if isinstance(getattr(p, "parameters", None), dict) else [x for x in getattr(p, "parameters", None) or [] if x[1] is None]
            if name not in known and not name.startswith("_") and "renpy/common" not in (f[0] or "") and not need:
                out.add(name)
        box["screens"] = sorted(out)[:300]
    return box["screens"]


def unlock():
    """Отметить увиденными все сцены и картинки: по этому списку открываются галереи."""
    e = renpy.exports
    p = renpy.game.persistent
    for name in renpy.game.script.namemap:
        if isinstance(name, texts):
            if hasattr(e, "mark_label_seen"):
                e.mark_label_seen(name)
            elif p._seen_ever is not None:
                p._seen_ever[name] = True
    for name in list(renpy.display.image.images):
        key = tuple(text_type(i) for i in name) if isinstance(name, tuple) else (name,)
        if hasattr(e, "mark_image_seen"):
            e.mark_image_seen(key)
        elif p._seen_images is not None:
            p._seen_images[key] = True


def snapshot(want):
    s = {"ready": True}
    prefs = renpy.game.preferences
    if want == "main":
        s["main"] = {"skip": bool(prefs.skip_unseen), "instant": prefs.text_cps == 0,
                     "transitions": prefs.transitions == 0, "rollback": bool(renpy.config.rollback_enabled),
                     "console": bool(renpy.config.console), "afm": bool(getattr(prefs, "afm_enable", False)),
                     "choices": bool(getattr(renpy.config, "menu_include_disabled", False))}
        try:
            s["main"]["screens"] = screens()
        except Exception:
            s["main"]["screens"] = []
    elif want == "rooms":
        s["rooms"] = labels()
    elif want in ("vars", "flags"):
        s[want] = [{"id": json.dumps(p), "name": p[0] if len(p) == 1 else p[0] + "." + p[2], "value": v,
                    "frozen": json.dumps(p) in frozen}
                   for p, v in store_vars() if isinstance(v, bool) == (want == "flags")]
    return s


def run(c):
    op = c.get("op")
    if op == "set":
        put(c["id"], c["value"])
        if c["id"] in frozen:
            frozen[c["id"]] = c["value"]
    elif op == "freeze":
        if c.get("on"):
            frozen[c["id"]] = c["value"]
        else:
            frozen.pop(c["id"], None)
    elif op == "skip":
        renpy.game.preferences.skip_unseen = bool(c["value"])
    elif op == "rollback":
        renpy.config.rollback_enabled = bool(c["value"])
        if c["value"]:
            renpy.config.hard_rollback_limit = max(100, renpy.config.hard_rollback_limit)
    elif op == "console":
        renpy.config.console = bool(c["value"])
    elif op == "choices":
        renpy.config.menu_include_disabled = bool(c["value"])
    elif op == "afm":
        renpy.game.preferences.afm_enable = bool(c["value"])
        if c["value"] and not renpy.game.preferences.afm_time:
            renpy.game.preferences.afm_time = 15
    elif op == "unlock":
        unlock()
    elif op == "show":
        renpy.exports.show_screen(c["id"])
    elif op == "hide":
        for n in screens():
            renpy.exports.hide_screen(n)
    elif op == "transitions":
        renpy.game.preferences.transitions = 0 if c["value"] else 2
    elif op == "instant":
        renpy.game.preferences.text_cps = 0 if c["value"] else 40


def tick():
    """Вызывает сам Ren'Py в главном потоке: менять игру можно только здесь."""
    with lock:
        cmds, box["cmds"] = box["cmds"], []
        redraw, box["redraw"] = box["redraw"], False
        want = box["want"]
    jump = None
    for c in cmds:
        if c.get("op") == "goto":
            jump = c["id"]
            continue
        try:
            run(c)
        except Exception:
            pass
    for k, v in list(frozen.items()):
        try:
            put(k, v)
        except Exception:
            pass
    now = time.time()
    if want and (cmds or now - box["at"] > 0.7):
        box["at"] = now
        try:
            box["state"] = snapshot(want)
        except Exception:
            box["state"] = {"ready": False}
    if jump is not None:
        goto(jump)
    if redraw or cmds:
        renpy.exports.restart_interaction()


def quoted(code):
    """Надпись из кода экрана: `"Счёт"` или `_("Счёт")`. Остальное это выражения."""
    m = re.match(r"""(?s)^\s*(?:__?\(\s*)?(u?(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'))\s*\)?\s*$""", code) if isinstance(code, texts) else None
    try:
        return ast.literal_eval(m.group(1)) if m else None
    except Exception:
        return None


def gather():
    """Весь текст, который движок уже прочитал сам: [что, кто говорит].

    Нужен, когда архивы игры снаружи не открываются. Только чтение.
    """
    out, been, rows = [], set(), []

    def add(s, who=u""):
        if isinstance(s, bytes):
            try:
                s = s.decode("utf-8")
            except Exception:
                return
        if not isinstance(s, text_type) or s in been or len(s) > 8000 or s.strip().lower().endswith(FILES):
            return
        been.add(s)
        if any(c.isalpha() for c in re.sub(r"\{[^}]*\}|\[[^\]]*\]", "", s)):
            out.append([s, who])

    def speaker(who):
        s = quoted(who)
        if s is None and isinstance(who, texts):
            s = getattr(getattr(renpy.store, who, None), "name", None)
        return text_type(s) if isinstance(s, texts) else u""

    def label(s):
        # Перевод идёт с языка автора: движок знает, как эта надпись звучит на нём
        add(box["native"](s) if FROM else s)

    def screen(n, deep):
        if n is None or deep > 60:
            return
        # Без стиля стоят картинки, клавиши и таймеры
        if getattr(n, "style", None):
            for code in getattr(n, "positional", None) or []:
                s = quoted(code)
                if s:
                    label(s)
        for c in getattr(n, "children", None) or []:
            screen(c, deep + 1)
        for e in getattr(n, "entries", None) or []:
            screen(e[1], deep + 1)

    for node in list(renpy.game.script.namemap.values()):
        f = (getattr(node, "filename", "") or "").replace("\\", "/")
        if f and "renpy/common" not in f and "ob_octopus" not in f:
            rows.append((f, getattr(node, "linenumber", 0) or 0, len(rows), node))
    for f, _, _, node in sorted(rows, key=lambda x: x[:3]):
        try:
            own = "/tl/" in f
            if own and not (FROM and "/tl/%s/" % FROM in f):
                continue
            # Реплики автор перевёл целиком, поэтому исходные при выбранном языке не нужны
            if own or not FROM:
                add(getattr(node, "what", None), speaker(getattr(node, "who", None)))
            if own:
                continue
            items = getattr(node, "items", None)
            for i in items if isinstance(items, (list, tuple)) else []:
                if isinstance(i[0], texts):
                    label(i[0])
            screen(getattr(node, "screen", None), 0)
        except Exception:
            continue
    for v in list(vars(renpy.store).values()):
        if "Character" in type(v).__name__:
            add(getattr(v, "name", None))
    return out


def post(obj):
    port, token = LINK
    body = json.dumps(obj).encode("utf-8")
    s = socket.create_connection(("127.0.0.1", port), 5)
    try:
        s.settimeout(10)
        s.sendall(("POST /rpc/%s HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: %d\r\n\r\n" % (token, len(body))).encode("ascii") + body)
        data = b""
        while True:
            part = s.recv(65536)
            if not part:
                break
            data += part
    finally:
        s.close()
    head, _, body = data.partition(b"\r\n\r\n")
    if b" 200 " not in head.split(b"\r\n")[0]:
        raise IOError("bridge")
    return json.loads(body.decode("utf-8"))


def loop():
    fails = 0
    while fails < 200:
        with lock:
            missed, box["missed"] = box["missed"][:300], box["missed"][300:]
            state, box["state"] = box["state"], None
        told = box["told"][:1000]
        body = {"rev": box["rev"], "missed": missed, "state": state}
        if told:
            body["told"] = told
        try:
            r = post(body)
        except Exception:
            fails += 1
            with lock:
                box["missed"] = missed + box["missed"]
            time.sleep(1)
            continue
        fails = 0
        del box["told"][:len(told)]
        for a, b in r["tr"]:
            learn(a, b)
        # Обход идёт здесь, а не в tick: на большой игре он занял бы главный поток
        if any(c.get("op") == "tell" for c in r["cmds"]):
            r["cmds"] = [c for c in r["cmds"] if c.get("op") != "tell"]
            try:
                box["told"] = gather()
            except Exception:
                pass
        with lock:
            box["rev"] = r["rev"]
            box["want"] = r["want"]
            box["cmds"].extend(r["cmds"])
            box["redraw"] = box["redraw"] or bool(r["tr"])
        time.sleep(0.3)


def windowed():
    # Человек просил открыть игру в окне. Клавиша F в игре работает по-прежнему
    try:
        renpy.game.preferences.fullscreen = False
    except Exception:
        pass


def start():
    if getattr(renpy, "_ob_octopus", False):
        return
    renpy._ob_octopus = True
    try:
        load()
    except Exception:
        pass
    if os.environ.get("OCTOPUS_WINDOWED"):
        # Второй раз после запуска: значение автора по умолчанию движок ставит позже нас
        windowed()
        try:
            renpy.config.start_callbacks.append(windowed)
        except Exception:
            pass
    hook_text()
    for hook in (hook_names, hook_screen):
        try:
            hook()
        except Exception:
            pass
    if FROM is not None:
        try:
            hook_language()
        except Exception:
            pass
    if LANG and FONT != "off" and (LETTERS or FONT):
        renpy.config.font_replacement_map = FontMap(renpy.config.font_replacement_map)
    if LINK is not None:
        renpy.config.periodic_callbacks.append(tick)
        t = threading.Thread(target=loop)
        t.daemon = True
        t.start()

# -*- coding: utf-8 -*-
"""Скрипт для Godot без самого Godot.

GDScript похож на Python: переводим скрипт в Python и запускаем с поддельными
узлами. Проверяется логика и отступы, но не то, как скрипт поймёт сам движок.
"""
import ast
import json
import math
import os
import re
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = open(os.path.join(HERE, "..", "hooks", "godot.gd"), encoding="utf-8").read()


# ── Типы GDScript поверх питоновских ──
class S(str):
    def length(self): return len(self)
    def substr(self, a, n=-1): return S(self[a:] if n < 0 else self[a:a + n])
    def begins_with(self, x): return self.startswith(x)
    def strip_edges(self): return S(self.strip())
    def to_lower(self): return S(self.lower())
    def to_upper(self): return S(self.upper())
    def replace(self, a, b): return S(str.replace(self, a, b))
    def split(self, x): return A(S(i) for i in str.split(self, x))
    def ord_at(self, i): return ord(self[i])
    unicode_at = ord_at
    def __add__(self, o):
        assert isinstance(o, str), "к строке прибавили %r" % (o,)
        return S(str.__add__(self, o))
    def __hash__(self): return str.__hash__(self)


class A(list):
    def size(self): return len(self)
    def pop_front(self): return self.pop(0)
    def pop_back(self): return self.pop()
    def has(self, x): return x in self
    def find(self, x): return self.index(x) if x in self else -1
    def duplicate(self): return A(self)
    def __add__(self, o): return A(list.__add__(self, o))


class D(dict):
    def size(self): return len(self)
    def has(self, x): return x in self
    def erase(self, x): dict.pop(self, x, None)
    def keys(self): return A(dict.keys(self))
    def values(self): return A(dict.values(self))


def wrap(v):
    if isinstance(v, dict): return D((wrap(k), wrap(x)) for k, x in v.items())
    if isinstance(v, (list, tuple)): return A(wrap(x) for x in v)
    return S(v) if isinstance(v, str) else v


class Match:
    def __init__(self, m): self.m = m
    def get_string(self, i=0): return S(self.m.group(i))
    def get_start(self, i=0): return self.m.start(i)
    def get_end(self, i=0): return self.m.end(i)


class RegEx:
    @classmethod
    def new(cls): return cls()
    def compile(self, t): self.r = re.compile(t)
    def search(self, s):
        m = self.r.search(s)
        return Match(m) if m else None
    def search_all(self, s): return A(Match(m) for m in self.r.finditer(s))
    def sub(self, s, to, every=False): return S(self.r.sub(to, s, 0 if every else 1))


class T(ast.NodeTransformer):
    """Обычные литералы делаем типами GDScript, `x is Y` вызовом isa."""
    def visit_Constant(self, n):
        return ast.Call(ast.Name("S", ast.Load()), [n], []) if isinstance(n.value, str) else n
    def visit_List(self, n):
        self.generic_visit(n)
        return ast.Call(ast.Name("A", ast.Load()), [n], [])
    def visit_Dict(self, n):
        self.generic_visit(n)
        return ast.Call(ast.Name("D", ast.Load()), [n], [])
    def visit_Compare(self, n):
        self.generic_visit(n)
        if isinstance(n.ops[0], ast.Is):
            return ast.Call(ast.Name("isa", ast.Load()), [n.left, n.comparators[0]], [])
        return n


def scope(scopes, line):
    """Godot не разрешает объявить имя, которое уже есть в этом или внешнем блоке."""
    if not line.strip() or line.lstrip().startswith("#"):
        return
    deep = len(line) - len(line.lstrip("\t"))
    while scopes and scopes[-1][0] > deep:
        scopes.pop()
    if not scopes or scopes[-1][0] < deep:
        scopes.append((deep, set()))
    names = re.findall(r"^\t*(?:var|for|const) (\w+)", line)
    for n in names:
        assert not any(n in s for d, s in scopes if d > 0), "имя уже занято: " + line
        if line.lstrip().startswith("for "):
            scopes.append((deep + 1, {n}))
        else:
            scopes[-1][1].add(n)
    if line.lstrip().startswith("func "):
        scopes.append((deep + 1, set(re.findall(r"\w+", line[line.index("("):]))))


def convert(version, **values):
    out, inner, fields, scopes = [], False, [], []
    for line in SRC.split("\n"):
        for v in (3, 4):
            if line.endswith("  #%d" % v):
                line = line[:-4] if v == version else None
                break
        if line is None:
            continue
        assert "#3" not in line and "#4" not in line, line
        assert not re.match(r"^\t* +\S", line), "пробелы в отступе: " + line
        scope(scopes, line)
        if line and not line.startswith(("\t", "#")):
            inner = line.startswith("class ")
        line = re.sub(r"^extends Node$", "", line)
        line = re.sub(r"^class (\w+) extends (\w+):", r"class \1(\2):", line)
        m = re.match(r"^(?:var|const) (\w+)", line)
        if m:
            fields.append(m.group(1))
        line = re.sub(r"^(\t*)(?:var|const) ", r"\1", line)
        line = re.sub(r"^(\t*)func (\w+)\(", lambda m: m.group(1) + "def " + m.group(2) + ("(self, " if m.group(1) else "("), line)
        out.append(line)
        if re.match(r"^def ", line):
            args = set(re.findall(r"\w+", line[line.index("("):]))
            out.append("\tglobal " + ", ".join(f for f in fields if f not in args))
        elif re.match(r"^\tdef ", line):
            assert inner
    code = "\n".join(out)
    for k, v in values.items():
        assert code.count("__%s__" % k) == 1, k
        code = code.replace("__%s__" % k, json.dumps(v, ensure_ascii=False))
    code = re.sub(r"\btrue\b", "True", re.sub(r"\bfalse\b", "False", re.sub(r"\bnull\b", "None", code)))
    return compile(ast.fix_missing_locations(T().visit(ast.parse(code))), "godot.gd", "exec")


# ── Поддельный движок ──
class Obj:
    count = 100
    names = ()
    def __init__(self, **kw):
        Obj.count += 1
        self._id, self._live, self._script, self._signals = Obj.count, True, None, {}
        for k, v in kw.items():
            setattr(self, k, v)
    @classmethod
    def new(cls): return cls()
    def get_instance_id(self): return self._id
    def get(self, k): return getattr(self, k, None)
    def set(self, k, v): setattr(self, k, v)
    def has_method(self, k): return callable(getattr(self, k, None))
    def is_class(self, k): return k in [c.__name__ for c in type(self).__mro__]
    def get_script(self): return self._script
    def get_property_list(self):
        own = [D(name=S(k), usage=8192 if V == 3 else 4096) for k in self.names]
        return A([D(name=S("position"), usage=7)] + own)
    def get_signal_connection_list(self, k): return A(self._signals.get(k, []))
    def notification(self, what): pass
    def can_translate_messages(self): return True


class Node(Obj):
    def __init__(self, name="Node", **kw):
        self._kids, self._parent, self.name = [], None, S(name)
        super().__init__(**kw)
    def add(self, c):
        self._kids.append(c)
        c._parent = self
        return c
    def get_children(self): return A(self._kids)
    def get_child_count(self): return len(self._kids)
    def get_path(self): return S((self._parent.get_path() if self._parent else "") + "/" + self.name)
    def is_inside_tree(self): return self is ROOT or self._parent is not None and self._parent.is_inside_tree()


class Control(Node):
    visible = True
    tooltip_text = hint_tooltip = S("")
    def is_visible_in_tree(self): return self.visible and (not isinstance(self._parent, Control) or self._parent.is_visible_in_tree())
    def get_font(self, k): return None
    get_theme_font = get_font
    def show(self): self.visible = True
    def hide(self): self.visible = False


class Label(Control):
    """Как настоящая надпись: рисует перевод, а text хранит исходный."""
    trans, visible_characters, xl = True, -1, S("")
    _text = S("")
    @property
    def text(self): return self._text
    @text.setter
    def text(self, v):
        self._text = S(v)
        self.refresh()
    def refresh(self): self.xl = tr(self._text) if self.trans else self._text
    def notification(self, what):
        assert what == (1010 if V == 3 else 2010)
        self.refresh()
    def can_translate_messages(self): return self.trans
    def get_total_character_count(self): return len(self.xl)


class Button(Label): pass
class LineEdit(Control): placeholder_text = S("")


class RichTextLabel(Control):
    """В новых Godot 4 переводит сам (smart), в старых и в 3 нет."""
    smart, visible_characters, bbcode_enabled, _text, bbcode, body, touched = False, -1, True, S(""), S(""), S(""), False
    @property
    def text(self): return self.body if V == 3 else self._text
    @text.setter
    def text(self, v):
        self._text = S(v)
        self.touched = False
        self.refresh()
    @property
    def bbcode_text(self): return self.bbcode
    @bbcode_text.setter
    def bbcode_text(self, v):
        self.bbcode, self.body = S(v), S(re.sub(r"\[[^\]]*\]", "", v))
    def refresh(self): self.body = S(re.sub(r"\[[^\]]*\]", "", tr(self._text) if self.smart else self._text))
    def notification(self, what):
        if self.smart and not self.touched and self._text: self.refresh()
    def clear(self): self.body, self.touched = S(""), True
    def add_text(self, t): self.body, self.touched = self.body + t, True
    def get_parsed_text(self): return self.body
    def get_total_character_count(self): return len(self.body)


class Items(Control):
    def __init__(self, *items, **kw):
        super().__init__("Items", **kw)
        self.items = A(S(i) for i in items)
    def get_item_count(self): return len(self.items)
    def get_item_text(self, i): return self.items[i]
    def set_item_text(self, i, t): self.items[i] = t


class ItemList(Items): pass
class PopupMenu(Items): pass


class Translation(Obj):
    locale = S("en")
    def get_message(self, s): return self._get_message(s) if V == 3 else self._get_message(s, S(""))


class Table(Translation):
    """Перевод самого автора: ключ и текст."""
    def __init__(self, d): super().__init__(); self.d = wrap(d)
    def get_message(self, s): return self.d.get(s, S(""))


class Server:
    def __init__(self): self.list, self.loc = [], S("en")
    def get_locale(self): return self.loc
    def set_locale(self, v): self.loc = v
    def add_translation(self, t): self.list.append(t)
    def remove_translation(self, t): self.list.remove(t)
    def translate(self, s):
        for t in self.list:
            r = t.get_message(S(s)) if t.locale == self.loc else ""
            if r:
                assert isinstance(r, str)
                return r
        return S(s)


TS, V = Server(), 3


def tr(s): return TS.translate(s)


class HTTPRequest(Node):
    def __init__(self): super().__init__("http"); self.calls = []
    def connect(self, name, *a): self.sig = name
    def request(self, url, head, *rest):
        if V == 3:
            assert rest[0] is False
            rest = rest[1:]
        assert rest[0] == 2
        self.calls.append(json.loads(rest[1]))
        return 0


class Tree:
    paused, scene_changed = False, None
    def connect(self, name, *a): self.sig = name
    def get_root(self): return ROOT
    def reload_current_scene(self): self.reloaded = True
    def change_scene(self, p): assert V == 3; self.scene_changed = p
    def change_scene_to_file(self, p): assert V == 4; self.scene_changed = p


class Font(Obj):
    has = "Az"
    def __init__(self): super().__init__(); self.fb = A()
    def has_char(self, c): return chr(c) in self.has
    def get_fallbacks(self): return self.fb
    def set_fallbacks(self, l): self.fb = l
    def get_height(self): return 20.0


class DynamicFont(Font):
    size = 16
    def add_fallback(self, d): self.fb.append(d)


class Clock:
    ms = 1000
    def get_ticks_msec(self): return self.ms
    def get_ticks_usec(self): return self.ms * 1000
    def has_method(self, k): return True
    def call(self, k): return 1
    def get_environment(self, k): return S("C:\\Windows")


class File:
    READ = 1
    @classmethod
    def new(cls): return cls()
    def open(self, p, mode):
        self.t = open(p, encoding="utf-8").read()
        return 0
    def get_as_text(self): return S(self.t)
    def close(self): pass


class FileAccess:
    READ = 1
    @staticmethod
    def open(p, mode):
        if not os.path.exists(p): return None
        f = File()
        f.open(p, mode)
        f.close = None  # в Godot 4.0 у файла нет close
        return f


class Json3:
    @staticmethod
    def parse(t):
        r = Obj()
        r.result = wrap(json.loads(t))
        return r


class Json4:
    @staticmethod
    def parse_string(t): return wrap(json.loads(t))
    @staticmethod
    def stringify(v): return json.dumps(v)


class Body(bytes):
    def get_string_from_utf8(self): return S(self.decode("utf-8"))


def world(version, entries, scene=None, link="http://127.0.0.1:1/rpc/x", game_tr=None, **more):
    """Запустить скрипт в новой игре. Возвращает его переменные и функции."""
    global V, ROOT, TS, CLOCK
    V, TS, CLOCK = version, Server(), Clock()
    if game_tr:
        TS.add_translation(Table(game_tr))
    for n in every(scene) if scene is not None else ():
        if isinstance(n, Label):
            n.refresh()
    ROOT = Node("root")
    tree = Tree()
    me = ROOT.add(Node("OctopusBridge"))
    tree.current_scene = scene
    if scene is not None:
        ROOT.add(scene)
        scene.filename = scene.scene_file_path = S("res://town.tscn")
    path = ""
    if entries is not None:
        fd, path = tempfile.mkstemp(suffix=".json")
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump({"entries": [{"src": a, "tr": b, "status": "done"} for a, b in entries.items()]}, f)
    types = {bool: 1, int: 2, float: 3, S: 4, D: 18, A: 19, type(None): 0}
    g = dict(S=S, A=A, D=D, RegEx=RegEx, HTTPRequest=HTTPRequest, Translation=Translation, TranslationServer=TS, OS=CLOCK, Time=CLOCK, Label=Label, Button=Button,
             RichTextLabel=RichTextLabel, ItemList=ItemList, PopupMenu=PopupMenu, LineEdit=LineEdit, Control=Control, Node=Node, OK=0,
             PROPERTY_USAGE_SCRIPT_VARIABLE=8192 if V == 3 else 4096, TYPE_BOOL=1, TYPE_INT=2, TYPE_STRING=4, TYPE_DICTIONARY=18, TYPE_ARRAY=19, TYPE_OBJECT=17,
             isa=isinstance, is_nan=math.isnan, is_inf=math.isinf, typeof=lambda v: types.get(type(v), 17), is_instance_valid=lambda v: isinstance(v, Obj) and v._live,
             str=lambda v: S(v), range=lambda *a: A(range(*a)), get_tree=lambda: tree, set=me.set, add_child=me.add, print=lambda *a: None,
             get_node_or_null=lambda p: next((n for n in every(ROOT) if n.get_path() == p), None))
    g["self"] = me
    if V == 3:
        g.update(JSON=Json3, to_json=json.dumps, File=File, PoolStringArray=A, DynamicFont=DynamicFont, DynamicFontData=Obj)
    else:
        g.update(JSON=Json4, FileAccess=FileAccess, PackedStringArray=A, Callable=lambda o, n: (o, n), FontFile=Obj, SystemFont=Obj)
    g["HTTPClient"] = Obj(METHOD_POST=2)
    g["Engine"] = Obj(time_scale=1.0, get_version_info=lambda: D(string=S("4.2")))
    v = dict(LINK=link, FILE=path, LANG="ru", FROM="", FONT="", OWN="", SAME="", LETTERS="Ж", SCENES=["res://town.tscn", "res://cave.tscn"])
    v.update(more)
    exec(convert(V, **v), g)
    me.answer = g["answer"]
    g["tree"] = tree
    g["_ready"]()
    if path:
        os.remove(path)
    g["step"] = lambda ms=16: step(g, ms)
    return g


def every(n):
    yield n
    for c in n.get_children():
        yield from every(c)


def step(g, ms):
    CLOCK.ms += ms
    g["_process"](0.016)


def reply(g, tr=(), cmds=(), want="", code=200, result=0):
    n = len(g["http"].calls)
    g["done"](result, code, A(), Body(json.dumps({"tr": tr, "rev": float(g["rev"] + len(tr)), "cmds": list(cmds), "want": want}).encode()))
    g["step"](400)
    return g["http"].calls[-1] if len(g["http"].calls) > n else None


def test_text(v):
    hud = Control("Hud")
    a, b, c = hud.add(Label("a", text="Open the door")), hud.add(Label("b", text="")), hud.add(Button("c", text="Yes"))
    raw = hud.add(Label("raw", trans=False, text="Open the door"))
    g = world(v, {"Open the door": "Открой дверь", "Yes": "Да", "Gold: %d": "Золото: %d", "%s found %s!": "Найдено: %s, кем: %s!", "Hi, {name}": "Привет, {name}", "Ann": "Аня",
                  "HP {0}/{1}": "ОЗ {0}/{1}"}, hud)
    g["step"]()
    assert (a.xl, a.text, c.xl, c.text) == ("Открой дверь", "Open the door", "Да", "Yes")
    # Автор запретил перевод у этой надписи: пишем в неё сами
    assert raw.text == "Открой дверь"
    # Следующая надпись переведена сразу, в тот же миг
    for src, to in [("Gold: 120", "Золото: 120"), ("Hi, Ann", "Привет, Аня"), ("Ann found key!", "Найдено: Аня, кем: key!"), ("HP 5/10", "ОЗ 5/10"), ("  Yes ", "  Да "),
                    ("Yes\nGold: 7", "Да\nЗолото: 7")]:
        b.text = src
        assert b.xl == to, (b.xl, to)
    b.text = "Nothing here"
    assert b.xl == "Nothing here"


def test_other_language(v):
    # Игра включена на японском, а перевод сделан с английского
    fd, path = tempfile.mkstemp(suffix=".json")
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        json.dump([["ドアを開ける", "Открой дверь"], ["お金の合計 %d", "Золото: %d"], ["Yes", "лишнее"]], f)
    hud = Control("Hud")
    a, b, c = hud.add(Label("a", text="ドアを開ける")), hud.add(Label("b", text="お金の合計 12")), hud.add(Label("c", text="Yes"))
    g = world(v, {"Yes": "Да"}, hud, SAME=path)
    g["step"]()
    os.remove(path)
    assert (a.xl, b.xl, c.xl) == ("Открой дверь", "Золото: 12", "Да")


def test_missed(v):
    hud = Control("Hud")
    a, b = hud.add(Label("a", text="")), hud.add(Label("b", text="Score 10"))
    g = world(v, {}, hud)
    g["step"]()
    assert g["http"].calls[0] == {"rev": 0, "missed": [], "state": {}}
    # Реплика печатается по буквам: в программу уходит только целая
    for n in range(1, 12):
        a.text = "Who is there"[:n + 1]
        g["step"](50)
    r = reply(g)
    # Числа заменены: иначе каждая новая сумма переводилась бы отдельно
    assert r["missed"] == ["Score {0}"], r
    g["step"](500)
    r = reply(g)
    assert r["missed"] == ["Who is there"], r
    b.text = "Score 11"
    r = reply(g, [["Who is there", "Кто там"], ["Score {0}", "Счёт {0}"]])
    assert (a.xl, b.xl) == ("Кто там", "Счёт 11")
    g["step"](1000)
    assert reply(g)["missed"] == [] and g["rev"] == 2
    # Правка человека видна сразу
    reply(g, [["Who is there", "Кто здесь"]])
    assert a.xl == "Кто здесь"


def test_rich(v):
    hud = Control("Hud")
    one = hud.add(RichTextLabel("one"))
    two = hud.add(RichTextLabel("two", smart=True))
    log = hud.add(RichTextLabel("log"))
    menu = hud.add(RichTextLabel("menu"))
    for x in (one, two):
        if v == 3:
            x.bbcode_text = "[b]Run[/b] away"
        else:
            x.text = "[b]Run[/b] away"
    log.add_text("First")
    menu.add_text("First")
    menu._signals["meta_clicked"] = [1]
    g = world(v, {"[b]Run[/b] away": "[b]Беги[/b] прочь", "First": "Первое", "Second": "Второе"}, hud)
    g["step"]()
    assert (one.body, two.body) == ("Беги прочь", "Беги прочь"), (one.body, two.body)
    assert (two._text == "[b]Run[/b] away") == (v == 4)
    assert log.body == "Первое"
    log.add_text("\nSecond")
    g["step"]()
    g["step"]()
    assert log.body == "Первое\nВторое"
    if v == 4:
        # В тексте есть ссылки: переписать его значит отнять у игрока выбор
        assert menu.body == "First"
        two.add_text("\nSecond")
        g["step"]()
        g["step"]()
        assert two.body == "Беги прочь\nВторое", two.body


def test_typing(v):
    hud = Control("Hud")
    a = hud.add(Label("a", text="Go", visible_characters=0))
    g = world(v, {"Go": "Уходи отсюда"}, hud)
    for n in range(3):
        a.visible_characters = n
        g["step"](50)
    assert a.visible_characters == 2
    g["step"](400)
    assert a.visible_characters == len("Уходи отсюда")


def test_keys(v):
    """У автора свои ключи перевода: переводим то, что видит игрок."""
    hud = Control("Hud")
    a = hud.add(Label("a"))
    pop = hud.add(PopupMenu("Yes", "MENU_START"))
    lst = hud.add(ItemList("Yes"))
    g = world(v, {"New game": "Новая игра", "Yes": "Да"}, hud, game_tr={"MENU_START": "New game"})
    a.text = "MENU_START"
    g["step"]()
    assert a.xl == "Новая игра"
    assert pop.items == ["Yes", "MENU_START"]
    assert lst.items == (["Да"] if v == 3 else ["Yes"])
    g = world(v, {}, hud, FROM="fr")
    assert TS.get_locale() == "fr" and g["ours"].locale == "fr"


def test_fonts(v):
    def label(font):
        n = Label("a", text="Yes")
        n.over = {}
        n.get_font = n.get_theme_font = lambda k: font
        n.add_font_override = n.add_theme_font_override = n.over.__setitem__
        return n
    f = DynamicFont()
    a = label(f)
    g = world(v, {"Yes": "Да"}, a)
    g["step"]()
    assert len(f.fb) == 1 and not a.over
    b = label(Font())
    g = world(v, {"Yes": "Да"}, b, FONT="always")
    g["step"]()
    assert "font" in b.over
    f = DynamicFont()
    g = world(v, {"Yes": "Да"}, label(f), FONT="off")
    g["step"]()
    assert not f.fb


def test_cheats(v):
    scene = Node("Town")
    hero = scene.add(Node("Hero", hp=10, speed=1.5, god=False, title=S("Knight"), bag=D(coins=3, potions=A([1, 2])), skip=None))
    hero._script, hero.names = Obj(), ("hp", "speed", "god", "title", "bag", "skip")
    panel = scene.add(Control("Debug", visible=False))
    panel.add(Label("x", text="t"))
    g = world(v, None, scene)
    glob = ROOT.add(Node("Global", gold=5))
    glob._script, glob.names = Obj(), ("gold",)
    g["step"]()
    r = reply(g, want="vars")
    got = {x["name"]: x["value"] for x in r["state"]["vars"]}
    assert got == {"Global.gold": 5, "Hero.hp": 10, "Hero.speed": 1.5, "Hero.title": "Knight", "Hero.bag.coins": 3, "Hero.bag.potions.0": 1, "Hero.bag.potions.1": 2}, got
    ids = {x["name"]: x["id"] for x in r["state"]["vars"]}
    reply(g, cmds=[{"op": "set", "id": ids["Hero.hp"], "value": 99.0}, {"op": "set", "id": ids["Hero.bag.coins"], "value": 7}, {"op": "freeze", "id": ids["Global.gold"], "on": True, "value": 50}], want="flags")
    assert hero.hp == 99 and type(hero.hp) is int and hero.bag["coins"] == 7 and glob.gold == 50
    glob.gold = 1
    g["step"]()
    assert glob.gold == 50
    r = reply(g, cmds=[{"op": "speed", "value": 3}, {"op": "pause", "value": True}], want="main")
    m = r["state"]["main"]
    assert g["Engine"].time_scale == 3 and g["tree"].paused and m["scene"] == "res://town.tscn" and m["screens"] == ["/root/Town/Debug"], m
    reply(g, cmds=[{"op": "show", "id": m["screens"][0]}])
    assert panel.visible
    reply(g, cmds=[{"op": "hide"}, {"op": "goto", "id": "res://cave.tscn"}])
    assert not panel.visible and g["tree"].scene_changed == "res://cave.tscn"
    # Сцену загрузили заново: заморозка находит то же место
    g["frozen"][ids["Hero.hp"]] = 77
    hero._live = False
    scene._kids.remove(hero)
    new = scene.add(Node("Hero", hp=1))
    new._script, new.names = Obj(), ("hp",)
    for _ in range(4):
        g["step"](400)
    assert new.hp == 77


def test_guess(v):
    # Другое число и заглавные буквы: перевод тот же, программу не спрашиваем
    hud = Control("Hud")
    a, b, c = hud.add(Label("a", text="Day 6")), hud.add(Label("b", text="SLEEP")), hud.add(Label("c", text="Room 3 of 4"))
    g = world(v, {"Day 5": "День 5", "Sleep": "Сон", "Room 2 of 2": "Комната 2 из 2"}, hud)
    g["step"]()
    assert (a.xl, b.xl, c.xl) == ("День 6", "СОН", "Room 3 of 4"), (a.xl, b.xl, c.xl)
    g["step"](500)
    assert reply(g)["missed"] == ["Room {0} of {1}"], g["http"].calls


def test_link(v):
    hud = Label("a", text="Lost and found")
    g = world(v, {}, hud)
    for _ in range(3):
        g["step"](500)
    # Программа не ответила: строки не пропадают
    g["done"](2, 0, A(), Body(b""))
    g["step"](1100)
    assert g["http"].calls[-1]["missed"] == ["Lost and found"]
    g["done"](0, 404, A(), Body(b""))
    n = len(g["http"].calls)
    g["step"](5000)
    assert g["dead"] and len(g["http"].calls) == n
    # Игра запущена без программы: перевод есть, связи нет
    g = world(v, {"Lost and found": "Бюро находок"}, Label("a", text="Lost and found"), link="")
    g["step"]()
    assert g["http"] is None and g["tree"].current_scene.xl == "Бюро находок"


if __name__ == "__main__":
    for v in (3, 4):
        for name, f in sorted(globals().items()):
            if name.startswith("test_"):
                f(v)
    print("ok")

"""Модуль Ren'Py на поддельном движке. Запуск: python tests/test_renpy_hook.py"""
import json, os, struct, sys, tempfile, types

here = os.path.dirname(os.path.abspath(__file__))
src = open(os.path.join(here, "..", "hooks", "renpy_hook.py"), encoding="utf-8").read()
root = tempfile.mkdtemp()
os.mkdir(os.path.join(root, "ob_translation"))
json.dump({"entries": [
    {"src": "Hello [name]", "tr": "Привет [name]", "status": "done"},
    {"src": "Bad", "tr": "Плохо", "status": "broken"}]},
    open(os.path.join(root, "ob_translation", "ru.json"), "w", encoding="utf-8"))


class Store(dict):
    ever_been_changed = {"gold", "met", "hero", "bag", "_hidden"}


class Hero(object):
    def __init__(self):
        self.hp = 5


Hero.__module__ = "store"
d = Store(gold=1.5, met=False, hero=Hero(), bag={"key": 1}, _hidden=1)


class Module(object):
    def __setattr__(self, k, v):
        d[k] = v


r = types.ModuleType("renpy")
r.config = types.SimpleNamespace(rollback_enabled=False, hard_rollback_limit=10, basedir=root, say_menu_text_filter=None, font_replacement_map={}, periodic_callbacks=[])
r.translation = types.SimpleNamespace(translate_string=lambda s, language=None: {"Native": "Родной"}.get(s, s))
r.python = types.SimpleNamespace(store_dicts={"store": d})
r.store = Module()
node = lambda f, n: types.SimpleNamespace(filename=f, linenumber=n)
r.game = types.SimpleNamespace(contexts=[1], script=types.SimpleNamespace(namemap={
    "beach": node("game/b.rpy", 5), "start": node("game/a.rpy", 9), "_ask": node("game/a.rpy", 1), "after_load": node("renpy/common/x.rpy", 1), ("game/a.rpy", 1, 2): node("game/a.rpy", 2)}), preferences=types.SimpleNamespace(skip_unseen=False, text_cps=30, transitions=2))
calls = []


class Jump(Exception):
    pass


def jump(kind):
    def go(name):
        raise Jump(kind, name)
    return go


r.exports = types.SimpleNamespace(restart_interaction=lambda: calls.append(1), jump=jump("here"), jump_out_of_context=jump("out"))


def font(codes):
    seg = [(c, c) for c in codes] + [(0xffff, 0xffff)]
    n = len(seg)
    sub = struct.pack(">HHHHHHH", 4, 0, 0, n * 2, 0, 0, 0) + b"".join(struct.pack(">H", e) for _, e in seg) + b"\0\0" + b"".join(struct.pack(">H", s) for s, _ in seg)
    cmap = struct.pack(">HHHHI", 0, 1, 3, 1, 12) + sub
    return b"\0\1\0\0" + struct.pack(">HHHH", 1, 0, 0, 0) + b"cmap" + struct.pack(">III", 0, 28, len(cmap)) + cmap


files = {"latin.ttf": font([0x41]), "cyr.ttf": font([0x41, 0x416, 0x457]), "ru.ttf": font([0x41, 0x416]), "icons.ttf": font([0xe001])}
import io
r.loader = types.SimpleNamespace(load=lambda n, directory=None: io.BytesIO(files[n]))
sys.modules["renpy"] = r
m = types.ModuleType("hook")
exec(compile(src.replace("__FONT__", "''", 1).replace("__LETTERS__", "u'Жї'", 1).replace("__LINK__", '(1, "t")', 1).replace("__LANG__", '"ru"', 1).replace("__FROM__", "None", 1), "hook", "exec"), m.__dict__)
m.post = lambda obj: (_ for _ in ()).throw(IOError())
m.time = types.SimpleNamespace(sleep=lambda s: (_ for _ in ()).throw(SystemExit()), time=__import__("time").time)
m.start()

t = r.translation.translate_string
assert t("Hello [name]") == "Привет [name]"
assert t("  Hello [name]") == "  Привет [name]"
assert t("Bad") == "Bad" and t("Native") == "Родной"
t("New line"); t("New line"); t("..."); t("Привет [name]")
with m.lock:
    assert [x for x in m.box["missed"]].count("New line") == 1 and "..." not in m.box["missed"] and "Привет [name]" not in m.box["missed"]
assert r.config.say_menu_text_filter("Hello [name]") == "Привет [name]"
f = r.config.font_replacement_map
assert f.get(("latin.ttf", True, False), None) == ("DejaVuSans.ttf", True, False)
assert f.get(("cyr.ttf", False, False), 7) == 7 and f.get(("missing.ttf", 0, 0), 8) == 8
if not hasattr(r, "text"):
    r.text = types.SimpleNamespace()
r.text.font = types.SimpleNamespace(image_fonts={("drawn", 20, False, False): types.SimpleNamespace(chars={"A": 1})})
# Нет украинской буквы, номер внутри файла, шрифт-картинка: заменяем. Значки оставляем
for name in ("ru.ttf", "0@latin.ttf", "drawn"):
    assert f.get((name, 0, 0), None) == ("DejaVuSans.ttf", 0, 0), name
assert f.get(("icons.ttf", 0, 0), 9) == 9
m.FONT = "always"
assert f.get(("cyr.ttf", 0, 0), 7) == ("DejaVuSans.ttf", 0, 0) and f.get(("icons.ttf", 0, 0), 9) == 9
m.FONT = m.OWN = "own.ttf"
assert f.get(("cyr.ttf", 0, 0), 7) == f.get(("DejaVuSans.ttf", 0, 0), 7) == ("own.ttf", 0, 0) and f.get(("own.ttf", 0, 0), 5) == 5
m.FONT, m.OWN = "", None

m.box["want"] = "vars"
m.box["cmds"] = [{"op": "set", "id": '["gold"]', "value": 9}, {"op": "set", "id": '["hero", "a", "hp"]', "value": 77},
                 {"op": "freeze", "id": '["bag", "k", "key"]', "on": True, "value": 4}, {"op": "set", "id": '["met"]', "value": 1}, {"op": "instant", "value": True}]
r.config.periodic_callbacks[0]()
assert d["gold"] == 9.0 and isinstance(d["gold"], float) and d["hero"].hp == 77 and d["bag"]["key"] == 4 and d["met"] is True
assert r.game.preferences.text_cps == 0 and calls
names = {v["name"]: v["value"] for v in m.box["state"]["vars"]}
assert names == {"gold": 9.0, "hero.hp": 77, "bag.key": 4}, names
json.dumps(m.box["state"])
# Сцены: метки движка и служебные не показываем, переход обязан дойти до Ren'Py
assert m.snapshot("rooms")["rooms"] == ["start", "beach"]
def go(name):
    m.box["cmds"] = [{"op": "goto", "id": name}]
    try:
        m.tick()
    except Jump as e:
        return e.args
assert go("beach") == ("here", "beach") and go("missing") is None
r.game.contexts.append(2)
assert go("start") == ("out", "start")

# Язык автора: движок уже перевёл строку сам, переводим дальше его перевод
r2 = r.translation
r2.translate_string = lambda s, language=None: {"Привет": "Hello [name]", "Дверь": "Door"}.get(s, s)
langs = []
r2.change_language = r.exports.change_language = lambda language, force=False: langs.append((language, force))
r.config.say_menu_text_filter = None
del r._ob_octopus
m = types.ModuleType("hook2")
exec(compile(src.replace("__FONT__", "''", 1).replace("__LETTERS__", "u'Жї'", 1).replace("__LINK__", '(1, "t")', 1).replace("__LANG__", '"ru"', 1).replace("__FROM__", '"english"', 1), "hook", "exec"), m.__dict__)
m.threading = types.SimpleNamespace(Thread=lambda target: types.SimpleNamespace(start=lambda: None))
m.start()
r.exports.change_language("japanese", force=True)
assert langs == [("english", True)]
assert r2.translate_string("Привет") == "Привет [name]" and r2.translate_string("Дверь") == "Door"
say = r.config.say_menu_text_filter
assert say("Come in!") == "Come in!"
# В кавычках персонажа это та же реплика, второй раз её не шлём
assert r2.translate_string(u"“Come in!”") == u"“Come in!”"
assert m.box["missed"] == ["Door", "Come in!", u"“Come in!”"][:2], m.box["missed"]
m.learn("Come in!", "Входи!")
# Другая строка с теми же словами: по кускам не переводим
assert r2.translate_string(u"Come in! Now") == u"Come in! Now"
assert r2.translate_string(u"“Come in!”") == u"“Входи!”"

# Имя говорящего: игра собирает из него картинку, на экране оно переведено
class Adv(object):
    def prefix_suffix(self, thing, prefix, body, suffix):
        return "".join(r.substitutions.substitute(x)[0] for x in (prefix, body, suffix))


class Text(object):
    def set_text(self, s, scope=None):
        self.text = s if scope is None else r.substitutions.substitute(s, scope)[0]


def substitute(s, scope=None, force=False, translate=True):
    if translate:
        s = r2.translate_string(s)
    n = s
    for k, v in (scope or {}).items():
        n = n.replace("[" + k + "]", v)
    return n, n != s


r.character = types.SimpleNamespace(ADVCharacter=Adv)
r.text = types.SimpleNamespace(text=types.SimpleNamespace(Text=Text))
r.substitutions = types.SimpleNamespace(substitute=substitute)
m.learn("Emily", "Эмили")
m.hook_names(); m.hook_screen()
def shown(s, **scope):
    x = Text(); x.set_text(s, scope); return x.text
who = Adv().prefix_suffix("who", "", "Emily", "")
assert who == "Emily" and who.lower() + "box.png" == "emilybox.png" and shown(who) == "Эмили"
who = Adv().prefix_suffix("who", "{b}", "Emily", "{/b}")
assert who == "{b}Emily{/b}" and shown(who) == "{b}Эмили{/b}" and shown("[who]", who=who) == "{b}Эмили{/b}"
x = Text(); x.set_text(who); assert x.text == "{b}Эмили{/b}"
assert r.substitutions.substitute("[who]box.png", {"who": "Emily"}, translate=False)[0] == "Emilybox.png"
assert Adv().prefix_suffix("what", "", "Come in!", "") == "Входи!"
n = len(m.box["missed"])
r2.translate_string("images/box.png"); r2.translate_string("Couldn't find file 'a.png'.")
assert len(m.box["missed"]) == n

# Читы
per = types.SimpleNamespace(gallery=False, _seen_ever={}, _seen_images={})
r.game.persistent = per
r.config.console = False
r.game.preferences.afm_enable, r.game.preferences.afm_time = False, 0
r.display = types.SimpleNamespace(image=types.SimpleNamespace(images={("mia", "smile"): 1}), screen=types.SimpleNamespace(screens={
    ("gallery", None): types.SimpleNamespace(parameters=None, ast=types.SimpleNamespace(location=("game/s.rpy", 1))),
    ("say", None): types.SimpleNamespace(parameters=None, ast=None), ("item", None): types.SimpleNamespace(parameters=types.SimpleNamespace(parameters=[("x", None)]), ast=None)}))
shown = []
r.exports.show_screen = shown.append
m.box["cmds"] = [{"op": "set", "id": '["persistent", "a", "gallery"]', "value": True}, {"op": "unlock"}, {"op": "show", "id": "gallery"},
                 {"op": "console", "value": True}, {"op": "choices", "value": True}, {"op": "afm", "value": True}]
m.box["want"] = "main"
m.tick()
assert per.gallery is True and per._seen_ever["start"] is True and per._seen_images == {("mia", "smile"): True} and shown == ["gallery"]
s = m.snapshot("main")["main"]
assert s["console"] and s["choices"] and s["afm"] and s["screens"] == ["gallery"], s
assert "persistent.gallery" in [v["name"] for v in m.snapshot("flags")["flags"]]

# Другое число и заглавные буквы: перевод тот же, программу не спрашиваем
m.learn(u"{size=30}Day 5{/size}", u"{size=30}День 5{/size}")
m.learn(u"Sleep", u"Сон")
m.box["missed"] = []
assert m.find("{size=30}Day 12{/size}") == "{size=30}День 12{/size}"
assert m.find("{size=20}Day 12{/size}") is None and m.find("SLEEP") == "СОН"
for s in ("Score: 10", "Score: 11", "[name]", "{#file_time}Monday, 5", "{b}{/b}"):
    m.miss(s)
assert m.box["missed"] == ["Score: {0}"], m.box["missed"]
m.learn(u"Score: {0}", u"Счёт: {0}")
assert m.find("Score: 1,250") == "Счёт: 1,250"
# Весь текст из памяти движка: по порядку сцен, без меток движка и чужих языков
store = types.SimpleNamespace(e=type("ADVCharacter", (), {})(), n=None)
store.e.name = u"Eileen"
r.store, was = store, r.store
say = lambda f, n, what, who=None: types.SimpleNamespace(filename=f, linenumber=n, what=what, who=who)
text = lambda s, style="text", **k: types.SimpleNamespace(positional=[s], style=style, children=[], **k)
r.game.script.namemap = {
    ("b", 1): say("game/b.rpy", 1, u"Second scene.", '"Bob"'), ("a", 2): say("game/a.rpyc", 2, u"First [name] line.", "e"), ("a", 3): say("game/a.rpyc", 3, u"First [name] line."),
    ("a", 4): types.SimpleNamespace(filename="game/a.rpyc", linenumber=4, items=[(u"Go left", "True", []), (u"...", "True", None)]),
    ("t", 1): say("game/tl/french/a.rpy", 1, u"Bonjour"), ("c", 1): say("renpy/common/x.rpy", 1, u"Engine words"),
    ("s", 1): types.SimpleNamespace(filename="game/s.rpy", linenumber=1, screen=types.SimpleNamespace(positional=None, children=[
        text('"Score"'), text('_("Close")', "button"), text('"bg.png"'), text('"K_x"', None), text("points"),
        types.SimpleNamespace(entries=[("True", types.SimpleNamespace(children=[text("'Deep'")]))])]))}
m.FROM = None
assert m.gather() == [[u"First [name] line.", u"Eileen"], [u"Go left", u""], [u"Second scene.", u"Bob"], [u"Score", u""], [u"Close", u""], [u"Deep", u""], [u"Eileen", u""]], m.gather()
# Перевод идёт с языка автора: берём его реплики, а не исходные
m.FROM = "french"
assert [x[0] for x in m.gather()][:2] == [u"Go left", u"Score"] and u"Bonjour" in [x[0] for x in m.gather()]
m.FROM = None
# Программа попросила: текст уходит частями, при обрыве связи не теряется
sent = []
def answer(obj):
    if len(sent) == 1:
        sent.append(None)
        raise IOError()
    sent.append(obj)
    return {"tr": [], "rev": 0, "want": "", "cmds": [{"op": "tell"}] if len(sent) == 1 else []}
naps = []
def nap(s):
    naps.append(s)
    if len(naps) > 4:
        raise SystemExit()
keep_post, keep_time, m.post, m.time = m.post, m.time, answer, types.SimpleNamespace(sleep=nap, time=m.time.time)
m.box["cmds"] = []
try:
    m.loop()
except SystemExit:
    pass
assert [len(x["told"]) for x in sent if x and "told" in x] == [7] and m.box["cmds"] == []
m.post, m.time, r.store = keep_post, keep_time, was
# Игра в окне: ставим сразу и ещё раз после запуска, иначе верх возьмёт значение автора
r.config.start_callbacks = []
r.game.preferences.fullscreen = True
del r._ob_octopus
m.start()
assert r.game.preferences.fullscreen and not r.config.start_callbacks
os.environ["OCTOPUS_WINDOWED"] = "1"
del r._ob_octopus
m.start()
assert r.game.preferences.fullscreen is False
r.game.preferences.fullscreen = True
r.config.start_callbacks[0]()
assert r.game.preferences.fullscreen is False
print("renpy hook ok")

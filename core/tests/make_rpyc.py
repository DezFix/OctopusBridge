"""Собирает выдуманные .rpyc для тестов: python core/tests/make_rpyc.py"""
import os, pickle, struct, sys, types, zlib

mods = {}
sys.modules["renpy"] = types.ModuleType("renpy")


def node(module, name):
    m = mods.setdefault(module, types.ModuleType(module))
    sys.modules[module] = m
    if not hasattr(m, name):
        setattr(m, name, type(name, (object,), {"__module__": module}))
    return getattr(m, name)


def make(kind, module="renpy.ast", **kw):
    o = node(module, kind)()
    o.__dict__.update(kw)
    return o


def code(src):
    # Ren'Py хранит код кортежем: версия, текст, место, режим
    o = make("PyCode")
    type(o).__getstate__ = lambda s: (1, s.src, ("game/script.rpy", 1), "exec")
    o.src = src
    return o


def save(name, stmts):
    body = zlib.compress(pickle.dumps(({"version": 1}, stmts), 2))
    head = b"RENPY RPC2"
    at = len(head) + 24
    here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")
    os.makedirs(here, exist_ok=True)
    with open(os.path.join(here, name), "wb") as f:
        f.write(head + struct.pack("<III", 1, at, len(body)) + struct.pack("<III", 0, 0, 0) + body)


def say(what):
    return make("Say", who="e", what=what)


save("main.rpyc", [
    make("Define", code=code('Character("Мадока", image="madoka")')),
    make("Python", code=code('renpy.notify(_("Сохранено"))')),
    make("Python", code=code('phone.add("Встретимся у моста", "bridge")')),
    make("Label", name="start", block=[
        make("Translate", identifier="start_aaaa", language=None, block=[say("Первая реплика")]),
        make("TranslateSay", identifier="start_bbbb", language=None, who="e", what="Вторая реплика"),
        make("Menu", items=[("Да, пойдём", "True", [])]),
    ]),
    make("Say", who="\"Продавец\"", what="Играть дальше"),
])
save("english.rpyc", [
    make("Translate", identifier="start_aaaa", language="english", block=[say("First line")]),
    make("TranslateString", language="english", old="Да, пойдём", new="Yes, let's go"),
    make("TranslateString", language="english", old="Играть дальше", new="Play on"),
    make("TranslateString", language="english", old="Мадока", new="Madoka"),
])
save("cast.rpyc", [
    make("Define", varname="e", code=code('Character("Eileen", color="#fff")')),
    make("Python", code=code('l = Character("Lucy")')),
    make("Label", name="start", block=[
        make("Say", who="e", what="Hello there"),
        make("Say", who="l", what="Good day"),
        make("Say", who='"Trader"', what="Buy something"),
        make("Say", who=None, what="It was dark"),
        make("Say", who="e", what="I am so glad"),
    ]),
])

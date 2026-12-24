extends Node
# OctopusBridge: перевод и читы для Godot. Файл создаёт программа.
# Строка с пометкой 3 или 4 в конце остаётся только для своей версии движка.
# Выражения нарочно простые: так их понимают и Godot 3, и все Godot 4.

# Адрес программы. Пусто: игра запущена сама по себе
const LINK = __LINK__
# Готовый перевод. Пусто: перевод убран из игры
const FILE = __FILE__
const LANG = __LANG__
# Язык автора, с которого сделан перевод. Пусто: не вмешиваемся
const FROM = __FROM__
# Игра включена на другом языке автора: его строки и что показать вместо них
const SAME = __SAME__
# Шрифт: пусто: помочь, если нет букв, always, off. OWN: свой файл человека
const FONT = __FONT__
const OWN = __OWN__
const LETTERS = __LETTERS__
const SCENES = __SCENES__

var table = {}
# Наши переводы: увидев такой текст, второй раз его не переводим
var shown = {}
# Догадки по общему виду: другое число, заглавные буквы. Точный перевод важнее
var loose_words = {}
var cache = {}
# Фразы с подстановками, разложенные по первым буквам
var heads = {}
var loose = []
var asked = {}
var missed = []
var sent = []
var cmds = []
var refs = {}
var frozen = {}
var state = {}
var nodes = {}
var queue = []
var place = 0
var turn = 1
var rev = 0
var want = ""
var ours = null
var inside = false
var thread = null
var http = null
var busy = false
var dead = false
var fails = 0
var next_call = 0
var next_state = 0
var next_check = 0
var forced = 0
var added = false
var speed = 0.0
var opened = []
var fonts = {}
var props = {}
var letter_font = null
var rx_codes = null
var rx_numbers = null
var rx_tags = null


# Движок сам спрашивает у словаря каждую надпись, а в игре остаётся
# исходный текст: проверки автора вроде `button.text == "Yes"` не ломаются
class ObOctopusWords extends Translation:
	var home = null

	func _get_message(src):  #3
	func _get_message(src, _context):  #4
		return self.home.answer(str(src))


func _ready():
	set("pause_mode", 2)  #3
	set("process_mode", 3)  #4
	thread = this_thread()
	rx_codes = regex("%%|%[+0-]*[0-9]*(?:[.][0-9]+)?[sdfcxXov]|[{][^{}\\n]*[}]")
	rx_numbers = regex("\\[[^\\[\\]\\n]*\\]|[0-9]+(?:[.,:][0-9]+)*")
	rx_tags = regex("\\[[^\\[\\]\\n]*\\]")
	if FILE != "":
		load_table()
		ours = ObOctopusWords.new()
		ours.home = self
		own_language()
	get_tree().connect("node_added", self, "watch")  #3
	get_tree().connect("node_added", Callable(self, "watch"))  #4
	walk(get_tree().get_root())
	if LINK != "":
		http = HTTPRequest.new()
		http.set("use_threads", true)
		http.set("timeout", 10)
		http.connect("request_completed", self, "done")  #3
		http.connect("request_completed", Callable(self, "done"))  #4
		add_child(http)
	print("ob_octopus: started")


func _process(_delta):
	var now = ticks()
	if FILE != "" or LINK != "":
		look_around(now)
	if now >= next_check:
		next_check = now + 1000
		own_language()
	while cmds.size() > 0:
		run(cmds.pop_front())
		next_state = 0
	if speed > 0.0 and Engine.time_scale != speed:
		Engine.time_scale = speed
	keep(now)
	if http != null and not busy and not dead and now >= next_call:
		if want != "" and now >= next_state:
			next_state = now + 700
			snapshot()
		call_home()


func ticks():
	return OS.get_ticks_msec()  #3
	return Time.get_ticks_msec()  #4


func this_thread():
	# В самых старых Godot 3 номер потока не узнать
	return OS.call("get_thread_caller_id") if OS.has_method("get_thread_caller_id") else null


func regex(text):
	var r = RegEx.new()
	r.compile(text)
	return r


# ── Словарь ──
func read_file(path):
	var f = File.new()  #3
	if f.open(path, File.READ) != OK:  #3
		return null  #3
	var f = FileAccess.open(path, FileAccess.READ)  #4
	if f == null:  #4
		return null  #4
	var text = f.get_as_text()
	f.close()  #3
	return parse(text)


func load_table():
	var data = read_file(FILE)
	if typeof(data) != TYPE_DICTIONARY or not data.has("entries"):
		return
	for e in data["entries"]:
		if e.has("status") and e.has("tr") and (e["status"] == "done" or e["status"] == "edited"):
			if e["tr"] != "":
				learn(e["src"], e["tr"])
	var same = read_file(SAME) if SAME != "" else null
	if typeof(same) != TYPE_ARRAY:
		return
	for p in same:
		if not table.has(p[0]):
			learn(p[0], p[1])


func parse(text):
	return JSON.parse(text).result  #3
	return JSON.parse_string(text)  #4


func learn(src, to):
	var known = table.has(src)
	table[src] = to
	shown[to] = true
	if to.find("[") >= 0:
		shown[rx_tags.sub(to, "", true)] = true
	cache.clear()
	turn += 1
	if rx_codes.search(src) == null:
		guess(src, to)
		return
	if known:
		for list in heads.values() + [loose]:
			for p in list:
				if p["src"] == src:
					p["tr"] = to
		return
	pattern(src, to)


func guess(src, to):
	if src.find("[") < 0 and src.to_upper() != src:
		loose_words[src.to_upper()] = to.to_upper()
	var a = numbers(src)
	var b = numbers(to)
	if a[1].size() == 0 or a[1].size() != b[1].size():
		return
	var out = b[0]
	var used = []
	for i in range(b[1].size()):
		var k = a[1].find(b[1][i])
		if k < 0 or used.has(k):
			return
		used.append(k)
		out = out.replace("{" + str(i) + "}", "{=" + str(k) + "}")
	loose_words[a[0]] = out.replace("{=", "{")


# «Gold: %d» в файлах, «Gold: 120» на экране: узнаём по постоянной части
func pattern(src, to):
	var body = "(?s)^"
	var names = []
	var head = ""
	var solid = ""
	var begin = 0
	for m in rx_codes.search_all(src):
		var part = src.substr(begin, m.get_start(0) - begin)
		var code = m.get_string(0)
		begin = m.get_end(0)
		if code == "%%":
			part += "%"
		solid += part
		body += quote(part)
		if names.size() == 0:
			head += part
		if code != "%%":
			body += "(.+?)"
			names.append(code)
	var tail = src.substr(begin, src.length() - begin)
	solid += tail
	body += quote(tail) + "$"
	# «%s: %s» подошло бы к чему угодно
	if names.size() == 0 or not letters(solid) or solid.strip_edges().length() < 3:
		return
	var p = {"src": src, "tr": to, "body": body, "names": names, "rx": null}
	if head.length() < 3:
		loose.append(p)
		return
	var key = head.substr(0, 3)
	if not heads.has(key):
		heads[key] = []
	heads[key].append(p)


func quote(s):
	var out = ""
	for i in range(s.length()):
		var c = s.substr(i, 1)
		if "\\^$.|?*+()[]{}".find(c) >= 0:
			out += "\\"
		out += c
	return out


# Число в надписи меняется, а перевод у неё один
func numbers(s):
	var out = ""
	var list = []
	var begin = 0
	for m in rx_numbers.search_all(s):
		var piece = m.get_string(0)
		if piece.begins_with("["):
			continue
		out += s.substr(begin, m.get_start(0) - begin) + "{" + str(list.size()) + "}"
		list.append(piece)
		begin = m.get_end(0)
	return [out + s.substr(begin, s.length() - begin), list]


func find(s):
	if table.has(s):
		return table[s]
	if cache.has(s):
		return cache[s]
	var r = null
	var k = s.strip_edges()
	if k != "":
		if table.has(k):
			r = table[k]
		if r == null and loose_words.has(k):
			r = loose_words[k]
		if r == null:
			r = by_numbers(k)
		if r == null:
			r = by_pattern(k)
		if r == null and k.find("\n") >= 0:
			r = by_lines(k)
		if r != null and k != s:
			var i = s.find(k)
			r = s.substr(0, i) + r + s.substr(i + k.length(), s.length() - i - k.length())
	if cache.size() > 5000:
		cache.clear()
	cache[s] = r
	if r != null:
		shown[r] = true
	return r


func by_numbers(k):
	var n = numbers(k)
	if n[1].size() == 0:
		return null
	var r = null
	if table.has(n[0]):
		r = table[n[0]]
	elif loose_words.has(n[0]):
		r = loose_words[n[0]]
	else:
		return null
	for i in range(n[1].size()):
		r = r.replace("{" + str(i) + "}", n[1][i])
	return r


func by_pattern(k):
	var key = k.substr(0, 3)
	if heads.has(key):
		var r = match_any(heads[key], k)
		if r != null:
			return r
	return match_any(loose, k)


func match_any(list, k):
	for p in list:
		if p["rx"] == null:
			p["rx"] = regex(p["body"])
		var m = p["rx"].search(k)
		if m == null:
			continue
		var names = p["names"].duplicate()
		var got = []
		for i in range(names.size()):
			var v = m.get_string(i + 1)
			got.append(table[v] if table.has(v) else v)
		var out = ""
		var begin = 0
		for c in rx_codes.search_all(p["tr"]):
			var code = c.get_string(0)
			out += p["tr"].substr(begin, c.get_start(0) - begin)
			begin = c.get_end(0)
			var i = names.find(code)
			if code == "%%":
				out += "%"
			elif i >= 0:
				out += got[i]
				names[i] = null
			else:
				out += code
		return out + p["tr"].substr(begin, p["tr"].length() - begin)
	return null


func by_lines(k):
	var out = ""
	var some = false
	for line in k.split("\n"):
		var t = line
		if letters(line) and not shown.has(line):
			t = find(line)
			if t == null:
				return null
			some = true
		out += t + "\n"
	return out.substr(0, out.length() - 1) if some else null


func letters(s):
	if s.to_lower() != s.to_upper():
		return true
	for i in range(s.length()):
		if code_at(s, i) > 11904:
			return true
	return false


func code_at(s, i):
	return s.ord_at(i)  #3
	return s.unicode_at(i)  #4


# Вопрос движка: что показать вместо этой строки
func answer(src):
	# Сцены грузятся и в других потоках, а словарь в это время мог бы меняться
	if inside or this_thread() != thread:
		return ""
	var t = find(src)
	if t == null:
		var own = says(src)
		if own != src:
			t = find(own)
	return "" if t == null else t


# Что показала бы сама игра: у неё могут быть свои ключи и языки
func says(raw):
	inside = true
	var r = str(TranslationServer.translate(raw))
	inside = false
	return r


func own_language():
	if ours == null:
		return
	if FROM != "" and TranslationServer.get_locale() != FROM and forced < 20:
		forced += 1
		TranslationServer.set_locale(FROM)
	if not added or ours.locale != TranslationServer.get_locale():
		if added:
			TranslationServer.remove_translation(ours)
		added = true
		ours.locale = TranslationServer.get_locale()
		TranslationServer.add_translation(ours)


# ── Надписи на экране ──
func walk(top):
	var stack = [top]
	while stack.size() > 0:
		var n = stack.pop_back()
		watch(n)
		for c in n.get_children():
			stack.append(c)


func kind(n):
	if n is RichTextLabel:
		return "rich"
	if n is Label or n is Button or n.is_class("Label3D"):
		return "text"
	if n is ItemList or n is PopupMenu:
		return "items"
	if n is LineEdit:
		return "hint"
	if n is Control and tip(n) != "":
		return "tip"
	return ""


func tip(n):
	return str(n.get("hint_tooltip"))  #3
	return str(n.get("tooltip_text"))  #4


func watch(n):
	if n == self or n == http:
		return
	var k = kind(n)
	if k == "":
		return
	var i = n.get_instance_id()
	if nodes.has(i):
		return
	nodes[i] = {"node": n, "kind": k, "raw": null, "at": 0, "turn": 0, "src": "", "out": "", "built": false, "v": -1, "vt": 0, "len": 0, "font": false}
	queue.append(i)


# За кадр смотрим столько, сколько успеваем за полторы миллисекунды
func look_around(now):
	var stop = usec() + 1500
	var left = min(queue.size(), 300)
	while left > 0 and usec() < stop:
		left -= 1
		if place >= queue.size():
			place = 0
		var i = queue[place]
		var st = nodes[i]
		var n = st["node"]
		if not is_instance_valid(n) or not n.is_inside_tree():
			nodes.erase(i)
			queue[place] = queue[queue.size() - 1]
			queue.pop_back()
			continue
		place += 1
		if visible_now(n):
			look(st, n, now)


func usec():
	return OS.get_ticks_usec()  #3
	return Time.get_ticks_usec()  #4


func visible_now(n):
	if n.has_method("is_visible_in_tree"):
		return n.is_visible_in_tree()
	return n.is_visible() if n.has_method("is_visible") else true


func look(st, n, now):
	var k = st["kind"]
	if k == "items":
		return items(st, n, now)
	var raw = text_of(st, n)
	if raw != st["raw"]:
		st["raw"] = raw
		st["at"] = now
		st["turn"] = 0
	if k == "rich" or n is Label:
		reveal(st, n, now)
	if st["turn"] == turn:
		return
	if raw == "" or not letters(raw):
		st["turn"] = turn
		return
	if st["out"] != "" and raw == st["out"]:
		# Сюда перевод записали мы. Человек мог его исправить
		var again = find(st["src"])
		if again != null and again != raw:
			st["out"] = again
			write(st, n, again)
		st["turn"] = turn
		return
	var s = says(raw)
	var t = find(s)
	if t == null and shown.has(s):
		st["turn"] = turn
		return
	if t == null:
		# Реплику часто печатают по буквам: ждём, пока она допишется
		if now - st["at"] > 400:
			report(s)
			st["turn"] = turn
		return
	st["src"] = s
	st["len"] = length_of(s)
	st["turn"] = turn
	if k == "hint" or k == "tip":
		return
	apply(st, n, raw, t)
	dress(st, n)


func text_of(st, n):
	var k = st["kind"]
	if k == "hint":
		return str(n.get("placeholder_text"))
	if k == "tip":
		return tip(n)
	if k == "rich":
		if n.bbcode_enabled and n.bbcode_text != "":  #3
			return n.bbcode_text  #3
		# Автор дописывает текст по кусочкам, и в свойстве text его нет  #4
		var whole = n.get_parsed_text()  #4
		st["built"] = whole != "" and (n.text == "" or grown(whole, n.text) or grown(whole, str(TranslationServer.translate(n.text))))  #4
		if st["built"]:  #4
			return whole  #4
	return str(n.get("text"))


func grown(whole, part):  #4
	var a = plain(whole)  #4
	var b = plain(part)  #4
	return a != b and b != "" and a.begins_with(b)  #4


func apply(st, n, raw, t):
	if st["kind"] == "rich":
		if same(n, t):  #4
			return  #4
		if not st["built"]:  #4
			n.notification(2010)  #4
			if same(n, t):  #4
				return  #4
		st["out"] = t
		write(st, n, t)
		return
	if auto(n) and str(TranslationServer.translate(raw)) == t:
		n.notification(1010)  #3
		n.notification(2010)  #4
		return
	st["out"] = t
	write(st, n, t)


func same(n, t):  #4
	return plain(n.get_parsed_text()) == plain(t)  #4


func plain(s):
	return rx_tags.sub(s, "", true).replace(" ", "").replace("\n", "").replace("\t", "")


func length_of(s):
	return plain(s).length()  #3
	return rx_tags.sub(s, "", true).length()  #4


func write(st, n, t):
	if st["built"]:
		# В таком тексте бывают ссылки с выбором: их терять нельзя
		if n.get_signal_connection_list("meta_clicked").size() > 0:
			return
		n.set("text", "")
		n.clear()
		n.add_text(t)
		return
	if st["kind"] == "rich" and n.bbcode_enabled and n.bbcode_text != "":  #3
		n.bbcode_text = t  #3
		return  #3
	n.set("text", t)


func auto(n):
	if n.has_method("can_auto_translate"):
		return n.can_auto_translate()
	if n.has_method("is_auto_translating"):
		return n.is_auto_translating()
	return n.can_translate_messages()


# Игра печатает по буквам и считает буквы оригинала: у длинного перевода
# пропал бы конец. Когда печать остановилась, показываем его
func reveal(st, n, now):
	var v = n.visible_characters
	if v != st["v"]:
		st["v"] = v
		st["vt"] = now
		return
	if v <= 0 or st["len"] == 0 or now - st["vt"] < 300 or v < st["len"] - 2:
		return
	var total = n.get_total_character_count()
	if v < total:
		n.visible_characters = total
		st["v"] = total


func items(st, n, now):
	if st["turn"] == turn and st["len"] == n.get_item_count():
		return
	st["turn"] = turn
	st["len"] = n.get_item_count()
	var some = false
	for i in range(min(st["len"], 500)):
		var raw = str(n.get_item_text(i))
		if raw == "" or not letters(raw):
			continue
		var s = says(raw)
		var t = find(s)
		if t == null:
			if not shown.has(s):
				report(s)
			continue
		some = true
		if n is ItemList:  #3
			n.set_item_text(i, t)  #3
	if some:
		n.notification(1010)  #3
		n.notification(2010)  #4


func report(s):
	if http == null or FILE == "" or s.length() > 3000 or asked.has(s):
		return
	asked[s] = true
	var lines = s.split("\n")
	if lines.size() > 6:
		for line in lines:
			if not shown.has(line) and find(line) == null:
				report(line)
		return
	var k = numbers(s.strip_edges())[0]
	if not letters(k) or (k != s and asked.has(k)):
		return
	asked[k] = true
	for i in range(k.length()):
		var c = code_at(k, i)
		# Такие знаки ломают обмен с программой
		if c < 32 and c != 9 and c != 10 and c != 13:
			return
	missed.append(k)


# ── Шрифты: в чужих играх часто нет наших букв ──
func dress(st, n):
	if st["font"] or FONT == "off" or LETTERS == "" and FONT == "" and OWN == "":
		return
	st["font"] = true
	if not n is Control:
		return
	var names = ["font"]
	if st["kind"] == "rich":
		names = ["normal_font", "bold_font", "italics_font", "bold_italics_font", "mono_font"]
	for slot in names:
		var f = n.get_font(slot)  #3
		var f = n.get_theme_font(slot)  #4
		var own = n.get("label_settings")  #4
		if own != null and own.font != null:  #4
			f = own.font  #4
		if f == null:
			continue
		if FONT == "always" or OWN != "":
			n.add_font_override(slot, own_font(f))  #3
			if own != null:  #4
				own.font = own_font(f)  #4
			else:  #4
				n.add_theme_font_override(slot, own_font(f))  #4
			continue
		if fonts.has(f.get_instance_id()):
			continue
		if f is DynamicFont:  #3
			fonts[f.get_instance_id()] = f  #3
			f.add_fallback(font_data())  #3
		else:  #3
			n.add_font_override(slot, own_font(f))  #3
		fonts[f.get_instance_id()] = f  #4
		if not full(f):  #4
			var list = f.get_fallbacks().duplicate()  #4
			list.append(own_font(f))  #4
			f.set_fallbacks(list)  #4


func full(f):  #4
	for i in range(LETTERS.length()):  #4
		if not f.has_char(code_at(LETTERS, i)):  #4
			return false  #4
	return true  #4


func font_data():  #3
	if letter_font == null:  #3
		letter_font = DynamicFontData.new()  #3
		letter_font.font_path = OWN if OWN != "" else system_font()  #3
	return letter_font  #3


func system_font():  #3
	var file = "arial.ttf"  #3
	if LANG == "zh":  #3
		file = "msyh.ttc"  #3
	if LANG == "ja":  #3
		file = "msgothic.ttc"  #3
	if LANG == "ko":  #3
		file = "malgun.ttf"  #3
	return OS.get_environment("WINDIR").replace("\\", "/") + "/Fonts/" + file  #3


func own_font(old):
	var f = DynamicFont.new()  #3
	f.font_data = font_data()  #3
	f.size = old.size if old is DynamicFont else int(max(8, old.get_height() * 0.8))  #3
	return f  #3
	if letter_font == null:  #4
		if OWN != "":  #4
			letter_font = FontFile.new()  #4
			letter_font.load_dynamic_font(OWN)  #4
		else:  #4
			letter_font = SystemFont.new()  #4
			letter_font.font_names = PackedStringArray(["Segoe UI", "Arial", "Microsoft YaHei", "Meiryo", "Malgun Gothic"])  #4
	return letter_font  #4


# ── Читы ──
func fields(o):
	var s = o.get_script()
	if s == null:
		return []
	var i = s.get_instance_id()
	if not props.has(i):
		var list = []
		for p in o.get_property_list():
			if p["usage"] & PROPERTY_USAGE_SCRIPT_VARIABLE:
				list.append(p["name"])
		props[i] = list
	return props[i]


func take(box, key):
	if typeof(box) == TYPE_OBJECT:
		return box.get(key)
	return box[key]


func alive(box):
	return typeof(box) != TYPE_OBJECT or is_instance_valid(box)


func simple(v):
	var t = typeof(v)
	if t == 3:
		return not is_nan(v) and not is_inf(v)
	if t == TYPE_STRING:
		return v.length() <= 200
	return t == TYPE_BOOL or t == TYPE_INT


# Значения узлов со скриптом: сначала то, что живёт всю игру, потом сцена
func values():
	var out = []
	var been = {}
	var scene = get_tree().current_scene
	var stack = []
	if scene != null:
		stack.append(scene)
	for n in get_tree().get_root().get_children():
		if n != self and n != scene:
			stack.append(n)
	var left = 4000
	while stack.size() > 0 and left > 0 and out.size() < 4000:
		left -= 1
		var n = stack.pop_back()
		if n.get_script() != null:
			deep(out, been, n, str(n.name), str(n.get_path()), 0)
		for c in n.get_children():
			stack.append(c)
	return out


func deep(out, been, box, label, id, depth):
	var keys = []
	if typeof(box) == TYPE_OBJECT:
		if been.has(box.get_instance_id()):
			return
		been[box.get_instance_id()] = true
		keys = fields(box)
	elif typeof(box) == TYPE_DICTIONARY:
		keys = box.keys()
	else:
		keys = range(box.size())
	if keys.size() > 300:
		return
	for k in keys:
		var v = take(box, k)
		var title = label + "." + str(k)
		var path = id + ":" + str(k)
		if simple(v):
			refs[path] = [box, k]
			out.append({"id": path, "name": title, "value": v, "frozen": frozen.has(path)})
		elif depth < 3:
			var t = typeof(v)
			if t == TYPE_DICTIONARY or t == TYPE_ARRAY:
				deep(out, been, v, title, path, depth + 1)
			elif t == TYPE_OBJECT and is_instance_valid(v) and not v is Node:
				deep(out, been, v, title, path, depth + 1)


func put(id, value):
	if not refs.has(id):
		return false
	var box = refs[id][0]
	var key = refs[id][1]
	if not alive(box):
		return false
	var old = take(box, key)
	var t = typeof(old)
	# Тип исходного значения сохраняем: игра на него рассчитывает
	if t == TYPE_BOOL:
		value = true if value else false
	elif t == TYPE_INT:
		value = int(value)
	elif t == 3:
		value = float(value)
	elif t == TYPE_STRING:
		value = str(value)
	else:
		return false
	if old == value:
		return true
	if typeof(box) == TYPE_OBJECT:
		box.set(key, value)
	else:
		box[key] = value
	return true


func keep(now):
	var gone = false
	for id in frozen.keys():
		if not put(id, frozen[id]):
			gone = true
	if gone and now >= next_state:
		# Сцену загрузили заново: ищем значение на прежнем месте
		next_state = now + 700
		values()


func hidden_panels():
	var out = []
	var stack = [get_tree().get_root()]
	var left = 4000
	while stack.size() > 0 and left > 0 and out.size() < 60:
		left -= 1
		var n = stack.pop_back()
		if n is Control and not n.visible:
			if n.get_child_count() > 0:
				out.append(str(n.get_path()))
			continue
		for c in n.get_children():
			stack.append(c)
	return out


func scene_file():
	var s = get_tree().current_scene
	if s == null:
		return ""
	return s.filename  #3
	return s.scene_file_path  #4


func snapshot():
	if want == "main":
		var ready = 0
		for i in nodes.keys():
			if nodes[i]["src"] != "":
				ready += 1
		state = {"main": {"speed": Engine.time_scale, "paused": get_tree().paused, "scene": scene_file(), "screens": hidden_panels(), "opened": opened.size(),
			"info": [str(Engine.get_version_info()["string"]), nodes.size(), ready, table.size()]}}
	elif want == "rooms":
		state = {"rooms": SCENES}
	elif want == "vars" or want == "flags":
		var list = []
		for x in values():
			if (typeof(x["value"]) == TYPE_BOOL) == (want == "flags"):
				list.append(x)
		state = {want: list}


func run(c):
	var op = c["op"]
	if op == "set":
		put(c["id"], c["value"])
		if frozen.has(c["id"]):
			frozen[c["id"]] = c["value"]
	elif op == "freeze":
		if c["on"]:
			frozen[c["id"]] = c["value"]
		else:
			frozen.erase(c["id"])
	elif op == "speed":
		speed = float(c["value"])
	elif op == "pause":
		get_tree().paused = true if c["value"] else false
	elif op == "restart":
		get_tree().paused = false
		get_tree().reload_current_scene()
	elif op == "goto":
		if SCENES.has(c["id"]):
			get_tree().paused = false
			get_tree().change_scene(c["id"])  #3
			get_tree().change_scene_to_file(c["id"])  #4
	elif op == "show":
		var n = get_node_or_null(c["id"])
		if n != null:
			n.show()
			opened.append(n)
	elif op == "hide":
		for n in opened:
			if is_instance_valid(n):
				n.hide()
		opened = []


# ── Связь с программой ──
func call_home():
	busy = true
	sent = []
	while missed.size() > 0 and sent.size() < 300:
		sent.append(missed.pop_front())
	var body = {"rev": rev, "missed": sent, "state": state}
	state = {}
	var e = http.request(LINK, PoolStringArray(["Content-Type: application/json"]), false, HTTPClient.METHOD_POST, to_json(body))  #3
	var e = http.request(LINK, PackedStringArray(["Content-Type: application/json"]), HTTPClient.METHOD_POST, JSON.stringify(body))  #4
	if e != OK:
		lost()


func lost():
	busy = false
	missed = sent + missed
	sent = []
	fails += 1
	next_call = ticks() + 1000
	# Программу закрыли: игра спокойно идёт дальше
	if fails > 200:
		dead = true


func done(result, code, _headers, body):
	if result != 0 or code == 0:
		lost()
		return
	busy = false
	sent = []
	next_call = ticks() + 300
	if code != 200:
		fails += 1
		dead = code == 404 or fails > 200
		return
	var r = parse(body.get_string_from_utf8())
	if typeof(r) != TYPE_DICTIONARY:
		return
	fails = 0
	for p in r["tr"]:
		learn(p[0], p[1])
	rev = int(r["rev"])
	want = str(r["want"])
	for c in r["cmds"]:
		cmds.append(c)

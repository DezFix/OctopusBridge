# encoding: utf-8
# Скрипт для RPG Maker XP, VX и Ace на поддельном движке. Запуск: ruby core/tests/test_rgss_hook.rb
# Нужен любой Ruby. На сервере GitHub он уже есть.
require 'json'
require 'tmpdir'
require 'fileutils'

HOOK = File.expand_path('../hooks/rgss_hook.rb', __dir__)
$fails = 0
def same(want, got, what)
  return if want == got
  $fails += 1
  puts "#{what}: ждали #{want.inspect}, получили #{got.inspect}"
end

# Каждый движок в своём процессе: скрипт переделывает общие классы.
unless ARGV[0]
  ok = %w(ace vx xp).map { |k| system(RbConfig.ruby, __FILE__, k) }
  exit(1) unless ok.all?
  puts 'rgss hook ok'
  exit
end

class Rect
  attr_accessor :x, :y, :width, :height
  def initialize(x, y, w, h)
    @x, @y, @width, @height = x, y, w, h
  end
end
class Font
  attr_accessor :size, :name
  def initialize
    @size = 20
    @name = 'MS Gothic'
  end
end
class Bitmap
  attr_reader :font, :drawn, :width, :height
  def initialize(w, h)
    @width, @height, @font, @drawn = w, h, Font.new, []
  end

  def draw_text(*a)
    @drawn.push([a.find { |x| x.is_a?(String) }, font.size, font.name])
  end

  def text_size(s)
    Rect.new(0, 0, s.size * (font.name == 'Arial' ? font.size / 2 : font.size), font.size)
  end
end
module Graphics
  @n = 0
  class << self
    attr_reader :n
    def width
      544
    end

    def update
      @n += 1
    end
  end
end
class Thing
  attr_reader :id, :name, :description, :price
  def initialize(id, name)
    @id, @name, @description, @price = id, name, 'Heals a little.', 5
  end
end
class Table
  def initialize(v)
    @v = v
  end

  def [](i)
    @v[i]
  end

  def []=(i, v)
    @v[i] = v
  end
end
if ARGV[0] == 'ace'
  class Game_BattlerBase
    def auto_battle?
      false
    end
  end
end
class Game_Battler < (ARGV[0] == 'ace' ? Game_BattlerBase : Object)
  attr_reader :hp
  def initialize
    @hp = 100
  end

  def hp=(v)
    @hp = v
  end
end
class Game_Actor < Game_Battler
  attr_accessor :mp, :level
  def id
    1
  end

  def class_id
    1
  end

  def name
    'Anna'
  end

  def recover_all
    self.hp = 100
  end
end
class Game_Enemy < Game_Battler; end
class Game_Map
  attr_accessor :need_refresh
  def valid?(x, _y)
    x >= 0
  end
end
class Game_Player
  def passable?(*_)
    false
  end

  def encounter
    true
  end
end
class Game_Party
  attr_reader :gold, :members, :items
  def initialize
    @gold, @members, @items = 10, [Game_Actor.new], Hash.new(0)
  end

  def gain_gold(n)
    @gold += n
  end

  def item_number(x)
    @items[x]
  end

  def gain_item(x, n)
    @items[x] += n
  end

  def in_battle
    false
  end
end
System = Struct.new(:variables, :switches)

class Window_Base
  attr_reader :contents, :texts
  def initialize
    @contents = Bitmap.new(400, 96)
    @texts = []
  end

  def disposed?
    false
  end

  def visible
    true
  end
end

KIND = ARGV[0]
case KIND
when 'ace'
  class Window_Base
    def new_line_x
      0
    end

    def line_height
      24
    end

    def reset_font_settings
      contents.font.size = 20
    end

    def draw_text_ex(_x, _y, text)
      reset_font_settings
      @drew = contents.font.size
      @texts.push(text)
    end
    attr_reader :drew
  end
  class Window_Help < Window_Base; end
  class Scene
    def initialize
      @message_window = Window_Base.new
    end
  end
  module SceneManager
    def self.scene
      @scene ||= Scene.new
    end
  end
  class Scene_Map; end
  class Game_Message
    attr_accessor :list, :scroll_mode
    def all_text
      @list.map { |x| x + "\n" }.join
    end
  end
when 'vx'
  class Game_Message
    attr_accessor :texts, :choice_start, :choice_max, :face_name
  end
  class Window_Message < Window_Base
    attr_reader :started
    def start_message
      @started = $game_message.texts.dup
    end
  end
else
  Temp = Struct.new(:message_text, :choice_start, :choice_max, :num_input_variable_id)
  class Window_Message < Window_Base
    attr_reader :shown, :closed
    attr_accessor :pause
    def refresh
      (@shown ||= []).push($game_temp.message_text)
    end

    def terminate_message
      @closed = true
    end
  end
end

Dir.mktmpdir do |dir|
  Dir.chdir(dir) do
    FileUtils.mkdir_p('ob_translation/live')
    long = 'Сегодня ночью в старом городе очень тихо и только далёкий колокол за рекой звонит без остановки до утра и никто его не слышит'
    dict = [%w(S cyrillic 1), ['T', 'Herb', 'Трава'], ['T', 'Day %1', 'День %1'], ['T', 'The gate is closed.', long], ['T', 'Yes', 'Да'], ['T', '%s took %d!', '%s: урон %d!'], ['T', 'Anna', 'Анна'],
            ['T', 'Long answer', 'ответ ' * 8 + 'да'], ['T', 'Solid', '字' * 90], ['T', 'Shout', '\\\\{' + 'крик ' * 12 + 'да']]
    File.binwrite('ob_translation/live/dict.txt', dict.map { |x| x.join("\t") }.join("\n") + "\n")
    File.binwrite('ob_translation/live/link.txt', '1')
    load_hook = lambda { eval(File.open(HOOK, 'rb') { |f| f.read }, TOPLEVEL_BINDING, 'OctopusBridge') }
    load_hook.call

    # Надписи: точный перевод, другое число, широкий японский шрифт
    b = Bitmap.new(400, 96)
    b.draw_text(0, 0, 300, 24, 'Herb')
    b.draw_text(Rect.new(0, 0, 300, 24), 'Day 7')
    b.draw_text(0, 0, 300, 24, 12)
    same([['Трава', 20, 'Arial'], ['День 7', 20, 'Arial']], b.drawn[0, 2], "#{KIND}: надписи")
    same('Анна: урон 5!', sprintf('%s took %d!', 'Anna', 5), "#{KIND}: шаблон боя")
    same('Graphics/a_01', sprintf('Graphics/%s_%02d', 'a', 1), "#{KIND}: путь к файлу")

    # Реплики переносятся по ширине окна, выбор остаётся на месте
    case KIND
    when 'ace'
      $game_message = Game_Message.new
      $game_message.list = ['The gate is', 'closed.']
      t = $game_message.all_text
      same(long, t.split("\n").join(' '), 'ace: реплика')
      same(true, t.split("\n").all? { |l| l.size * 10 <= 400 }, 'ace: ширина')
      w = Window_Base.new
      w.draw_text_ex(0, 0, 'Herb')
      same(['Трава'], w.texts, 'ace: описание')
      # Длинный ответ уменьшается, размер букв окна потом прежний
      w.draw_text_ex(0, 0, 'Long answer')
      same(true, !w.texts.last.include?("\n") && w.texts.last.size * (w.drew / 2) <= 400, 'ace: ответ влез')
      same(20, w.contents.font.size, 'ace: размер вернулся')
      # Уже переведённое описание
      h = Window_Help.new
      h.draw_text_ex(0, 0, long)
      same(true, h.texts.last.split("\n").all? { |l| l.size * (h.drew / 2) <= 400 }, 'ace: готовый перевод')
      # Язык без пробелов, крупные буквы, титры
      $game_message.list = ['Solid']
      t = $game_message.all_text
      same(['字' * 90, true], [t.delete("\n"), t.split("\n").all? { |l| l.size * 10 <= 400 }], 'ace: без пробелов')
      $game_message.list = ['Shout']
      same(true, $game_message.all_text.split("\n").all? { |l| l.sub('\\{', '').size * 14 <= 400 }, 'ace: крупные буквы')
      $game_message.list, $game_message.scroll_mode = ['The gate is closed.'], true
      t = $game_message.all_text.split("\n")
      same(true, t.size > 1 && t.all? { |l| l.size * 10 <= 544 }, 'ace: титры')
      $game_message.scroll_mode = false
    when 'vx'
      $game_message = m = Game_Message.new
      m.texts, m.choice_start, m.choice_max, m.face_name = ['The gate is', 'closed.', 'Yes', 'No'], 2, 2, ''
      w = Window_Message.new
      w.start_message
      same(%w(Да No), w.started[-2, 2], 'vx: выбор')
      same(w.started.size - 2, m.choice_start, 'vx: место выбора')
      same(true, m.choice_start % 4 <= 2, 'vx: выбор на одной странице')
      same(long, w.started[0...m.choice_start].reject(&:empty?).join(' '), 'vx: реплика')
    else
      $game_temp = Temp.new("The gate is\nclosed.\nYes\nNo\n", 2, 2, 0)
      w = Window_Message.new
      w.refresh
      9.times { w.terminate_message unless w.closed }
      pages = w.shown.map { |p| p.split("\n") }
      same(true, w.closed, 'xp: окно закрылось')
      same(true, pages.all? { |p| p.size <= 4 }, 'xp: строк на странице')
      same(%w(Да No), pages.last[-2, 2], 'xp: выбор на последней')
      same(2, $game_temp.choice_max, 'xp: число ответов')
      same(long, (pages.flatten - %w(Да No)).join(' '), 'xp: реплика')
    end

    # Связь: вопрос в файле, ответ в файле
    $data_items, $data_weapons, $data_armors = [nil, Thing.new(1, 'Herb')], [nil], [nil]
    $data_classes = [nil, Thing.new(1, 'Knight')]
    $data_system = System.new([nil, 'Coins'], [nil, 'Door'])
    $game_variables, $game_switches = Table.new([0, 7]), Table.new([false, true])
    $game_party, $game_map = Game_Party.new, Game_Map.new
    $game_party.members[0].mp = 5
    $game_party.members[0].level = 1
    ask = 'ob_translation/live/ask.json'
    turn = lambda do |*lines|
      File.delete(ask) if File.exist?(ask)
      File.binwrite('ob_translation/live/answer.txt', lines.map { |x| x.join("\t") + "\n" }.join)
      sleep 0.3
      Graphics.update
      same(false, File.exist?('ob_translation/live/answer.txt'), "#{KIND}: ответ прочитан")
      JSON.parse(File.binread(ask).force_encoding('UTF-8'))
    end
    b.draw_text(0, 0, 300, 24, 'Unknown "sign" 3')
    q = turn.call(%w(R 4), %w(W main))
    same(4, q['rev'], "#{KIND}: номер")
    same(true, q['missed'].include?('Unknown "sign" %1'), "#{KIND}: новая строка")
    same([10, 1], q['state']['main'].values_at('gold', 'speed'), "#{KIND}: деньги")
    q = turn.call(%w(W vars), %w(C set id=sv1 value=n42), %w(C freeze id=sgold on=b1 value=n500))
    same([{ 'id' => 'v1', 'name' => 'Coins', 'value' => 42, 'frozen' => false }], q['state']['vars'], "#{KIND}: переменные")
    $game_party.gain_gold(-100)
    q = turn.call(%w(W flags), %w(C set id=ss1 value=b0), %w(T Fresh Новое))
    same(false, q['state']['flags'][0]['value'], "#{KIND}: переключатель")
    same(500, $game_party.gold, "#{KIND}: заморозка")
    b.draw_text(0, 0, 300, 24, 'Fresh')
    same('Новое', b.drawn.last[0], "#{KIND}: перевод на ходу")
    q = turn.call(%w(W items), %w(C item id=si1 value=n9))
    same(['Трава', 9], q['state']['items'][0].values_at('name', 'value'), "#{KIND}: предметы")
    q = turn.call(%w(W party), %w(C hp id=n1 value=n33))
    same(['Анна', 'Knight', 33, 5], q['state']['party'][0].values_at('name', 'cls', 'hp', 'mp'), "#{KIND}: отряд")

    # Правила: бессмертие, удар, стены, бои, скорость
    hero, foe = Game_Actor.new, Game_Enemy.new
    walk = lambda { p = Game_Player.new; [p.passable?(1, 1, 6), p.passable?(0, 1, 4), p.encounter] }
    same([false, false, true], walk.call, "#{KIND}: правила игры")
    turn.call(*%w(god mighty noclip peace).map { |k| ['C', 'mode', "id=s#{k}", 'value=b1'] })
    hero.hp = 50
    foe.hp = 99
    same([100, 0], [hero.hp, foe.hp], "#{KIND}: бой")
    same([true, false, false], walk.call, "#{KIND}: стены и бои")
    turn.call(%w(C speed value=n4))
    n = Graphics.n
    8.times { Graphics.update }
    same(2, Graphics.n - n, "#{KIND}: скорость")

    # Автобой: только в VX Ace, только в бою и не во время разговора
    frames = lambda { n = Graphics.n; 8.times { Graphics.update }; Graphics.n - n }
    ace = KIND == 'ace'
    turn.call(%w(C speed value=n1))
    q = turn.call(%w(W main), %w(C mode id=sautobattle value=b1))
    same(ace, q['state']['main']['auto'], "#{KIND}: есть ли автобой")
    same(8, frames.call, "#{KIND}: на карте скорость обычная")
    def $game_party.in_battle
      true
    end
    same(ace ? 1 : 8, frames.call, "#{KIND}: бой быстрее")
    same([true, false], [hero.auto_battle?, foe.auto_battle?], 'ace: решает только отряд') if ace
    talk = Object.new
    def talk.running?
      true
    end
    $game_troop = Struct.new(:interpreter).new(talk)
    same(8, frames.call, "#{KIND}: разговор в бою не ускорен")

    # F12: Ruby остаётся, скрипты игры загружаются заново
    load_hook.call
    b.draw_text(0, 0, 300, 24, 'Herb')
    same('Трава', b.drawn.last[0], "#{KIND}: перезапуск")
  end
end
exit($fails == 0)

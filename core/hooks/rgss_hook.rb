# encoding: utf-8
# OctopusBridge: translation and cheats for RPG Maker XP, VX and VX Ace.
# Runs on Ruby 1.8 (XP, VX), 1.9 (Ace) and 3 (mkxp), so only the old syntax is used.
# The game keeps its own files; this one is loaded right before Main.
module OctopusBridge
  DIR = 'ob_translation/live/'
  CONF = {}
  WAIT = 0.25
  class << self
    attr_reader :modes, :frozen

    def start
      @dict = {}
      @done = {}
      @seen = {}
      @cache = {}
      @missed = []
      @modes = { 'speed' => 1 }
      @frozen = {}
      @rev = 0
      @want = ''
      @last = nil
      @next = 0
      @frame = 0
      @inside = 0
      lines(DIR + 'dict.txt') { |a| learn(a[1], a[2]) if a[0] == 'T'; CONF[a[1]] = a[2] if a[0] == 'S' }
      @live = File.exist?(DIR + 'link.txt')
    end

    def utf(s)
      s.respond_to?(:force_encoding) ? s.force_encoding('UTF-8') : s
    end

    def unescape(s)
      s.gsub(/\\([\\tnr])/) { { '\\' => '\\', 't' => "\t", 'n' => "\n", 'r' => "\r" }[$1] }
    end

    def lines(path)
      return unless File.exist?(path)
      text = utf(File.open(path, 'rb') { |f| f.read })
      text.split("\n").each { |l| yield l.split("\t").map { |x| unescape(x) } }
    end

    def key(s)
      s.gsub(/[ \t\r\n]+/, ' ').strip
    end

    def letters?(s)
      s =~ /[^\x00-\x40\x5b-\x60\x7b-\x7f]/ ? true : false
    end

    def learn(a, b)
      return unless a && b
      @dict[a] = b
      @done[key(b)] = true
      @cache.clear
    end

    # "Day 5" from the files and "Day 6" on the screen are the same line
    def find(s)
      k = key(s)
      t = @dict[k]
      if t.nil? && k =~ /\d/
        n = []
        t = @dict[k.gsub(/\d+/) { |x| n.push(x); "%#{n.size}" }]
        t = t.gsub(/%(\d+)/) { n[$1.to_i - 1] || $& } if t
      end
      return nil unless t
      s[/\A[ \t\r\n]*/] + t + s[/[ \t\r\n]*\z/]
    end

    def miss(s)
      return unless @live
      k = key(s)
      return if @done[k]
      unless k.include?('\\')
        i = 0
        k = k.gsub(/\d+/) { i += 1; "%#{i}" }
      end
      return if @seen[k] || k.size > 4000 || !letters?(k)
      @seen[k] = true
      @missed.push(k)
    end

    def tr(s, quiet = false)
      return s unless s.is_a?(String) && letters?(s)
      hit = @cache[s]
      if hit.nil?
        hit = find(s) || false
        @cache.clear if @cache.size > 3000
        @cache[s.dup] = hit
      end
      if hit
        @done[key(hit)] = true unless quiet
        return hit
      end
      miss(s) unless quiet || @inside > 0
      s
    rescue StandardError
      s
    end

    # Names inside a line: \N[1] would show the original one
    def names(s)
      s.gsub(/\\[Nn]\[(\d+)\]/) do
        all = $&
        a = $game_actors && $game_actors[$1.to_i]
        a ? tr(a.name) : all
      end
    end

    def inside
      @inside += 1
      yield
    ensure
      @inside -= 1
    end

    # Commands of the message window take no room on the screen
    def plain(s)
      s.gsub(/\\[Vv]\[(\d+)\]/) { $game_variables ? $game_variables[$1.to_i].to_s : '' }.gsub(/\\[A-Za-z]+(\[[^\]]*\]|<[^>]*>)?|\\[^A-Za-z]/, '')
    end

    # Width of a line. \{ and \} change the size of letters on the way;
    # the last size stays in the bitmap, the next line starts with it.
    def measure(bitmap, s)
      sum = 0
      s.split(/(\\[{}])/).each do |part|
        size = bitmap.font.size
        if part == '\\{'
          bitmap.font.size = size + 8 if size <= 64
        elsif part == '\\}'
          bitmap.font.size = size - 8 if size >= 16
        else
          sum += part.scan(/\\[Ii]\[\d+\]/).size * 24
          t = plain(part)
          sum += bitmap.text_size(t).width unless t.empty?
        end
      end
      sum
    end

    # Measure and leave the letters as they were
    def measured(bitmap, scale)
      size = bitmap.font.size
      bitmap.font.size = (size * scale).to_i if scale < 1
      inside { yield }
    ensure
      bitmap.font.size = size
    end

    def fold(s, bitmap, width, scale = 1.0)
      return s if width < 80
      out = []
      measured(bitmap, scale) do
        from = bitmap.font.size
        fits = lambda { |x| bitmap.font.size = from; measure(bitmap, x) <= width }
        push = lambda { |x| fits.call(x); from = bitmap.font.size; out.push(x) }
        s.split("\n").each do |line|
          cur = ''
          line.split(' ').each do |word|
            nxt = cur.empty? ? word : cur + ' ' + word
            if fits.call(nxt)
              cur = nxt
              next
            end
            push.call(cur) unless cur.empty?
            cur = word
            next if fits.call(cur)
            # Longer than a line, or a language without spaces: cut between letters
            cur = ''
            word.scan(/\\[A-Za-z]+(?:\[[^\]]*\]|<[^>]*>)?|\\[^A-Za-z]|./mu) do |x|
              if !cur.empty? && !fits.call(cur + x)
                push.call(cur)
                cur = x
              else
                cur += x
              end
            end
          end
          push.call(cur)
        end
      end
      out.join("\n")
    rescue StandardError
      s
    end

    def known?(s)
      @done[key(s)] ? true : false
    end

    # A whole message: nil when there is no translation yet
    def message(s)
      t = find(s)
      if t.nil?
        # The author may add a line with the hero's name on the fly
        list = s.split("\n")
        rest = list.size > 1 ? find(list[1..-1].join("\n")) : nil
        t = tr(list[0]) + "\n" + rest if rest
      end
      t = s if t.nil? && known?(s)
      return (miss(s); nil) if t.nil?
      @done[key(t)] = true
      names(t.strip)
    rescue StandardError
      nil
    end

    # Japanese fonts draw Cyrillic as wide as a hieroglyph
    def font(bitmap, s)
      return unless CONF['cyrillic'] == '1' && s =~ /[^\x00-\x7f]/
      f = bitmap.font
      name = f.name.is_a?(Array) ? f.name.join('|') : f.name.to_s
      @wide ||= {}
      if @wide[name].nil?
        @wide[name] = false
        word = [0x438, 0x438, 0x438, 0x438].pack('U*')
        w = bitmap.ob_text_size(word).width
        @wide[name] = w > f.size * 3.2 && name != 'Arial'
      end
      f.name = 'Arial' if @wide[name]
    rescue StandardError
      nil
    end

    # ---- link with the program: two files, one question and one answer at a time ----

    def json(v)
      case v
      when nil then 'null'
      when true, false, Integer then v.to_s
      when Float then v.finite? ? v.to_s : '0'
      when Array then '[' + v.map { |x| json(x) }.join(',') + ']'
      when Hash then '{' + v.map { |k, x| json(k.to_s) + ':' + json(x) }.join(',') + '}'
      else
        '"' + v.to_s.gsub(/["\\\x00-\x1f]/) { |c| '\\u%04x' % c.unpack('C')[0] } + '"'
      end
    end

    def tick
      @frame += 1
      now = Time.now.to_f
      return if now < @next && now > @next - 5
      @next = now + WAIT
      @frozen.each { |k, v| put(k, v) }
      talk if @live
    rescue StandardError, SystemCallError
      nil
    end

    def talk
      ans = DIR + 'answer.txt'
      if File.exist?(ans)
        fresh = false
        lines(ans) do |a|
          case a[0]
          when 'R' then @rev = a[1].to_i
          when 'W' then @want = a[1].to_s
          when 'T' then learn(a[1], a[2]); fresh = true
          when 'C' then command(a)
          end
        end
        File.delete(ans)
        redraw if fresh
      end
      ask = DIR + 'ask.json'
      return if File.exist?(ask) || File.exist?(ans)
      req = { 'rev' => @rev }
      req['missed'] = @missed.slice!(0, 200) unless @missed.empty?
      state = nil
      unless @want.empty?
        state = begin
          snapshot(@want)
        rescue StandardError
          nil
        end
      end
      if state
        text = json(state)
        req['state'] = state if text != @last
        @last = text
      end
      File.open(ask + '.tmp', 'wb') { |f| f.write(json(req)) }
      File.rename(ask + '.tmp', ask)
    end

    def redraw
      scene = defined?(SceneManager) ? SceneManager.scene : $scene
      return unless scene
      scene.instance_variables.each do |n|
        w = scene.instance_variable_get(n)
        next unless defined?(Window_Base) && w.is_a?(Window_Base) && !w.disposed? && w.visible
        next if defined?(Window_Message) && w.is_a?(Window_Message)
        next unless w.respond_to?(:refresh) && w.method(:refresh).arity <= 0 && w.method(:refresh).arity >= -1
        begin
          w.refresh
        rescue StandardError
          nil
        end
      end
    end

    def value(s)
      type = s[0, 1]
      body = s[1..-1].to_s
      case type
      when 'n' then body.include?('.') ? body.to_f : body.to_i
      when 'b' then body == '1'
      else body
      end
    end

    # ---- cheats ----

    def command(list)
      c = {}
      list[2..-1].to_a.each { |x| k, v = x.split('=', 2); c[k] = value(v.to_s) }
      run(list[1], c)
    rescue StandardError
      nil
    end

    def members
      return [] unless $game_party
      return $game_party.all_members if $game_party.respond_to?(:all_members)
      return $game_party.members if $game_party.respond_to?(:members)
      $game_party.actors
    end

    def table(k)
      { 'i' => $data_items, 'w' => $data_weapons, 'a' => $data_armors }[k] || []
    end

    def xp?
      $game_party.respond_to?(:weapon_number)
    end

    def count(k, id)
      return $game_party.item_number(table(k)[id]) unless xp?
      $game_party.send({ 'i' => :item_number, 'w' => :weapon_number, 'a' => :armor_number }[k], id)
    end

    def give(k, id, n)
      return $game_party.gain_item(table(k)[id], n) unless xp?
      $game_party.send({ 'i' => :gain_item, 'w' => :gain_weapon, 'a' => :gain_armor }[k], id, n)
    end

    def put(id, v)
      return unless $game_party
      return $game_party.gain_gold(v.to_i - $game_party.gold) if id == 'gold'
      n = id[1..-1].to_i
      case id[0, 1]
      when 'v'
        return if $game_variables[n] == v
        $game_variables[n] = v
        $game_map.need_refresh = true if $game_map
      when 's'
        return if $game_switches[n] == v
        $game_switches[n] = v
        $game_map.need_refresh = true if $game_map
      when 'i', 'w', 'a'
        d = v.to_i - count(id[0, 1], n)
        give(id[0, 1], n, d) if d != 0
      end
    end

    def battle?
      return $game_party.in_battle if $game_party.respond_to?(:in_battle)
      $game_temp && $game_temp.respond_to?(:in_battle) && $game_temp.in_battle ? true : false
    end

    def map?
      return SceneManager.scene.is_a?(Scene_Map) if defined?(SceneManager)
      defined?(Scene_Map) && $scene.is_a?(Scene_Map)
    end

    def run(op, c)
      id = c['id']
      actor = members.find { |a| a.id == id }
      case op
      when 'set', 'item'
        put(id, c['value'])
        @frozen[id] = c['value'] if @frozen.key?(id)
      when 'freeze' then c['on'] ? @frozen[id] = c['value'] : @frozen.delete(id)
      when 'mode' then @modes[id] = c['value']
      when 'speed' then @modes['speed'] = [[c['value'].to_i, 1].max, 8].min
      when 'heal' then (actor ? [actor] : members).each { |a| a.recover_all }
      when 'level'
        return unless actor
        lv = [c['value'].to_i, 1].max
        actor.respond_to?(:change_level) ? actor.change_level(lv, false) : actor.level = lv
      when 'hp' then actor.hp = c['value'].to_i if actor
      when 'mp'
        return unless actor
        actor.respond_to?(:sp=) ? actor.sp = c['value'].to_i : actor.mp = c['value'].to_i
      when 'win'
        return unless battle? && $game_troop
        ($game_troop.respond_to?(:enemies) ? $game_troop.enemies : $game_troop.members).each { |e| e.hp = 0 }
      when 'scene' then open(id) if map?
      end
      @last = nil
    end

    def open(id)
      if defined?(SceneManager)
        SceneManager.call(id == 'save' ? Scene_Save : Scene_Menu)
      elsif $game_temp.respond_to?(:next_scene=)
        $game_temp.next_scene = id
      else
        id == 'save' ? $game_temp.save_calling = true : $game_temp.menu_calling = true
      end
    end

    def ready?
      $game_party && $game_variables && $game_map && members.size > 0 ? true : false
    end

    def named(list, k, store)
      out = []
      list.each_with_index do |n, i|
        next if i == 0
        id = k + i.to_s
        v = store[i]
        v = v.to_s unless v.is_a?(Integer) || v.is_a?(Float) || v == true || v == false
        out.push('id' => id, 'name' => tr(n.to_s, true), 'value' => v, 'frozen' => @frozen.key?(id))
      end
      out
    end

    def snapshot(want)
      return { 'ready' => false } unless ready?
      r = { 'ready' => true }
      case want
      when 'main'
        r['main'] = { 'gold' => $game_party.gold, 'goldFrozen' => @frozen.key?('gold'), 'speed' => @modes['speed'], 'on' => @modes, 'battle' => battle?, 'map' => map?, 'auto' => auto_can? }
      when 'vars' then r['vars'] = named($data_system.variables, 'v', $game_variables)
      when 'flags' then r['flags'] = named($data_system.switches, 's', $game_switches)
      when 'items'
        r['items'] = []
        %w(i w a).each do |k|
          table(k).each_with_index do |x, i|
            next if x.nil? || x.name.to_s.empty?
            id = k + i.to_s
            r['items'].push('id' => id, 'name' => tr(x.name, true), 'about' => tr(x.description.to_s, true), 'price' => x.price, 'value' => count(k, i), 'frozen' => @frozen.key?(id))
          end
        end
      when 'party'
        r['party'] = members.map do |a|
          k = $data_classes && $data_classes[a.class_id]
          { 'id' => a.id, 'name' => tr(a.name, true), 'cls' => k ? tr(k.name, true) : '', 'level' => a.level, 'hp' => a.hp, 'mp' => a.respond_to?(:sp) ? a.sp : a.mp }
        end
      end
      r
    end

    # Сам выбирать действия умеет только VX Ace, в XP и VX просить об этом некого
    def auto_can?
      defined?(Game_BattlerBase) && Game_BattlerBase.method_defined?(:auto_battle?) ? true : false
    end

    # Разговоры посреди боя идут как обычно: их человек хочет прочитать
    def auto_now?
      return false unless @modes['autobattle'] && auto_can? && battle?
      i = $game_troop.respond_to?(:interpreter) ? $game_troop.interpreter : nil
      !(i && i.running?)
    end

    def skip_frame?
      n = auto_now? ? 8 : @modes['speed'].to_i
      n > 1 && @frame % n != 0
    end
  end
  start
end

# ---- built-in classes: they survive F12, so they are wrapped only once ----
unless Bitmap.method_defined?(:ob_draw_text)
  class Bitmap
    alias ob_draw_text draw_text
    alias ob_text_size text_size

    def draw_text(*a)
      i = a[0].is_a?(Rect) ? 1 : 4
      s = a[i]
      s = s.to_s unless s.nil? || s.is_a?(String)
      return ob_draw_text(*a) if s.nil?
      if s.size > 1
        t = OctopusBridge.tr(s)
        a[i] = t
        OctopusBridge.font(self, t)
        w = i == 1 ? a[0].width : a[2]
        if !t.equal?(s) && w > 0
          size = font.size
          # The engine squeezes a line to 60 percent, then cuts it
          font.size -= 1 while font.size > size * 0.6 && font.size > 8 && ob_text_size(t).width * 0.7 > w
          begin
            return ob_draw_text(*a)
          ensure
            font.size = size
          end
        end
      else
        OctopusBridge.font(self, s)
      end
      ob_draw_text(*a)
    end

    def text_size(s)
      s = OctopusBridge.tr(s, true)
      OctopusBridge.font(self, s) if s.is_a?(String)
      ob_text_size(s)
    end
  end

  class << Graphics
    alias ob_update update

    def update(*a)
      OctopusBridge.tick
      return if OctopusBridge.skip_frame?
      ob_update(*a)
    end
  end

  # Battle messages are made from a template and names
  module Kernel
    alias ob_sprintf sprintf

    def sprintf(f, *a)
      if f.is_a?(String) && OctopusBridge.letters?(f)
        t = OctopusBridge.tr(f)
        begin
          # A path to a picture is made the same way: names stay as they are there
          return ob_sprintf(t, *a.map { |x| x.is_a?(String) ? OctopusBridge.tr(x, true) : x }) unless t.equal?(f)
        rescue ArgumentError, TypeError
          nil
        end
      end
      ob_sprintf(f, *a)
    end
    alias format sprintf
    private :sprintf, :format, :ob_sprintf
  end
end

# ---- classes of the game: F12 loads them anew, so they are wrapped every time ----
if defined?(Game_Message) && Game_Message.method_defined?(:all_text)
  # VX Ace
  class Game_Message
    alias ob_all_text all_text

    def all_text
      s = ob_all_text
      t = OctopusBridge.message(s)
      return s if t.nil?
      begin
        w = SceneManager.scene.instance_variable_get(:@message_window)
        if respond_to?(:scroll_mode) && scroll_mode
          # Titles: the window is as wide as the screen
          t = OctopusBridge.fold(t, w.contents, Graphics.width - 36) if w && w.contents
        elsif w && w.contents
          t = OctopusBridge.fold(t, w.contents, w.contents.width - w.new_line_x - 4)
        end
      rescue StandardError
        nil
      end
      t + "\n"
    end
  end
elsif defined?(Window_Message) && Window_Message.method_defined?(:start_message)
  # VX
  class Window_Message
    alias ob_start_message start_message

    def start_message
      begin
        m = $game_message
        cut = [m.choice_start, m.texts.size].min
        body = m.texts[0...cut]
        rest = m.texts[cut..-1] || []
        t = body.empty? ? nil : OctopusBridge.message(body.join("\n"))
        if t
          left = m.face_name.to_s.empty? ? 0 : 112
          body = OctopusBridge.fold(t, contents, contents.width - left - 8).split("\n")
        end
        if m.choice_max > 0
          # The answers stay together: when there is no room they get a page of their own
          body.push('') while body.size % 4 + rest.size > 4
          m.choice_start = body.size
        end
        m.texts.replace(body + rest.map { |x| OctopusBridge.tr(x) })
      rescue StandardError
        nil
      end
      ob_start_message
    end

    if method_defined?(:update_cursor)
      alias ob_update_cursor update_cursor

      def update_cursor
        start = $game_message.choice_start
        $game_message.choice_start = start % 4 if start > 4 && start < 99
        ob_update_cursor
      ensure
        $game_message.choice_start = start
      end
    end
  end
elsif defined?(Window_Message) && Window_Message.method_defined?(:terminate_message)
  # XP: its window knows only four lines, so the pages are ours
  class Window_Message
    alias ob_refresh refresh
    alias ob_terminate_message terminate_message

    def refresh
      begin
        ob_split if $game_temp.message_text && !@ob_paging
      rescue StandardError
        @ob_pages = nil
      end
      ob_refresh
    end

    def ob_split
      g = $game_temp
      list = g.message_text.split("\n")
      choice = g.choice_max > 0
      cut = choice ? g.choice_start : list.size
      body = list[0...cut]
      rest = (list[cut..-1] || []).map { |x| OctopusBridge.tr(x) }
      t = body.empty? ? nil : OctopusBridge.message(body.join("\n"))
      return if t.nil? && rest == (list[cut..-1] || [])
      body = OctopusBridge.fold(t, contents, contents.width - 8).split("\n") if t
      tail = choice ? rest.size : (g.num_input_variable_id > 0 ? 1 : 0)
      pages = []
      pages.push(body.slice!(0, 4)) while body.size > 4
      if body.size + tail > 4
        pages.push(body)
        body = []
      end
      last = [body + rest, body.size, g.choice_max, g.num_input_variable_id]
      @ob_pages = pages.map { |x| [x, 99, 0, 0] } + [last]
      ob_page
    end

    def ob_page
      text, start, max, num = @ob_pages.shift
      g = $game_temp
      g.message_text = text.join("\n") + "\n"
      g.choice_start = start if max > 0
      g.num_input_start = start if num > 0 && g.respond_to?(:num_input_start=)
      g.choice_max = max
      g.num_input_variable_id = num
    end

    def terminate_message
      if @ob_pages && !@ob_pages.empty?
        ob_page
        @ob_paging = true
        begin
          self.pause = false
          refresh
        ensure
          @ob_paging = false
        end
        return
      end
      @ob_pages = nil
      ob_terminate_message
    end
  end
end

if defined?(Window_Base) && Window_Base.method_defined?(:draw_text_ex)
  class Window_Base
    alias ob_draw_text_ex draw_text_ex

    def draw_text_ex(x, y, text)
      s = text.to_s
      size = nil
      t = OctopusBridge.find(s)
      # The text may come already translated: it needs the room all the same
      t = s if t.nil? && OctopusBridge.known?(s)
      if t.nil?
        OctopusBridge.tr(s)
      else
        begin
          reset_font_settings if respond_to?(:reset_font_settings)
          size = contents.font.size
          width = contents.width - x
          help = defined?(Window_Help) && is_a?(Window_Help)
          many = help || s.include?("\n")
          [1.0, 0.85, 0.7, 0.6].each do |k|
            @ob_scale = k
            if many
              f = OctopusBridge.fold(t, contents, width - 4, k)
              high = [contents.height - y, help ? 0 : s.split("\n").size * line_height].max + 2
              if f.split("\n").size * line_height * k <= high || k == 0.6
                t = f
                break
              end
            else
              # One line mostly stands in a list: a second one would cover its neighbour
              wide = OctopusBridge.measured(contents, k) { OctopusBridge.measure(contents, t) }
              break if wide <= width + 1
              t = OctopusBridge.fold(t, contents, width, k) if k == 0.6
            end
          end
        rescue StandardError
          nil
        end
        text = t
      end
      ob_draw_text_ex(x, y, text)
    ensure
      contents.font.size = size if size && @ob_scale && @ob_scale < 1
      @ob_scale = nil
    end

    if method_defined?(:reset_font_settings)
      alias ob_reset_font_settings reset_font_settings

      def reset_font_settings
        ob_reset_font_settings
        contents.font.size = (contents.font.size * @ob_scale).to_i if @ob_scale && @ob_scale < 1
      end
    end

    if method_defined?(:actor_name)
      alias ob_actor_name actor_name

      def actor_name(n)
        OctopusBridge.tr(ob_actor_name(n))
      end
    end
  end
end

# ---- cheats that change the rules ----
[:Game_BattlerBase, :Game_Battler].each do |n|
  next unless Object.const_defined?(n)
  k = Object.const_get(n)
  next unless k.instance_methods(false).map { |m| m.to_s }.include?('hp=')
  k.class_eval do
    alias ob_set_hp hp=

    def hp=(v)
      m = OctopusBridge.modes
      if v < hp
        return if m['god'] && is_a?(Game_Actor)
        v = 0 if m['mighty'] && is_a?(Game_Enemy)
      end
      ob_set_hp(v)
    end
  end
  break
end

if OctopusBridge.auto_can?
  class Game_BattlerBase
    alias ob_auto_battle? auto_battle?

    def auto_battle?
      OctopusBridge.modes['autobattle'] && is_a?(Game_Actor) ? true : ob_auto_battle?
    end
  end

  if defined?(Scene_Battle) && Scene_Battle.method_defined?(:show_fast?)
    class Scene_Battle
      alias ob_show_fast? show_fast?

      def show_fast?
        OctopusBridge.auto_now? || ob_show_fast?
      end
    end
  end

  if defined?(Window_Message) && Window_Message.method_defined?(:input_pause)
    class Window_Message
      alias ob_input_pause input_pause

      def input_pause
        ob_input_pause unless OctopusBridge.auto_now?
      end
    end
  end
end

if defined?(Game_Player)
  class Game_Player
    if method_defined?(:passable?)
      alias ob_passable? passable?

      def passable?(x, y, *d)
        return ob_passable?(x, y, *d) unless OctopusBridge.modes['noclip']
        unless d.empty?
          x += 1 if d[0] == 6
          x -= 1 if d[0] == 4
          y += 1 if d[0] == 2
          y -= 1 if d[0] == 8
        end
        $game_map.valid?(x, y)
      end
    end

    if method_defined?(:encounter)
      alias ob_encounter encounter

      def encounter
        OctopusBridge.modes['peace'] ? false : ob_encounter
      end
    elsif method_defined?(:encounter_count)
      alias ob_encounter_count encounter_count

      def encounter_count
        OctopusBridge.modes['peace'] ? 999 : ob_encounter_count
      end
    end
  end
end

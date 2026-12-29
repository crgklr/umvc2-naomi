-- Two chosen teams, both sides doing motions, supers, throws, jumps and tags without end from $SEED, with life and meter topped up, so that the
-- fighters' own moves run. The same presses for every ROM. Writes the same lines as play_teams.lua.
local PL, SIZE, VS = 0x8C2D7088, 0x5A4, 0x8C2F8338
local START, COIN, U, D, L, R = 8, 0x800, 0x10, 0x20, 0x40, 0x80
local btn = { 4, 2, 1, 0x400, 0x200, 0x100 }                    -- the six buttons, in Flycast's names A B C X Y Z
local r8, r16, r32, w8, w16, w32 = flycast.memory.read8, flycast.memory.read16, flycast.memory.read32, flycast.memory.write8, flycast.memory.write16, flycast.memory.write32
local want = {} for t in (os.getenv("TEAMS") or "00 01 02 03 04 05"):gmatch("%x+") do want[#want + 1] = tonumber(t, 16) end
local slot = { want[1], want[4], want[2], want[5], want[3], want[6] }
local words, count = (os.getenv("COUNT") or ""):match("(%x+) (%d+)")
if words then words = tonumber(words, 16) | 0x80000000; count = tonumber(count) end
local dump = tonumber(os.getenv("DUMP") or "")   -- $DUMP: writes the fighters' whole memory in this frame of the fight and the next two
local s1, s2, s3 = (os.getenv("SCAN") or ""):match("(%d+) (%d+) (%d+)")   -- $SCAN="from to step": sums of the game's whole work memory, 128 bytes each
s1, s2, s3 = tonumber(s1), tonumber(s2), tonumber(s3)
local w1, w2, words2, words3 = (os.getenv("WORDS") or ""):match("(%d+) (%d+) (%x+) (%x+)")   -- $WORDS="from to address address": the memory itself
w1, w2, words2, words3 = tonumber(w1), tonumber(w2), words2 and tonumber(words2, 16) | 0x80000000, words3 and tonumber(words3, 16) | 0x80000000
local seed = tonumber(os.getenv("SEED") or "") or 1
local function rnd(n) seed = (seed * 1103515245 + 12345) & 0x7fffffff return (seed >> 16) % n end
local held, queue, last, old, f = { 0, 0 }, { {}, {} }, {}, -1, 0
local marks = os.getenv("AIM") and dofile("/t/marks.lua")
-- marks one move of each fighter of the team as done up to its buttons, and returns the buttons of one of the three
local function mark(p, x)
  local press = {}
  for i = p - 1, 5, 2 do
    local w = PL + i * SIZE; local m = marks[r8(w + 1) & 0xff]
    if m and #m > 0 then m = m[x % #m + 1] w32(w + 0x36c + 8 * m[1], 2 | 16 << 8 | m[2] << 16) press[(r8(w + 0x411) & 0xff) + 1] = m[3] end
  end
  return press[({ 1, 1, 1, 2, 3 })[x // 64 % 5 + 1]] or press[1] or 0
end
local asked = { 0, 0 }
local function hold(p, b)
  if b >> 28 == 1 then asked[p] = mark(p, b & 0xffff) b = 0 elseif b >> 28 == 2 then b = asked[p] end
  if held[p] ~= b then flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end held[p] = b end end
local aim = os.getenv("AIM")   -- $AIM=1: mostly special moves and supers, on the ground and in the air, delayed supers, dashes
local function plan(p)
  local q, F, B = {}, R, L; if (p == 2) ~= (rnd(5) == 0) then F, B = L, R end
  local function go(b, n) for _ = 1, n or 2 do q[#q + 1] = b end end
  if aim and rnd(5) > 0 then
    local PP = btn[1] | btn[2]
    local function ask() q[#q + 1] = 1 << 28 | rnd(4096) go(2 << 28, 3) go(0, 5) end
    if rnd(2) == 0 then go(F, 10 + rnd(25)) go(0, 6) end                       -- in close
    if rnd(4) == 0 then go(rnd(2) == 0 and U or U | F, 4) go(0, 8 + rnd(14)) end
    local dash = rnd(6)                                                        -- a dash first: both punches, or forward twice and sometimes back
    if dash == 0 then go(PP, 3) go(0, 5) elseif dash == 1 then go(F, 3) go(0, 3) go(F, 3) go(0, 10 + rnd(14)) go(rnd(2) == 0 and B or 0, 3) go(0, 20) end
    ask() if rnd(2) == 0 then for _ = 1, 8 do go(0, 4) ask() end end           -- again and again: delayed supers
    go(rnd(2) == 0 and F or 0, 20 + rnd(60)) return q
  end
  local DF, DB, UF, UB = D | F, D | B, U | F, U | B
  local motions = { { D, DF, F }, { D, DF, F }, { D, DB, B }, { D, DB, B }, { F, D, DF }, { F, D, DF }, { B, D, DB }, { B, DB, D, DF, F }, { F, DF, D, DB, B }, { D, 0, D }, { 0 }, { F }, { D },
    { F, DF, D, DB, B, UB, U, UF }, { F, 0, F }, { D, 0, D, 0, D } }
  if rnd(3) == 0 then go(F, 8 + rnd(24)) end                                   -- in close
  local air = rnd(4)
  if air == 0 then go(rnd(2) == 0 and U or UF, 4) go(0, 6 + rnd(14)) elseif air == 1 and rnd(2) == 0 then go(D, 2) go(UF, 4) go(0, 10 + rnd(20)) end
  local charge = rnd(6)
  if charge == 0 then go(B, 50) go(F, 2) elseif charge == 1 then go(DB, 50) go(U, 2) else for _, m in ipairs(motions[rnd(#motions) + 1]) do go(m, 2) end end
  local b, k = btn[rnd(6) + 1], rnd(5)
  if k <= 2 then b = b | btn[rnd(6) + 1] end                                   -- two at once: supers, dashes, tags
  if rnd(3) == 0 then b = b | (q[#q] or 0) end                                 -- with the lever still held: throws, launchers
  go(b, 3) go(0, rnd(3) == 0 and 40 or 6)
  if rnd(3) == 0 then for _ = 1, 4 do go(btn[rnd(6) + 1] | (rnd(2) == 0 and F or 0), 3) go(0, 3) end end
  return q
end
return function(n, say)
  local st = r8(VS) & 0xff
  if st ~= old then say(string.format("STATE %d at frame %d", st, n)) old = st end
  if st >= 1 and n > 2200 then
    f = f + 1; local sums = {}
    for i = 0, 5 do
      local w, s = PL + i * SIZE, 0
      for a = 0, SIZE - 4, 4 do
        -- not compared: the arcade route (510), drawn at random on the select screen and only used to choose the stage; the draw priority (024), which pl_prio_set can take from a variable that Capcom left unset; the drawing depth (0e8),
        -- which a stopped fighter keeps from the camera's shake; the address of the chain table (3f4), which moves with the code
        local v = (a == 0xe8 or a == 0x3f4) and 0 or r32(w + a); if a == 0x24 or a == 0x510 then v = v & 0xffffff00 end
        s = ((s << 5 | s >> 27) ~ v) & 0xffffffff
      end
      sums[#sums + 1] = string.format("%08x", s)
      local v = r16(w + 0x420) & 0xffff
      if last[i] and v < last[i] then say(string.format("HIT f%d work %d fighter %02x lost %d, %d left", f, i, r8(w + 1) & 0xff, last[i] - v, v)) end
      if st == 4 and v > 0 and v < 60 then w16(w + 0x420, 144) v = 144 end
      last[i] = v
    end
    if st == 4 then
      w8(VS + 0x40, 60)                                                        -- the clock stands still
      if f % 60 == 0 then w8(VS + 0x5a, 5) w8(VS + 0x5b, 5) end
      for p = 1, 2 do if #queue[p] == 0 then queue[p] = plan(p) end hold(p, table.remove(queue[p], 1)) end
    else hold(1, 0) hold(2, 0) end
    say(string.format("F%d %d %s", f, st, table.concat(sums, " ")))
    if s1 and f >= s1 and f <= s2 and (f - s1) % s3 == 0 then local t = {} for a = 0x8C270000, 0x8C3B5F80, 128 do local v = 0 for b = a, a + 124, 4 do v = ((v << 5 | v >> 27) ~ r32(b)) & 0xffffffff end t[#t + 1] = string.format("%08x", v) end say("SCAN f" .. f .. " " .. table.concat(t, " ")) end
    if words2 and f >= w1 and f <= w2 then local t = {} for a = words2, words3, 4 do t[#t + 1] = string.format("%08x", r32(a)) end say("WORDS f" .. f .. " " .. table.concat(t, " ")) end
    if dump and f >= dump and f < dump + 3 then for i = 0, 5 do local t = {} for a = 0, SIZE - 4, 4 do t[#t + 1] = string.format("%08x", r32(PL + i * SIZE + a)) end say(string.format("DUMP f%d work %d %s", f, i, table.concat(t, " "))) end end
    if words and f % 300 == 0 then local t = {} for i = 0, count - 1 do t[#t + 1] = r32(words + 4 * i) end say("CALLS " .. table.concat(t, " ")) end
    if f == 1 or f % 600 == 0 then local t = {} for i = 0, 5 do t[#t + 1] = string.format("%02x:%d", r8(PL + i * SIZE + 1) & 0xff, r16(PL + i * SIZE + 0x420) & 0xffff) end say("AT f" .. f .. " " .. table.concat(t, " ")) end
  elseif n > 1500 then
    local k, b = n % 40, 0
    if n < 1990 then b = (k < 6 and START) or (k >= 20 and k < 26 and COIN) or 0 else b = (k < 5) and 0x400 or 0 end
    hold(1, b) hold(2, b)
    if n > 1990 then for i = 0, 5 do w8(PL + i * SIZE + 0x52c, slot[i + 1]) end end
  end
end

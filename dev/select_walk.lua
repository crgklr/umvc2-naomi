-- Walks the select screen's cursor with the stick and picks two teams, then plays on. For dev/flycast_run.sh.
--   TEAMS   six fighter numbers in hex, player 1's three first      P2=1  player 2 joins and picks the second three (else the computer has a team);
--           P2=late: joins in the middle of the first fight
--   AIM     the buttons (1 to 6: the six colors in the order LP HP A1 LK HK A2) of the six picks, "123456"
--   ENDING  what becomes of player 1's fights in turn: w won, l lost, x lost and no more coins, b the boss's three forms
--           beaten one after another, - as it goes. The players' own fighters stand still: only a person's wins count
--   WORDS=7 player 1's first fight is the route's last one, the boss      COUNT=1  player 1 has beaten everyone but the added fighters
--   SCAN    player 1's score is this in hex, its high digits, so that the team comes into the ranking
--   CHECK=1 also says when the added fighters' pictures in memory change (they lie where the select screen's packed file was), and how many
--           screen objects are free at the least
-- Says each cell the cursor stops on, each pick, and the state of the fight.
local PL, SIZE, VS, SYS, SEL = 0x8C2D7088, 0x5A4, 0x8C2F8338, 0x8C2D6F88, 0x8C2FB158
local r8, r16, w8, w16 = flycast.memory.read8, flycast.memory.read16, flycast.memory.write8, flycast.memory.write16
local function s8(a) local v = r8(a) & 0xff return v > 127 and v - 256 or v end
local want = {} for t in (os.getenv("TEAMS") or "3b 3d 3f 00 01 02"):gmatch("%x+") do want[#want + 1] = tonumber(t, 16) end
local late = os.getenv("P2") == "late"
local two, colors, ends = (os.getenv("P2") or "") ~= "" and not late, os.getenv("AIM") or "", os.getenv("ENDING") or ""
local U, D, L, R, START, COIN = 0x10, 0x20, 0x40, 0x80, 8, 0x800
local BUTTON = { 0x400, 0x200, 0x100, 4, 2, 1 }
-- the arcade's grid, with the added fighters and the two who make room for them
local GRID = { [0] = { [0] = 0x3a, 0x20, 0x1c, 0x26, 0x08, 0x0a, 0x36, -1 }, { [0] = 0x3b, 0x11, 0x02, 0x15, 0x06, 0x2c, 0x2e, -1 },
  { [0] = 0x27, 0x10, 0x00, 0x14, 0x16, 0x07, 0x2f, 0x32 }, { [0] = 0x21, 0x1e, 0x01, 0x13, 0x17, 0x09, 0x28, 0x35 }, { [0] = 0x25, 0x37, 0x04, 0x12, 0x0b, 0x0c, 0x29, 0x31 },
  { [0] = 0x23, 0x22, 0x03, 0x1f, 0x0f, 0x0e, 0x39, 0x2b }, { [0] = 0x3d, 0x24, 0x05, 0x38, 0x2d, 0x0d, 0x33, -1 }, { [0] = 0x1d, 0x3f, 0x41, 0x1b, 0x30, 0x2a, 0x34, -1 } }
if (os.getenv("ONE") or "") ~= "" then -- the original game's
  GRID[0][0], GRID[1][0], GRID[6][0], GRID[7][0], GRID[7][1], GRID[7][2] = -1, -1, -1, -1, 0x3a, 0x1d
end
local MOVES = { { U, 0, -1 }, { D, 0, 1 }, { L, -1, 0 }, { R, 1, 0 } }
local held, wait, seen, old, sel_t, sel_n, fights, f, on, form, since = { 0, 0 }, { 0, 0 }, {}, -1, 0, -99, 0, 0, 0, -1, 0
local function hold(p, b) if held[p] ~= b then flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end held[p] = b end end
local function work(side, m) return PL + (2 * m + side) * SIZE end
local function free(id, side, m) for i = 0, m - 1 do if (r8(work(side, i) + 0x52c) & 0xff) == id then return false end end return id >= 0 end
-- the first step of the shortest way, by the game's own rules
local function step(side, m, col, row, id)
  local from, list = { [row * 8 + col] = 0 }, { { col, row } }
  for _, c in ipairs(list) do
    for _, mv in ipairs(MOVES) do
      local x, y = c[1], c[2]
      repeat x = (x + mv[2]) % 8 y = (y + mv[3]) % 8 until free(GRID[y][x], side, m)
      local k = y * 8 + x
      if from[k] == nil then
        from[k] = from[c[2] * 8 + c[1]] == 0 and mv[1] or from[c[2] * 8 + c[1]]; list[#list + 1] = { x, y }
        if GRID[y][x] == id then return from[k] end
      end
    end
  end
end
local function choose(side, n, say)
  local p = side + 1
  if wait[p] > 0 then wait[p] = wait[p] - 1 if wait[p] < 6 then hold(p, 0) end return end
  local flag, m = r8(SEL + 2 + side) & 0xff, 0
  while m < 3 and flag & (1 << m) ~= 0 and flag & (16 << m) ~= 0 do m = m + 1 end
  if m == 3 then hold(p, n % 40 < 4 and BUTTON[1] or 0) return end
  local id, b = want[side * 3 + m + 1], tonumber(colors:sub(side * 3 + m + 1, side * 3 + m + 1)) or 1
  if flag & (1 << m) == 0 then
    local col, row = s8(SEL + 4 + side), s8(SEL + 6 + side)
    if (r8(SEL + 0x34 + side) & 0xff) ~= m + 1 then hold(p, 0) return end
    local on = r8(work(side, m) + 0x52c) & 0xff
    if on == id then hold(p, BUTTON[b]) say(string.format("PICK %d side %d member %d fighter %02x cell %d,%d", n, p, m, on, col, row))
    else if GRID[row][col] ~= on then say(string.format("WRONG %d side %d cell %d,%d has %02x", n, p, col, row, on)) end hold(p, step(side, m, col, row, id) or 0) end
  else hold(p, n % 3 == 0 and D or BUTTON[1]) end   -- the assist type
  wait[p] = 12
end
local art, least = 0, 999
local function check(n, say, st)
  local rest = r16(0x8C2F6830) & 0xffff
  if n > 1830 and rest < least then least = rest say(string.format("FREE %d objects at frame %d, state %d", rest, n, st)) end
  if n % 10 ~= 0 then return end
  local s = 0
  for a = 0x8CC00000, 0x8CC4A5B8, 148 do s = ((s << 5 | s >> 27) ~ flycast.memory.read32(a)) & 0xffffffff end
  if s ~= art then art = s say(string.format("ART %08x at frame %d, state %d, clock %d", s, n, st, r16(SEL + 0x4c) & 0xffff)) end
end
return function(n, say)
  local st, t = r8(VS) & 0xff, r16(SEL + 0x4c)
  if t ~= sel_t then sel_t = t sel_n = n end
  if st ~= old then say(string.format("STATE %d at frame %d", st, n)) if old < 2 and st >= 1 then fights = fights + 1 f = 0 on = 0 end old = st end
  local now = {}
  for i = 0, 5 do local w = PL + i * SIZE now[#now + 1] = string.format("%02x/%d/%d", r8(w + 0x52c) & 0xff, r8(w + 0x52d) & 0xff, r8(w + 0x524) & 0xff) end
  now = table.concat(now, " ") if now ~= seen then say("TEAMS " .. n .. " " .. now) seen = now end
  if n < 1500 then return end
  if os.getenv("CHECK") then check(n, say, st) end
  if n < 5000 and st == 0 then
    if os.getenv("WORDS") == "7" then w8(PL + 0x52e, 7) w8(SYS + 0x81, 7) end
    if os.getenv("COUNT") == "1" then flycast.memory.write32(PL + 0x504, 0xfdffffff) flycast.memory.write32(PL + 0x508, 0x57ffffff) end
  end
  if n < 1990 then local k = n % 40 for p = 1, two and 2 or 1 do hold(p, (k < 6 and START) or (k >= 20 and k < 26 and COIN) or 0) end return end
  if st == 0 then
    if ends:sub(fights, fights) == "x" then hold(1, 0) hold(2, 0) return end
    for s = 0, two and 1 or 0 do if n - sel_n < 5 then choose(s, n, say) else hold(s + 1, n % 40 < 4 and START or 0) end end
    return
  end
  hold(1, 0) f = f + 1
  if late and st == 4 and f > 500 then late, two = false, true say("JOINS " .. n) end
  hold(2, two and fights == 1 and st == 4 and f < 560 and f % 40 < 20 and (f % 40 < 10 and COIN or START) or 0)
  local e = ends:sub(fights, fights)
  if e == "b" then
    local id, w = 0, 0
    for i = 1, 5, 2 do local p = PL + i * SIZE local t = r8(p + 1) & 0xff if r8(p) & 0xff ~= 0 and t >= 0x18 and t <= 0x1a then id, w = t, p end end
    if id ~= form then say(string.format("FORM %02x at frame %d", id, n)) form, since = id, f end
    if st == 4 then
      w8(VS + 0x40, 60)
      for i = 0, 4, 2 do if r16(PL + i * SIZE + 0x420) & 0xffff > 0 then w16(PL + i * SIZE + 0x420, 144) end end
      if w ~= 0 and f - since > 200 and r16(w + 0x420) & 0xffff > 2 then w16(w + 0x420, 2) end
      hold(1, f % 40 < 20 and R or f % 40 < 24 and BUTTON[5] or 0)
    end
  elseif st == 4 and e ~= "" and e ~= "-" then       -- the beaten side has nearly nothing left, and the clock runs out
    on = on + 1
    if on == 300 then
      for i = 0, 5 do if i % 2 == (e == "w" and 1 or 0) then w16(PL + i * SIZE + 0x420, 1) end end
      w8(VS + 0x40, 2)
      if os.getenv("SCAN") ~= "" then flycast.memory.write32(PL + 0x4d8, tonumber(os.getenv("SCAN"), 16)) end
    end
  end
end

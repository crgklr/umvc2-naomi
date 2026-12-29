-- Both players walk the select screen's cursor over the original fighters' cells, and a picture is taken at the same frame of every stop, to
-- compare one ROM with another (dev/select_cells.py). Only moves that go the same way with and without the added fighters.
-- With NEW=1 (as $ONE) they walk over the added fighters' cells and the two moved ones instead.
local PL, SIZE, SEL, REST = 0x8C2D7088, 0x5A4, 0x8C2FB158
local r8, r16 = flycast.memory.read8, flycast.memory.read16
local U, D, L, R, START, COIN = 0x10, 0x20, 0x40, 0x80, 8, 0x800
local G = { [0] = { [0] = -1, 0x20, 0x1c, 0x26, 0x08, 0x0a, 0x36, -1 }, { [0] = -1, 0x11, 0x02, 0x15, 0x06, 0x2c, 0x2e, -1 },
  { [0] = 0x27, 0x10, 0x00, 0x14, 0x16, 0x07, 0x2f, 0x32 }, { [0] = 0x21, 0x1e, 0x01, 0x13, 0x17, 0x09, 0x28, 0x35 }, { [0] = 0x25, 0x37, 0x04, 0x12, 0x0b, 0x0c, 0x29, 0x31 },
  { [0] = 0x23, 0x22, 0x03, 0x1f, 0x0f, 0x0e, 0x39, 0x2b }, { [0] = -1, 0x24, 0x05, 0x38, 0x2d, 0x0d, 0x33, -1 }, { [0] = -1, 0x3a, 0x1d, 0x1b, 0x30, 0x2a, 0x34, -1 } }
local new = os.getenv("ONE") ~= nil
if new then G[0][0], G[1][0], G[6][0], G[7][0], G[7][1], G[7][2] = 0x3a, 0x3b, 0x3d, 0x1d, 0x3f, 0x41 end
local corner = { [0] = true, [8] = true, [48] = true, [56] = true }
local MOVES = { { U, 0, -1 }, { D, 0, 1 }, { L, -1, 0 }, { R, 1, 0 } }
local todo, held, stops, last = { {}, {} }, { 0, 0 }, 0, 0
for y = 0, 7 do for x = 0, 7 do local id = G[y][x]
  if id >= 0 and (new and (id > 58 or id == 0x3a or id == 0x1d) or not new and id ~= 0x3a and id ~= 0x1d) then table.insert(todo[1], id) table.insert(todo[2], 1, id) end end end
local function hold(p, b) if held[p] ~= b then flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end held[p] = b end end
local function step(col, row, want)
  local from, list = { [row * 8 + col] = 0 }, { { col, row } }
  for _, c in ipairs(list) do
    for _, mv in ipairs(MOVES) do
      local x, y, same = c[1], c[2], true
      repeat x = (x + mv[2]) % 8 y = (y + mv[3]) % 8 if corner[y * 8 + x] and not new then same = false end until G[y][x] >= 0
      local k = y * 8 + x
      if same and from[k] == nil then
        from[k] = from[c[2] * 8 + c[1]] == 0 and mv[1] or from[c[2] * 8 + c[1]]; list[#list + 1] = { x, y }
        if G[y][x] == want then return from[k] end
      end
    end
  end
end
return function(n, say)
  if n < 1500 then return end
  if n < 1990 then local k = n % 40 for p = 1, 2 do hold(p, (k < 6 and START) or (k >= 20 and k < 26 and COIN) or 0) end return end
  -- the screen's own clock, so that a longer load does not count
  local t = 0xe10 - (r16(SEL + 0x4c) & 0xffff)
  if t < 60 or t == last then if t < 60 then hold(1, 0) hold(2, 0) end return end
  last = t
  local k = t % 24
  if k == 0 then
    for p = 1, 2 do
      local on, want = r8(PL + (p - 1) * SIZE + 0x52c) & 0xff, todo[p][1]
      if on == want then table.remove(todo[p], 1) want = todo[p][1] end
      if want then hold(p, step(r8(SEL + 3 + p) & 0xff, r8(SEL + 5 + p) & 0xff, want) or 0) end
    end
  elseif k == 4 then hold(1, 0) hold(2, 0)
  elseif k == 20 and (todo[1][1] or todo[2][1]) then
    local a, b = r8(PL + 0x52c) & 0xff, r8(PL + SIZE + 0x52c) & 0xff
    stops = stops + 1
    say(string.format("STOP %d time %d %02x %02x", stops, t, a, b))
    os.execute(string.format("sleep 0.12; LD_LIBRARY_PATH= import -window root /m/snap/stop_%03d_%02x_%02x.png 2>/dev/null", stops, a, b))
  end
end

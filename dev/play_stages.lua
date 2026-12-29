-- A fight on each of the chosen stages that shows all of it: $STAGE="address kind kind ..." is arcade_stage_force's address in hex and what goes
-- there (100 and up: an added stage and 99; 1 to 9: one of the game's and 1). Start, left edge, right edge, super jumps, hyper combos' darkened
-- picture, the round's end; then back to the select for the next stage. Two people, so that nobody moves by himself. Says where the camera went.
local PL, SIZE, VS, SYS, SCR = 0x8C2D7088, 0x5A4, 0x8C2F8338, 0x8C2D6F88, 0x8C2D9260
local START, COIN, U, D, L, R = 8, 0x800, 0x10, 0x20, 0x40, 0x80
local r8, r16, r32, w8, w16, w32 = flycast.memory.read8, flycast.memory.read16, flycast.memory.read32, flycast.memory.write8, flycast.memory.write16, flycast.memory.write32
local at, list = (os.getenv("STAGE") or ""):match("^(%x+)([%d ]*)")
local kinds, turn, from = {}, 1, 0
if at then at = tonumber(at, 16) | 0x80000000 for k in list:gmatch("%d+") do kinds[#kinds + 1] = tonumber(k) end end
local teams = os.getenv("TEAMS") if not teams or teams == "" then teams = "00 01 02 03 04 05" end
local want = {} for t in teams:gmatch("%x+") do want[#want + 1] = tonumber(t, 16) end
local slot = { want[1], want[4], want[2], want[5], want[3], want[6] }
local held, old, f, part, low, high = { 0, 0 }, -1, 0, "", {}, {}
local BUF, least, most = 0x8C313250, 1e18, 0      -- where the library writes what can be seen through: 589,824 bytes for each picture
local function hold(p, b) if held[p] ~= b then flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end held[p] = b end end
local function both(b) hold(1, b) hold(2, b) end
local function real(a) return string.unpack("<f", string.pack("<I4", r32(a) & 0xffffffff)) end
local plan = {      -- from this frame of the fight on: what it is called, what is pressed at the frames after it
  { 1, "start", function() both(0) end }, { 150, "left", function(k) both(k < 330 and L or 0) end }, { 510, "right", function(k) both(k < 420 and R or 0) end },
  { 990, "jump", function(k) k = k % 110 hold(1, k < 3 and D or k < 14 and U or 0) hold(2, 0) end },
  { 1320, "super", function(k) k = k % 240 hold(2, 0) hold(1, k < 4 and D or k < 8 and D | R or k < 11 and R or k < 15 and R | 6 or 0) end },
  { 1800, "end", function(k) both(0) if k < 3 then for i = 1, 5, 2 do w16(PL + i * SIZE + 0x420, 0) end w8(VS + 0x40, 1) end end } }
return function(n, say)
  local st, kind = r8(VS) & 0xff, kinds[turn]
  n = n - from
  if kind and n > 300 then w32(at, kind) end
  if st ~= old then say(string.format("STATE %d at frame %d (%.1f s), stage %d, kind %s", st, n + from, (n + from) / 60, r8(0x8C2D96A4) & 0xff, kind)) old = st end
  if st == 4 then
    f = f + 1
    local list = r32((r32(BUF) & 0x1fffffff | 0x80000000) + 8) & 0x1fffffff least = math.min(least, list) most = math.max(most, list)
    local now for _, p in ipairs(plan) do if f >= p[1] then now = p end end
    if now[2] ~= part then
      if part ~= "" then say(string.format("DONE %s: eye x %.0f..%.0f y %.0f..%.0f, see-through list to %x of %x", part, low[1], high[1], low[2], high[2], most, least)) end
      part = now[2] low, high, most = { 1e9, 1e9 }, { -1e9, -1e9 }, 0 say(string.format("PART %s of %s at frame %d", part, kind, n + from))
    end

    for i = 1, 2 do local v = real(SCR + 4 * i + 8) low[i] = math.min(low[i], v) high[i] = math.max(high[i], v) end
    if part ~= "end" then w8(VS + 0x40, 60) w8(VS + 0x5a, 5) for i = 0, 5 do w16(PL + i * SIZE + 0x420, 144) end end
    now[3](f - now[1])
  elseif st > 7 and f > 0 and kinds[turn + 1] then      -- to the select, for the next
    both(0) turn, f, part, from = turn + 1, 0, "", from + n - 1900
    w8(SYS + 2, 0)
  elseif st > 0 and n > 2200 then both(0)
  elseif n > 1500 then
    local k = n % 40
    if n < 1990 then both(from == 0 and ((k < 6 and START) or (k >= 20 and k < 26 and COIN)) or 0) else both((k < 5) and 0x400 or 0) end
    if n > 1990 then for i = 0, 5 do w8(PL + i * SIZE + 0x52c, slot[i + 1]) end end
  end
end

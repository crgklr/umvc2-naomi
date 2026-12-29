-- One player goes straight to the last fight of the route: Abyss and his three forms, each left alone for a while and then down to its last life.
local PL, SIZE, VS, SYS = 0x8C2D7088, 0x5A4, 0x8C2F8338, 0x8C2D6F84
local START, COIN = 8, 0x800
local r8, r16, r32, w8, w16 = flycast.memory.read8, flycast.memory.read16, flycast.memory.read32, flycast.memory.write8, flycast.memory.write16
-- the badge's texture and the title's lettering, kept in memory from the start: their sum, to see that nothing writes there
local function kept() local v = 0 for a = 0x8DA53A00, 0x8DA7BAFC, 4 do v = ((v << 5 | v >> 27) ~ r32(a)) & 0xffffffff end return v end
local team = {} for t in (os.getenv("TEAMS") or ""):gmatch("%x+") do if #team < 3 then team[#team + 1] = tonumber(t, 16) end end      -- $TEAMS: his three
local held, old, form, since, f = 0, -1, -1, 0, 0
local function hold(b) if held ~= b then flycast.input.releaseButtons(1, 0xffff) if b ~= 0 then flycast.input.pressButtons(1, b) end held = b end end
return function(n, say)
  local st = r8(VS) & 0xff
  if n % 1500 == 0 then say(string.format("KEPT %08x at frame %d", kept(), n)) end
  if st ~= old then say(string.format("STATE %d at frame %d", st, n)) old = st end
  if st >= 1 and n > 2200 then
    f = f + 1; local id, w = 0, 0
    for i = 1, 5, 2 do local p = PL + i * SIZE local t = r8(p + 1) & 0xff if r8(p) & 0xff ~= 0 and t >= 0x18 and t <= 0x1a then id, w = t, p end end
    if id ~= form then say(string.format("FORM %02x at frame %d", id, n)) form = id; since = f end
    if st == 4 then
      w8(VS + 0x40, 60)
      for i = 0, 4, 2 do if r16(PL + i * SIZE + 0x420) & 0xffff > 0 then w16(PL + i * SIZE + 0x420, 144) end end
      if w ~= 0 and f - since > 500 and r16(w + 0x420) & 0xffff > 2 then w16(w + 0x420, 2) end
      hold(f % 40 < 20 and 0x80 or f % 40 < 24 and 2 or 0)
    else hold(0) end
    if f % 300 == 0 then say(string.format("AT f%d form %02x life %d", f, form, w ~= 0 and r16(w + 0x420) & 0xffff or -1)) end
  elseif n > 1500 then
    local k, b = n % 40, 0
    if n < 1990 then b = (k < 6 and START) or (k >= 20 and k < 26 and COIN) or 0 else b = (k < 5) and 0x400 or 0 end
    hold(b)
    if n > 1990 then for i = 1, #team do w8(PL + (i - 1) * 2 * SIZE + 0x52c, team[i]) end end
    w8(PL + 0x52e, 7) w8((r32(SYS) & 0x1fffffff | 0x80000000) + 0x81, 7)         -- the route's last fight
    if n % 100 == 0 then local t = {} for i = 0, 5 do t[#t + 1] = string.format("%02x", r8(PL + i * SIZE + 0x52c) & 0xff) end say("TEAMS at frame " .. n .. " " .. table.concat(t, " ")) end
  end
end

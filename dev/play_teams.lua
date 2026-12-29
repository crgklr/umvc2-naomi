-- Two chosen teams fight, both played by the computer. $TEAMS: six fighter numbers in hex, player 1's three first. Writes a sum of the fighters'
-- memory for every frame of the fight, to compare one ROM with another, and every hit.
local PL, SIZE, VS, SYS = 0x8C2D7088, 0x5A4, 0x8C2F8338, 0x8C2D6F88
local START, X, COIN = 8, 0x400, 0x800
local r8, r16, r32, w8 = flycast.memory.read8, flycast.memory.read16, flycast.memory.read32, flycast.memory.write8
local want = {} for t in (os.getenv("TEAMS") or "00 01 02 03 04 05"):gmatch("%x+") do want[#want + 1] = tonumber(t, 16) end
local slot = { want[1], want[4], want[2], want[5], want[3], want[6] }   -- the works take turns between the sides
local words, count = (os.getenv("COUNT") or ""):match("(%x+) (%d+)") -- a counting build's words
if words then words = tonumber(words, 16) | 0x80000000; count = tonumber(count) end
local ending, cut = os.getenv("ENDING")
local last, held, old, f, humans = {}, 0, -1, 0, os.getenv("HUMANS")
local function hold(b) if held ~= b then for p = 1, 2 do flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end end held = b end end
return function(n, say)
  local st = r8(VS) & 0xff
  if st ~= old then say(string.format("STATE %d at frame %d", st, n)) old = st end
  if st >= 1 and n > 2200 then
    hold(0); f = f + 1
    -- $ENDING=ko or time: both sides nearly beaten, or the clock nearly out, once the fight is on
    if ending and st == 4 and not cut then cut = f + 400 end
    if cut and f == cut then
      if ending == "ko" then for i = 0, 5 do flycast.memory.write16(PL + i * SIZE + 0x420, 1) end else w8(VS + 0x40, 2) end
    end
    local sums = {}
    for i = 0, 5 do
      local w, s = PL + i * SIZE, 0
      if not humans and (r8(w + 0x525) & 0xff) == 0 then w8(w + 0x525, 1) end
      for a = 0, SIZE - 4, 4 do s = ((s << 5 | s >> 27) ~ r32(w + a)) & 0xffffffff end
      sums[#sums + 1] = string.format("%08x", s)
      local v = r16(w + 0x420) & 0xffff
      if last[i] and v < last[i] then say(string.format("HIT f%d work %d fighter %02x lost %d, %d left", f, i, r8(w + 1) & 0xff, last[i] - v, v)) end
      last[i] = v
    end
    say(string.format("F%d %d %s", f, st, table.concat(sums, " ")))
    if words and f % 300 == 0 then local t = {} for i = 0, count - 1 do t[#t + 1] = r32(words + 4 * i) end say("CALLS " .. table.concat(t, " ")) end
    if f == 1 or f % 600 == 0 then local t = {} for i = 0, 5 do t[#t + 1] = string.format("%02x:%d", r8(PL + i * SIZE + 1) & 0xff, r16(PL + i * SIZE + 0x420) & 0xffff) end say("AT f" .. f .. " " .. table.concat(t, " ")) end
  elseif n > 1500 then
    local k = n % 40
    if n < 1990 then hold((k < 6 and START) or (k >= 20 and k < 26 and COIN) or 0) else hold((k < 5) and X or 0) end
    if n > 1990 then for i = 0, 5 do w8(PL + i * SIZE + 0x52c, slot[i + 1]) end end
  end
end

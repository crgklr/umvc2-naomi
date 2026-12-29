-- $TEAMS, both sides played by the computer, life topped up: writes each special move, super, assist and tag that every fighter does, as
-- "MOVE frame work fighter act move" lines, a count of them at the end of each 600 frames, and an F line per frame.
local PL, SIZE, VS = 0x8C2D7088, 0x5A4, 0x8C2F8338
local r8, r16, w8, w16 = flycast.memory.read8, flycast.memory.read16, flycast.memory.write8, flycast.memory.write16
local want = {} for t in os.getenv("TEAMS"):gmatch("%x+") do want[#want + 1] = tonumber(t, 16) end
local slot = { want[1], want[4], want[2], want[5], want[3], want[6] }
local f, last, held = 0, {}, 0
local function hold(b) if held ~= b then for p = 1, 2 do flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end end held = b end end
return function(n, say)
  local st = r8(VS) & 0xff
  if st >= 1 and n > 2200 then
    hold(0) f = f + 1
    if st == 4 then w8(VS + 0x40, 60) if f % 300 == 0 then w8(VS + 0x5a, 5) w8(VS + 0x5b, 5) end end
    for i = 0, 5 do
      local w = PL + i * SIZE
      if (r8(w + 0x525) & 0xff) == 0 then w8(w + 0x525, 1) end
      local v = r16(w + 0x420) & 0xffff if st == 4 and v > 0 and v < 30 then w16(w + 0x420, 144) end
      local s = r8(w) & 0xff ~= 0 and string.format("%02x act %d move %d.%d", r8(w + 1) & 0xff, r8(w + 0x1d0) & 0xff, r8(w + 0x1e9) & 0xff, r8(w + 0x411) & 0xff) or ""
      if s ~= last[i] then last[i] = s if s ~= "" then say(string.format("MOVE f%d work %d %s", f, i, s)) end end
    end
    say(string.format("F%d %d", f, st))
  elseif n > 1990 then
    hold(n % 40 < 5 and 0x400 or 0)
    for i = 0, 5 do w8(PL + i * SIZE + 0x52c, slot[i + 1]) end
  end
end

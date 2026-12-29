-- The first fight of a new game for one player against the computer, whose team is the last three of $TEAMS: what its lead does from the entrance on,
-- while player 1 only stands there. For dev/same_many.py --one.
local PL, SIZE, VS = 0x8C2D7088, 0x5A4, 0x8C2F8338
local r8, r16, r32, w8 = flycast.memory.read8, flycast.memory.read16, flycast.memory.read32, flycast.memory.write8
local want = {} for t in os.getenv("TEAMS"):gmatch("%x+") do want[#want + 1] = tonumber(t, 16) end
local slot, f, last, held, told = { want[1], want[4], want[2], want[5], want[3], want[6] }, 0, nil, 0, false
return function(n, say)
  local st = r8(VS) & 0xff
  if not told then told = true local t = {} for i = 0, 5 do t[#t + 1] = string.format("%08x", r32(PL + i * SIZE + 0x20c)) end say("OPPONENTS before the fight: " .. table.concat(t, " ")) end
  local b = st == 0 and n % 40 < 5 and 0x400 or 0
  if b ~= held then flycast.input.releaseButtons(1, 0xffff) if b ~= 0 then flycast.input.pressButtons(1, b) end held = b end
  if st == 0 then for i = 0, 5 do w8(PL + i * SIZE + 0x52c, slot[i + 1]) end return end
  f = f + 1
  local w = PL + SIZE
  local s = string.format("st%d fighter %02x cpu %02x act %d move %d", st, r8(w + 1) & 0xff, r8(w + 0x525) & 0xff, r8(w + 0x1d0) & 0xff, r8(w + 0x1e9) & 0xff)
  if s ~= last then last = s say(string.format("LEAD f%d %s life %d-%d x %.0f", f, s, r16(PL + 0x420), r16(w + 0x420), string.unpack("<f", string.pack("<I4", r32(w + 0x34) & 0xffffffff)))) end
  say(string.format("F%d %d", f, st))
end

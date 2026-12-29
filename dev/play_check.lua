-- Scripted moves of one fighter against an opponent who stands (or jumps along), to measure what the guide of UMVC2's rebalance promises.
-- $CHECK: sakura, jin, zangief, thanos or rogue. Player 1's point fighter is the first of $TEAMS. Writes a line whenever the fighter's state changes.
local PL, SIZE, VS = 0x8C2D7088, 0x5A4, 0x8C2F8338
local START, COIN, U, D, L, R, LP, HP, A1, LK, HK = 8, 0x800, 0x10, 0x20, 0x40, 0x80, 4, 2, 1, 0x400, 0x200
local r8, r16, r32, w8, w16, w32 = flycast.memory.read8, flycast.memory.read16, flycast.memory.read32, flycast.memory.write8, flycast.memory.write16, flycast.memory.write32
local function fl(a) return string.unpack("<f", string.pack("<I4", r32(a) & 0xffffffff)) end
local want = {} for t in os.getenv("TEAMS"):gmatch("%x+") do want[#want + 1] = tonumber(t, 16) end
local slot = { want[1], want[4], want[2], want[5], want[3], want[6] }
local held, f, old, seen, q = { 0, 0 }, 0, -1, nil, {}
local function hold(p, b) if held[p] ~= b then flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end held[p] = b end end
-- a script is a list of { player 1's buttons, player 2's, frames, bars to set first, text }
local function add(b, n, b2, bars, text) for k = 1, n do q[#q + 1] = { b, b2 or 0, k == 1 and bars, k == 1 and text } end end
local F, B, check = R, L, os.getenv("CHECK")
local function motion(m, b) for _, x in ipairs(m) do add(x, 3) end add(b, 4) end
add(0, 60)
if check == "sakura" then
  for bars = 1, 3 do add(0, 40, 0, bars, "back, down, down-back + light kick with " .. bars .. " bars") motion({ B, D, D | B }, D | B | LK) add(0, 330) end
elseif check == "rogue" then
  for bars = 0, 1 do add(0, 40, 0, bars, "quarter circle back + both punches with " .. bars .. " bars") motion({ D, D | B, B }, B | LP | HP) add(0, 330) end
elseif check == "jin" then
  add(0, 1, 0, false, "dash") add(LP | HP | F, 4) add(0, 90)
elseif check == "zangief" then
  -- both punches are his lariat: forward, forward
  for back = 1, 0, -1 do add(0, 30, 0, false, back == 0 and "forward, forward" or "forward, forward, then back from step 11 on") add(F, 3) add(0, 3) add(F, 3) add(0, 18) add(back == 1 and B or 0, 19) add(0, 90) end
elseif check == "thanos" then
  add(F, 90) for k = 1, 4 do add(0, 40, 0, false, "both jump, forward + heavy punch") add(U, 5, U) add(F, 4 + 4 * k) add(F | HP, 4) add(0, 150) add(F, 40) end
end
return function(n, say)
  local st = r8(VS) & 0xff
  if st ~= old then say(string.format("STATE %d at frame %d, stage %d", st, n, r8(0x8C2D96A4) & 0xff)) old = st end
  if st == 4 and n > 2200 then
    f = f + 1; w8(VS + 0x40, 60)
    local s = q[f] if not s then hold(1, 0) hold(2, 0) return end
    if s[3] then w8(VS + 0x5a, s[3]) w16(VS + 0x56, 0) end
    if s[4] then say(string.format("DO f%d %s", f, s[4])) seen = nil end
    hold(1, s[1]) hold(2, s[2])
    local w, e = PL, PL + SIZE
    local now = string.format("act %d move %d step %d bars %d | friends' acts %d %d | opponent act %d life %d", r8(w + 0x1d0) & 0xff, r8(w + 0x1e9) & 0xff, r8(w + 6) & 0xff, r8(VS + 0x5a) & 0xff,
      r8(w + 2 * SIZE + 0x1d0) & 0xff, r8(w + 4 * SIZE + 0x1d0) & 0xff, r8(e + 0x1d0) & 0xff, r16(e + 0x420) & 0xffff)
    if now ~= seen then say(string.format("NOW f%d x %.1f y %.1f speed %.3f %s", f, fl(w + 0x34), fl(w + 0x38), fl(w + 0x5c), now)) seen = now end
  elseif n > 1500 and st < 1 or n <= 2200 and n > 1500 then
    local k, b = n % 40, 0
    if n < 1990 then b = (k < 6 and START) or (k >= 20 and k < 26 and COIN) or 0 else b = (k < 5) and LK or 0 end
    hold(1, b) hold(2, b)
    if n > 1990 then for i = 0, 5 do w8(PL + i * SIZE + 0x52c, slot[i + 1]) end end
  else hold(1, 0) hold(2, 0) end
end

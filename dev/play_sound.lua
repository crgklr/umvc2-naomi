-- For the sound's tests: starts a fight with $TEAMS (as play_moves.lua, nobody moves), then asks for the sounds of $SOUNDS, "frame op a b c, ...",
-- frames counted from the start of the fight. op: 1 a fighter's sound (work, number of his table, pan), 2 a stage's (kind, number, pan), 3 its volume,
-- 4 a request to the sound driver, 7 a frame's sound code (work, code, pan), 8 a sequence of a fighter's bank (work, sequence, pan), 9 a word written (address, value), 10 a song by stream_req's number (0 to 29 the game's, 32 and up the added stages'),
-- 99 the end of the run, 11 an added song goes on so many times 8 KB (0.74 s) before its end, 0 a song before the
-- fight: "0 0 n" with n the added stage's song, 1 to 11. The words it writes to are found by their mark (arcade_sound_test in arcade_sound.c).
local PL, SIZE, VS, SND = 0x8C2D7088, 0x5A4, 0x8C2F8338, nil
local r8, r16, r32, w8, w16, w32 = flycast.memory.read8, flycast.memory.read16, flycast.memory.read32, flycast.memory.write8, flycast.memory.write16, flycast.memory.write32
local want = {} for t in ((os.getenv("TEAMS") or ""):match("%x.*") or "00 01 02 03 04 05"):gmatch("%x+") do want[#want + 1] = tonumber(t, 16) end
local slot, song, list = { want[1], want[4], want[2], want[5], want[3], want[6] }, 0, {}
for e in (os.getenv("SOUNDS") or ""):gmatch("[^,]+") do
  local t = {} for x in e:gmatch("%S+") do t[#t + 1] = tonumber(x) end
  if t[2] == 0 then song = t[3] else list[#list + 1] = t end
end
local held, old, f, painted = { 0, 0 }, -1, 0, 0
local function hold(p, b) if held[p] ~= b then flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end held[p] = b end end
return function(n, say)
  if not SND and n > 600 and n % 60 == 0 then
    for a = 0x8C3B7000, 0x8C3FAFFC, 4 do if r32(a) & 0xffffffff == 0x54534554 and r32(a + 4) == 0 then SND = a say(string.format("SOUND WORDS at %08x", a)) break end end
  end
  if os.getenv("WORDS") == "paint" and (n == 620 or n == 1450 or f == 1 or f == 600) and n ~= painted then      -- is 0x0dc20000 to 0x0dd00000 used by the game?
    painted = n
    local c, lo, hi = 0, nil, nil
    for a = 0x8DC20000, 0x8DCFFFFC, 4 do
      if n == 620 then w32(a, 0x5AA55AA5) elseif r32(a) & 0xffffffff ~= 0x5AA55AA5 then c = c + 1 lo = lo or a hi = a end
    end
    say(string.format("PAINT at frame %d: %d words changed, %x to %x", n, c, lo or 0, hi or 0))
  end
  if SND and song > 0 then w32(SND + 4, song) end
  local st = r8(VS) & 0xff
  if st ~= old then say(string.format("STATE %d at frame %d", st, n)) old = st end
  if st >= 1 and n > 2200 then
    f = f + 1; hold(1, 0) hold(2, 0)
    if st == 4 then w8(VS + 0x40, 60) end                                     -- the clock stands still
    if f == 1 then local t = {} for i = 0, 5 do t[#t + 1] = string.format("%02x", r8(PL + i * SIZE + 1) & 0xff) end say("FIGHT at frame " .. n .. ": " .. table.concat(t, " ")) end
    for _, t in ipairs(list) do if t[1] == f and SND then
      if t[2] == 99 then say("DONE") elseif t[2] == 9 then w32(t[3], t[4]) else for i = 1, 3 do w32(SND + 8 + 4 * i, t[2 + i] or 0) end w32(SND + 8, t[2]) end
      say(string.format("SOUND f%d n%d: %s", f, n, table.concat(t, " ")))
    end end
    if f % 60 == 0 then say(string.format("AT f%d n%d song state %d at %x", f, n, r16(0x8C353F84 + 0x84 + 0x40), r32(0x8C353F84 + 0x84 + 0x74))) end
  elseif n > 1500 then
    local k, b = n % 40, 0
    if n < 1990 then b = (k < 6 and 8) or (k >= 20 and k < 26 and 0x800) or 0 else b = (k < 5) and 0x400 or 0 end      -- start and coin, then A
    hold(1, b) hold(2, b)
    if n > 1990 then for i = 0, 5 do w8(PL + i * SIZE + 0x52c, slot[i + 1]) end end
  end
end

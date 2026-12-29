-- Several fights in one run, for dev/same_many.py: from a saved state of the select screen, each line of /m/many.lua's teams is played by one of the
-- other scripts for a number of frames, and what it writes goes to out/NUMBER.txt.
local J = dofile("/m/many.lua")
-- J.random: also writes both random number generators' state in every frame
local env, now, ask, mode, n, item, play, out, f = os.getenv, nil, nil, "boot", 0, 0, nil, nil, 0
os.getenv = function(k) return k == "TEAMS" and now or env(k) end
local START, COIN = 8, 0x800
local held = 0
local function hold(b) if held ~= b then for p = 1, J.one and 1 or 2 do flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end end held = b end end
local function overlay()
  if not ask then return end
  if ask == "save" then flycast.emulator.saveState(9) else flycast.emulator.loadState(9) end
  -- the random numbers and the frame counters start the same in every ROM, however long its files took to load
  if ask == "load" then
    local m = flycast.memory
    m.write32(0x8C266C20, 1)       -- nl_random_next: nlRand's; the next is Rnd's
    m.write8(0x8C283048, 1) m.write8(0x8C283049, 0xc3) m.write32(0x8C2D6F98, 2000) m.write32(0x8C2D6FA4, 2000) m.write32(0x8C2D6FA8, 0) m.write8(0x8C2D7008, 0)
  end
  ask = nil for p = 1, 2 do flycast.input.releaseButtons(p, 0xffff) end
end
local function next_item(say)
  if out then out:close() say("DONE " .. J.teams[item][1]) end
  item = item + 1 f = 0
  if not J.teams[item] then say("ALL DONE") os.execute("kill -9 $PPID") return end
  now = J.teams[item][2] play = dofile("/t/" .. J.script) out = io.open("/m/out/" .. J.teams[item][1] .. ".txt", "w")
  n = 1990 ask = "load" mode = "play"
end
return function(frame, say)
  if frame == 1 then flycast_callbacks.overlay = overlay end
  if ask then return end
  n = n + 1
  if mode == "boot" then
    local k = n % 40
    -- J.force: the address of arcade_stage_force, and the third thing of each team the stage it had in the other ROM. The select screen decides
    -- it as it opens, before the state is saved, so a run's fights are all on the first one's
    if J.force and n >= 1000 then flycast.memory.write32(J.force, J.teams[1][3] + 1) end
    if n >= 1500 and n < 1990 then hold((k < 6 and START) or (k >= 20 and k < 26 and COIN) or 0) elseif n >= 1990 then hold(0) ask = "save" mode = "saved" end
  elseif mode == "saved" then next_item(say)
  else
    play(n, function(s)
      if s:sub(1, 2) == "F1" and f == 0 then local m = flycast.memory m.write32(0x8C266C20, 1) m.write8(0x8C283048, 1) m.write8(0x8C283049, 0xc3)      -- the select screens draw different numbers
        out:write("STAGE ", flycast.memory.read8(0x8C2D96A4) & 0xff, "\n") end
      if J.random and s:sub(1, 1) == "F" then out:write(string.format("RND %d %02x%02x %08x\n", f + 1, flycast.memory.read8(0x8C283048) & 0xff, flycast.memory.read8(0x8C283049) & 0xff, flycast.memory.read32(0x8C266C20) & 0xffffffff)) end
      out:write(s, "\n") if s:sub(1, 1) == "F" then f = f + 1 end end)
    if J.pictures and f > 0 and f % J.pictures == 0 then os.execute(string.format("import -window root /m/out/%d_%05d.png", J.teams[item][1], f)) end
    if f >= J.frames or n > 9000 then next_item(say) end
  end
end

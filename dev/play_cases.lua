-- Plays the fights that dev/scenarios.py wrote to jobs.lua in the run's folder: for each one it goes back to a saved state of the two teams
-- standing at the start of the round, presses the listed buttons in the listed frames, and writes the fighters' memory in the frames asked for.
-- One saved state per pair of teams, made here the first time from another one of the select screen.
local PL, SIZE, VS, TIMER, POOL = 0x8C2D7088, 0x5A4, 0x8C2F8338, 0x8C2D6F98, 0x8C2D979C
local START, COIN, LK = 8, 0x800, 0x400
local M = flycast.memory
local r8, r32, w8, w16, w32 = M.read8, M.read32, M.write8, M.write16, M.write32
local J = dofile("/m/jobs.lua")
local mode, ask, job, after, held = J.select and "load" or "boot", nil, 0, 0, { 0, 0 }
local base, tick, out, pokes, todo, ready = 0, nil, nil, nil, {}, {}
for i in pairs(J.lineups) do ready[i] = J.lineups[i].saved end
local function hold(p, b) if held[p] ~= b then flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end held[p] = b end end
local function free() held = { -1, -1 } hold(1, 0) hold(2, 0) end
local function region(a, n) local t = {} for i = 0, n - 1 do t[i + 1] = string.pack("<I4", r32(a + 4 * i) & 0xffffffff) end return table.concat(t) end
local function dump(t)
  local s = { string.pack("<i4", t), region(PL, 2501), region(VS, 64) }
  local n, o = 0, {}
  if J.jobs[job].objects then
    for i = 0, 255 do local a = POOL + i * 0x1D0 if r8(a + 0x12C) & 0xff ~= 0 then n = n + 1 o[n] = string.pack("<I4", i) .. region(a, 116) end end
  end
  out:write(s[1], s[2], s[3], string.pack("<I4", n), table.concat(o))
end
local seen = {}
-- for entrances and win poses: every change of animation of the fighters in the fight, and a picture every so often
local function scene(say, j, t)
  for i = 0, 5 do
    local w = PL + i * SIZE
    if r8(w) & 0xff ~= 0 then
      local s = string.format("%02x %d:%d act %d", r8(w + 1) & 0xff, r8(w + 0x159) & 0xff, r8(w + 0x158) & 0xff, r8(w + 0x1d0) & 0xff)
      if seen[i] ~= s then seen[i] = s say(string.format("SCENE %s t%d st%d work %d fighter %s", j.id, t, r8(VS) & 0xff, i, s)) end
    end
  end
  if t % j.every == 0 then os.execute(string.format("import -window root /m/snap/%s_%04d.png", j.id, t)) end
end
local function next_job(say)
  if out then out:close() out = nil say("DONE " .. J.jobs[job].id) end
  job = job + 1
  local j = J.jobs[job]
  if not j then say("ALL DONE") os.execute("kill -9 $PPID") end
  seen = {}
  if j.scene ~= 'intro' and ready[j.lineup] then base = ready[j.lineup] ask = { "load", 10 + j.lineup } mode = "wait"
  else ask = { "load", 9 } mode = "wait" end
end
-- runs on the drawing side, where saving and loading a state is safe
local function overlay()
  if not ask then return end
  local what, n = ask[1], ask[2]
  if what == "save" then flycast.emulator.saveState(n) else flycast.emulator.loadState(n) end
  ask = nil after = 0 free() tick = nil
end
return function(n, say)
  if n == 1 then flycast_callbacks.overlay = overlay end
  if ask then return end
  after = after + 1
  if mode == "load" then if n > 20 then next_job(say) end return end
  if mode == "boot" then
    local k = n % 40
    if n < 1500 then return end
    if n < 1990 then local b = (k < 6 and START) or (k >= 20 and k < 26 and COIN) or 0 hold(1, b) hold(2, b) return end
    say("SELECT") ask = { "save", 9 } mode = "load" return
  end
  if mode == "wait" then
    local j = J.jobs[job]
    if j.scene ~= 'intro' and ready[j.lineup] then
      mode = "play" tick = nil out = io.open("/m/out/" .. j.id .. ".bin", "wb")
      pokes, todo = {}, {}
      for _, p in ipairs(j.pokes) do pokes[p[1]] = pokes[p[1]] or {} table.insert(pokes[p[1]], p) end
      for _, k in ipairs(j.keys) do for t = k[1], k[1] + (k[4] or 5) - 1 do local x = todo[t] or { 0, 0 } x[k[2]] = x[k[2]] | k[3] todo[t] = x end end
    else mode = "choose" end
  end
  if mode == "choose" then
    local l = J.lineups[J.jobs[job].lineup]
    local st = r8(VS) & 0xff
    local j = J.jobs[job]
    if j.scene == 'intro' and st > 0 then
      j.t = (j.t or 0) + 1 if st < 3 then w8(0x8C283048, j.rnd[1]) w8(0x8C283049, j.rnd[2]) end
      scene(say, j, j.t) if st == 4 then j.over = (j.over or 0) + 1 if j.over > 30 then next_job(say) return end end
    end
    for i = 0, 5 do
      if st == 0 then w8(PL + i * SIZE + 0x52c, l[i + 1]) end
      if st < 4 then w8(PL + i * SIZE + 0x4c9, l[i + 7]) end
    end
    if os.getenv("CHECK") and after % 400 == 0 then say(string.format("CHOOSE %d st %d", after, st)) os.execute("import -window root /m/snap/c" .. after .. ".png") end
    if st == 0 then local b = after % 40 < 5 and LK or 0 hold(1, b) hold(2, b) else hold(1, 0) hold(2, 0) end
    if st ~= 4 then l.since = nil if after > 4000 then say("STUCK") os.execute("kill -9 $PPID") end return end
    l.since = (l.since or 0) + 1
    w8(VS + 0x30, 4) w8(VS + 0x40, 99)
    if l.since < 100 or j.scene == 'intro' then return end
    ready[J.jobs[job].lineup] = r32(TIMER)
    say(string.format("LINEUP %d %d", J.jobs[job].lineup, r32(TIMER)))
    ask = { "save", 10 + J.jobs[job].lineup } mode = "again" return
  end
  if mode == "again" then job = job - 1 out = nil next_job(say) return end
  if mode == "play" then
    local j = J.jobs[job]
    local t = r32(TIMER) - base - 3 + j.from
    if t == tick or t < j.from then return end
    tick = t
    if pokes[t] then for _, p in ipairs(pokes[t]) do if p[3] == 1 then w8(p[2], p[4]) elseif p[3] == 2 then w16(p[2], p[4]) else w32(p[2], p[4]) end end end
    if j.marks == true and t >= j.first or j.marks ~= true and j.marks[t] then dump(t) end
    if j.shots and j.shots[t] then os.execute("import -window root /m/snap/" .. j.id .. "_" .. t .. ".png") end
    if j.scene and t >= 0 then scene(say, j, t) end
    if t >= j.last then hold(1, 0) hold(2, 0) next_job(say) return end
    local x = todo[t + J.shift] or { 0, 0 }
    hold(1, x[1]) hold(2, x[2])
  end
end

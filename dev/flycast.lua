-- For dev/flycast_run.sh: writes what is in memory at the places the new code uses, and plays the input script in $PLAY.
local frame, words = 0, os.getenv("WORDS") or ""
local function hex(a, n) local t = {} for i = 0, n - 1 do t[#t + 1] = string.format("%04x", flycast.memory.read16(a + 2 * i) & 0xffff) end return table.concat(t, " ") end
local stop = os.getenv("STOP") or ""      -- $STOP: the run is over when a line has this in it
local function say(s) io.stdout:write(s .. "\n") io.stdout:flush() if stop ~= "" and s:find(stop, 1, true) then io.stdout:write("STOPPED\n") io.stdout:flush() os.exit(0) end end
local play = nil
if (os.getenv("PLAY") or "") ~= "" then play = dofile("/t/" .. os.getenv("PLAY")) end
flycast_callbacks = {
  start = function() say("STARTED " .. tostring(flycast.state.gameId)) end,
  vblank = function()
    frame = frame + 1
    if play then play(frame, say) end
    if frame % 240 == 0 then say(string.format("LOOK %ds dm_calc: %s | new code: %s", frame // 60, hex(0x8C048520, 6), hex(0x8C3B7000, 6))) end
  end }

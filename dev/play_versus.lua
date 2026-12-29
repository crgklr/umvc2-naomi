-- Two people: both press start, both pick, then player 1 walks in and attacks while player 2 stands still. Writes every hit.
-- With ONE=1 only player 1 joins and fights the computer.
local PL, SIZE, VS = 0x8C2D7088, 0x5A4, 0x8C2F8338
local START, A, B, X, Y, L, R, D, COIN = 8, 4, 2, 0x400, 0x200, 0x40, 0x80, 0x20, 0x800
local r8, r16 = flycast.memory.read8, flycast.memory.read16
local P2 = tonumber(os.getenv("P2") or "")
local last, held, old_st = {}, { 0, 0 }, -1
local function hold(p, b) if held[p] ~= b then flycast.input.releaseButtons(p, 0xffff) if b ~= 0 then flycast.input.pressButtons(p, b) end held[p] = b end end
return function(n, say)
  local st = r8(VS) & 0xff
  if st ~= old_st then say(string.format("STATE %d at %ds", st, n // 60)) old_st = st end
  if n % 300 == 0 then
    local t = {} for i = 0, 5 do t[#t + 1] = string.format("%02x:%d", r8(PL + i * SIZE + 1) & 0xff, r16(PL + i * SIZE + 0x420) & 0xffff) end
    say(string.format("AT %ds state %d fighters %s", n // 60, st, table.concat(t, " ")))
  end
  local k = n % 40
  if st == 4 then
    for i = 0, 5 do
      local w = PL + i * SIZE; local v = r16(w + 0x420) & 0xffff
      if last[i] and v < last[i] then
        say(string.format("HIT frame %d fighter %02x (work %d, cpu %d) button %d lost %d, %d left, hit %d of the combo", n, r8(w + 1) & 0xff, i, r8(w + 0x525) & 0xff, n // 60 % 5 + 1, last[i] - v, v, r16(w + 0x270) & 0xffff))
      end
      last[i] = v
    end
    -- one attack button after the other, walking right in between
    local five = { A, B, 1, X, Y }
    hold(1, (n % 60 < 4) and five[n // 60 % 5 + 1] or ((n % 60 > 40) and R or 0)); hold(2, 0)
  elseif n > 1500 then
    -- start until someone is choosing, then the button that picks
    local b = 0
    if n < 1990 then b = (k < 6 and START) or (k >= 20 and k < 26 and COIN) or 0 else b = (k < 5) and X or 0 end
    hold(1, b); hold(2, os.getenv("ONE") and 0 or b)
    -- $P2: who player 2 gets, whatever the cursor is on
    if P2 and n > 1990 and st == 0 and (r8(PL + SIZE + 1) & 0xff) ~= P2 then flycast.memory.write8(PL + SIZE + 1, P2) end
  end
end

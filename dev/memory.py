#!/usr/bin/env python3
"""How much memory a program takes together with the helpers it starts: memory.py PROGRAM ARGUMENTS...

Every 25 ms it adds up what the kernel says about each of them (/proc/PID/smaps_rollup): Pss, their share of everything resident, files that are
mapped included, and Pss_Anon, what is theirs alone. With --exe NAME it starts nothing, and watches the running programs of that name and
their helpers, the compilers too, until it is stopped (Ctrl+C, kill) or for --seconds."""
import argparse, os, re, signal, subprocess, sys, time

def tree(root):
    parents = {}
    for d in os.listdir('/proc'):
        if d.isdigit():
            try: parents[int(d)] = int(open(f'/proc/{d}/stat').read().rsplit(')', 1)[1].split()[1])
            except (OSError, IndexError): pass
    out, todo = [], [root]
    while todo: p = todo.pop(); out.append(p); todo += [c for c, parent in parents.items() if parent == p]
    return out

def named(name):
    for d in os.listdir('/proc'):
        try:
            if d.isdigit() and os.path.basename(os.readlink(f'/proc/{d}/exe')) == name: yield int(d)
        except OSError: pass

def memory(pids):
    total, anon, count = 0, 0, 0
    for p in pids:
        try: text = open(f'/proc/{p}/smaps_rollup').read()
        except OSError: continue
        if not text: continue
        total += int(re.search(r'^Pss:\s+(\d+)', text, re.M)[1]); anon += int(re.search(r'^Pss_Anon:\s+(\d+)', text, re.M)[1]); count += 1
    return total / 1024, anon / 1024, count

def main():
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    p = argparse.ArgumentParser(); p.add_argument('--exe'); p.add_argument('--seconds', type=float, default=1e9); p.add_argument('command', nargs=argparse.REMAINDER)
    a = p.parse_args(); start = time.time(); rows = []; child = None if a.exe else subprocess.Popen(a.command)
    try:
        while time.time() - start < a.seconds and (child is None or child.poll() is None):
            m = memory({p for root in (named(a.exe) if a.exe else [child.pid]) for p in tree(root)})
            if m[2]: rows.append((time.time() - start, *m))
            time.sleep(.025)
    except KeyboardInterrupt: pass
    if not rows: sys.exit('nothing was there to measure')
    for what, i in (('Pss', 1), ('Pss_Anon', 2)):
        top = max(rows, key=lambda r: r[i]); print(f'{what:8} first {rows[0][i]:.0f} MB, most {top[i]:.0f} MB at {top[0]:.1f} s with {top[3]} programs, last {rows[-1][i]:.0f} MB')
    print('Pss/Anon by time:', ' '.join(f'{r[0]:.1f}s:{r[1]:.0f}/{r[2]:.0f}' for r in rows[::max(1, len(rows) // 24)]))
    if child: sys.exit(child.returncode)

if __name__ == '__main__': main()

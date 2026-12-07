"""An INF from GLOBAL.BSA, decrypted (+0683A: byte i ^ (i + key[i & 7]), the key DS:91A4). Usage: inf.py ACD GAMEDIR NAME"""
import os, struct, sys
d = open(sys.argv[1], 'rb').read()
key = d[16208 + 0x3BA00 + 0x91A4:16208 + 0x3BA00 + 0x91A4 + 8]
bsa = open(os.path.join(sys.argv[2], 'GLOBAL.BSA'), 'rb').read()
count = struct.unpack_from('<H', bsa, 0)[0]
at, dirs = 2, len(bsa) - 18 * count
for i in range(count):
    e = dirs + 18 * i
    nm = bsa[e:e + 12].split(b'\0')[0].decode()
    size = struct.unpack_from('<I', bsa, e + 14)[0]
    if nm.lower() == sys.argv[3].lower():
        raw = bytearray(bsa[at:at + size])
        for j in range(len(raw)):
            raw[j] ^= (j + key[j & 7]) & 0xFF
        sys.stdout.write(raw.decode('latin-1'))
        break
    at += size

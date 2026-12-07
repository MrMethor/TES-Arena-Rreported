"""A MIF's levels (the person's copy: the numbered .MIF files are in the game's folder, not GLOBAL.BSA): the
chunks, MAP1 and FLOR decoded (LZHUF, after Rrecreate's runtime codecs.rs), the INF's name, MAP1's kinds (a wall's
byte is its texture's number from 1, counted through the INF's floors' then walls' textures, a `.set #n` n of them),
the flats (a FLOR cell's low byte less 1, or a MAP1 word 8xxxh's low byte: an index of the INF's @FLATS from 0),
TRIG (x, y, text, sound), LOCK (x, y, lock). With LEVEL, its map too. Usage: mif.py FILE [LEVEL]"""
import struct
import sys

N, F, THRESHOLD = 4096, 60, 2
SYMBOLS = 256 - THRESHOLD + F
T = SYMBOLS * 2 - 1
ROOT = T - 1
MAX_FREQ = 0x8000


def position_code():
    code, length = [0] * 256, [0] * 256
    byte, value = 0, 0
    for bits, count in [(3, 1), (4, 3), (5, 8), (6, 12), (7, 24), (8, 16)]:
        for _ in range(count):
            for _ in range(1 << (8 - bits)):
                code[byte] = value
                length[byte] = bits
                byte += 1
            value += 1
    return code, length


class Bits:
    def __init__(self, data):
        self.data, self.at, self.buffer, self.held = data, 0, 0, 0

    def fill(self):
        while self.held <= 8:
            b = self.data[self.at] if self.at < len(self.data) else 0
            self.at += 1
            self.buffer |= b << (8 - self.held)
            self.held += 8

    def bit(self):
        self.fill()
        bit = (self.buffer >> 15) & 1
        self.buffer = (self.buffer << 1) & 0xFFFF
        self.held -= 1
        return bit

    def byte(self):
        self.fill()
        b = (self.buffer >> 8) & 0xFF
        self.buffer = (self.buffer << 8) & 0xFFFF
        self.held -= 8
        return b


class Tree:
    def __init__(self):
        self.freq = [0] * (T + 1)
        self.parent = [0] * (T + SYMBOLS)
        self.son = [0] * T
        for i in range(SYMBOLS):
            self.freq[i] = 1
            self.son[i] = i + T
            self.parent[i + T] = i
        i, j = 0, SYMBOLS
        while j <= ROOT:
            self.freq[j] = self.freq[i] + self.freq[i + 1]
            self.son[j] = i
            self.parent[i] = j
            self.parent[i + 1] = j
            i += 2
            j += 1
        self.freq[T] = 0xFFFF
        self.parent[ROOT] = 0

    def rebuild(self):
        j = 0
        for i in range(T):
            if self.son[i] >= T:
                self.freq[j] = (self.freq[i] + 1) // 2
                self.son[j] = self.son[i]
                j += 1
        i, j = 0, SYMBOLS
        while j < T:
            f = self.freq[i] + self.freq[i + 1]
            self.freq[j] = f
            k = j - 1
            while f < self.freq[k]:
                k -= 1
            k += 1
            self.freq[k + 1:j + 1] = self.freq[k:j]
            self.freq[k] = f
            self.son[k + 1:j + 1] = self.son[k:j]
            self.son[k] = i
            i += 2
            j += 1
        for i in range(T):
            k = self.son[i]
            self.parent[k] = i
            if k < T:
                self.parent[k + 1] = i

    def update(self, symbol):
        if self.freq[ROOT] == MAX_FREQ:
            self.rebuild()
        c = self.parent[symbol + T]
        while True:
            self.freq[c] += 1
            k = self.freq[c]
            l = c + 1
            if k > self.freq[l]:
                while k > self.freq[l + 1]:
                    l += 1
                self.freq[c] = self.freq[l]
                self.freq[l] = k
                i = self.son[c]
                self.parent[i] = l
                if i < T:
                    self.parent[i + 1] = l
                j = self.son[l]
                self.son[l] = i
                self.parent[j] = c
                if j < T:
                    self.parent[j + 1] = c
                self.son[c] = j
                c = l
            c = self.parent[c]
            if c == 0:
                break

    def decode(self, bits):
        c = self.son[ROOT]
        while c < T:
            c = self.son[c + bits.bit()]
        symbol = c - T
        self.update(symbol)
        return symbol


def lzhuf(packed, size):
    bits, tree = Bits(packed), Tree()
    code, length = position_code()
    ring = bytearray(N)
    ring[:N - F] = b' ' * (N - F)
    r = N - F
    out = bytearray()

    def put(c):
        nonlocal r
        if len(out) < size:
            out.append(c)
        ring[r] = c
        r = (r + 1) & (N - 1)

    while len(out) < size and bits.at <= len(packed) + 2:
        c = tree.decode(bits)
        if c < 256:
            put(c)
        else:
            first = bits.byte()
            low = first
            for _ in range(2, length[first]):
                low = (low << 1) | bits.bit()
            place = code[first] << 6 | (low & 0x3F)
            frm = (r - place - 1) & (N - 1)
            for k in range(c - 255 + THRESHOLD):
                put(ring[(frm + k) & (N - 1)])
    return bytes(out)


def chunks(data):
    out, at = [], 0
    while at + 6 <= len(data):
        tag = data[at:at + 4]
        n = struct.unpack_from('<H', data, at + 4)[0]
        out.append((tag, data[at + 6:at + 6 + n]))
        at += 6 + n
    return out


def layer(body, width, depth):
    size = struct.unpack_from('<H', body, 0)[0]
    raw = lzhuf(body[2:], size)
    words = struct.unpack_from('<%dH' % (len(raw) // 2), raw)
    return [list(words[r * width:(r + 1) * width]) for r in range(depth)]


def main():
    data = open(sys.argv[1], 'rb').read()
    want = int(sys.argv[2]) if len(sys.argv) > 2 else None
    cs = chunks(data)
    header = cs[0][1]
    width, depth = struct.unpack_from('<HH', header, 21)
    starts = struct.unpack_from('<8H', header, 2)
    print('header', cs[0][0], 'width', width, 'depth', depth, 'starts x', starts[:4], 'y', starts[4:],
          'level', header[18], 'levels', header[19])
    levels = [b for t, b in cs if t == b'LEVL']
    for n, levl in enumerate(levels):
        if want is not None and n != want:
            continue
        sub = dict()
        for t, b in chunks(levl):
            sub.setdefault(t, b)
        name = sub.get(b'NAME', b'').split(b'\0')[0]
        info = sub.get(b'INFO', b'').split(b'\0')[0]
        print('LEVL', n, name, info, sorted(k.decode() for k in sub))
        if b'MAP1' in sub:
            m = layer(sub[b'MAP1'], width, depth)
            kinds = {}
            for y in range(depth):
                for x in range(width):
                    w = m[y][x]
                    if w:
                        kinds.setdefault(w & 0xFF00 if w & 0x8000 else w >> 8, []).append((x, y))
            for k, cells in sorted(kinds.items()):
                if len(cells) < 12:
                    print('  map1 %04X' % k, cells)
                else:
                    print('  map1 %04X' % k, len(cells), 'cells')
            if want is not None:
                for y in range(depth):
                    print(''.join('#' if m[y][x] and not m[y][x] & 0x8000 else ('*' if m[y][x] else '.')
                                  for x in range(width)))
        if b'FLOR' in sub:
            f = layer(sub[b'FLOR'], width, depth)
            flats = {}
            for y in range(depth):
                for x in range(width):
                    if f[y][x] & 0xFF:
                        flats.setdefault((f[y][x] & 0xFF) - 1, []).append((x, y))
            if b'MAP1' in sub:
                for y in range(depth):
                    for x in range(width):
                        if m[y][x] >> 12 == 8:
                            flats.setdefault(m[y][x] & 0xFF, []).append((x, y))
            for k, cells in sorted(flats.items()):
                print('  flat %02X' % k, cells if len(cells) < 12 else '%d cells' % len(cells))
        if b'TRIG' in sub:
            t = sub[b'TRIG']
            print('  trig', [(t[i], t[i + 1], t[i + 2], t[i + 3]) for i in range(0, len(t), 4)])
        if b'LOCK' in sub:
            t = sub[b'LOCK']
            print('  lock', [(t[i], t[i + 1], t[i + 2]) for i in range(0, len(t), 3)])


main()

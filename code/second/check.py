"""A second check of the note and the votes on the board.

It shares no code with the Rust program: the curve, the way places are
written, and the chain are written again here, with Python's own numbers.
Slow, and for learning. Run it in the folder `code`:

    python3 second/check.py
"""
import hashlib
import os

P = 2**255 - 19                                   # the clock of the curve
ROUND = 2**252 + 27742317777372353535851937790883648493
D = -121665 * pow(121666, -1, P) % P
ROOT = pow(2, (P - 1) // 4, P)                    # its square is -1


def root(u, v):
    """(is u/v a square?, the root of u/v or of ROOT*u/v), never negative."""
    r = u * pow(v, 3, P) * pow(u * pow(v, 7, P), (P - 5) // 8, P) % P
    check = v * r * r % P
    good = check in (u % P, -u % P)
    if check in (-u % P, -u * ROOT % P):
        r = r * ROOT % P
    return good, positive(r)


def positive(x):
    return P - x if x % 2 else x


class Place:
    def __init__(self, x, y):
        self.x, self.y = x % P, y % P

    def __add__(self, other):
        a, b = self.x * other.y, self.y * other.x
        c, d = self.y * other.y, self.x * other.x
        e = D * a * b % P
        return Place((a + b) * pow(1 + e, -1, P), (c + d) * pow(1 - e, -1, P))

    def __mul__(self, steps):
        result, here = Place(0, 1), self
        while steps:
            if steps & 1:
                result = result + here
            here, steps = here + here, steps >> 1
        return result

    def bytes(self):
        """RFC 9496, 4.3.2."""
        x, y = self.x, self.y
        u1, u2 = (1 + y) * (1 - y) % P, x * y % P
        _, inv = root(1, u1 * u2 * u2 % P)
        d1, d2 = inv * u1 % P, inv * u2 % P
        z = d1 * d2 * x * y % P
        if x * y * z % P % 2:
            x, y = y * ROOT % P, x * ROOT % P
            d2 = d1 * root(1, (-1 - D) % P)[1] % P
        if x * z % P % 2:
            y = -y % P
        return positive(d2 * (1 - y) % P).to_bytes(32, "little")


def place(data):
    """RFC 9496, 4.3.1."""
    s = int.from_bytes(data, "little")
    assert s < P and s % 2 == 0, "not a place"
    u1, u2 = (1 - s * s) % P, (1 + s * s) % P
    v = (-D * u1 * u1 - u2 * u2) % P
    good, inv = root(1, v * u2 * u2 % P)
    d1 = inv * u2 % P
    x = positive(2 * s * d1 % P)
    y = u1 * inv * d1 * v % P
    assert good and x * y % P % 2 == 0 and y, "not a place"
    return Place(x, y)


def from_hash(data):
    """RFC 9496, 4.3.4: 64 bytes to a place."""
    def one(b):
        r = ROOT * pow(int.from_bytes(b, "little") % 2**255, 2, P) % P
        u = (r + 1) * (1 - D * D) % P
        c, v = P - 1, (-1 - r * D) * (r + D) % P
        good, s = root(u, v)
        if not good:
            s = P - positive(s * (int.from_bytes(b, "little") % 2**255) % P)
            c = r
        n = (c * (r - 1) * (D - 1) ** 2 - v) % P
        w0, w1 = 2 * s * v % P, -n * root((-D - 1) % P, 1)[1] % P
        w2, w3 = (1 - s * s) % P, (1 + s * s) % P
        return Place(w0 * pow(w1, -1, P), w2 * pow(w3, -1, P))
    return one(data[:32]) + one(data[32:])


def hashed(*parts):
    h = hashlib.sha512()
    for part in parts:
        h.update(len(part).to_bytes(8, "little") + part)
    return h.digest()


def number(data):
    return int.from_bytes(data, "little") % ROUND


START = place(bytes.fromhex(
    "e2f2ae0a6abc4e71a884a961c500515f58e30b6aa582dd8db6a65945e08d2d76"))


def closes(subject, ring, pairs, first, answers):
    """Go round. `pairs` has the starts, each with its own end or None."""
    asked = first
    for key, answer in zip(ring, answers, strict=True):
        ends = [(s * answer + (end or key) * asked).bytes() for s, end in pairs]
        asked = number(hashed(subject, *ends))
    return asked == first


def read(name):
    with open(os.path.join("board", name)) as file:
        return file.read()


def main():
    keys = [bytes.fromhex(line.split()[1]) for line in read("keys.txt").splitlines()]
    ring, every = [place(k) for k in keys], b"".join(keys)
    if os.path.exists("board/note.txt"):
        note = read("note.txt").encode()
        first, *answers = (number(bytes.fromhex(n)) for n in read("note.signature").split())
        subject = hashed(b"mukhota ring", every, note)
        print("note:", "good" if closes(subject, ring, [(START, None)], first, answers) else "not good")
    if os.path.exists("board/votes.txt"):
        poll, seen = read("poll.txt").encode(), set()
        second = from_hash(hashed(b"mukhota poll", poll))
        for line in read("votes.txt").splitlines():
            choice, tag, *rest = line.split()
            tag = bytes.fromhex(tag)
            first, *answers = (number(bytes.fromhex(n)) for n in rest)
            subject = hashed(b"mukhota vote", every, poll, choice.encode(), tag)
            good = closes(subject, ring, [(START, None), (second, place(tag))], first, answers)
            word = "not good" if not good else "same hand" if tag in seen else "counted"
            if good:
                seen.add(tag)
            print("vote:", tag.hex()[:8], choice, word)


if __name__ == "__main__":
    main()

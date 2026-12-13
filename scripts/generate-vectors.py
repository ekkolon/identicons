"""Generate Identicon identity and visual vectors independently with hashlib."""

from hashlib import sha3_512
from struct import pack


def identity(namespace, seed):
    frame = b"identicon\0\1\1\1"
    frame += pack(">Q", len(namespace)) + namespace
    frame += pack(">Q", len(seed)) + seed
    return sha3_512(frame).digest()


if __name__ == "__main__":
    for namespace, seed in (
        (b"", b""),
        (b"", b"alice"),
        (b"example\0app", b"\0\x80\xff"),
        (b"", bytes(range(256)) * 1024),
        (b"a", b"bc"),
        (b"ab", b"c"),
    ):
        print(identity(namespace, seed).hex())

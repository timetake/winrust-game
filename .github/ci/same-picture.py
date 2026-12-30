# 12-30: exit 0 when two PPM screen pictures (P6, as QEMU writes them) differ in under 0.5% of their pixels
import sys


def load(path):
    data = open(path, 'rb').read()
    parts, i = [], 0
    while len(parts) < 4:
        while data[i:i + 1].isspace():
            i += 1
        if data[i:i + 1] == b'#':
            i = data.index(b'\n', i)
            continue
        j = i
        while not data[j:j + 1].isspace():
            j += 1
        parts.append(data[i:j])
        i = j
    return int(parts[1]), int(parts[2]), data[i + 1:]


try:
    w1, h1, a = load(sys.argv[1])
    w2, h2, b = load(sys.argv[2])
except (OSError, ValueError, IndexError):
    sys.exit(1)
if (w1, h1) != (w2, h2) or len(a) != len(b):
    sys.exit(1)
diff = sum(1 for k in range(0, len(a), 3) if a[k:k + 3] != b[k:k + 3])
sys.exit(0 if diff * 200 < w1 * h1 else 1)

"""Measure OKLab spacing and contrast, including full-severity CVD simulations."""

from itertools import combinations
from math import dist, hypot
from pathlib import Path
from runpy import run_path
from statistics import median

# Machado, Oliveira and Fernandes (2009), full severity, applied to linear RGB.
VISION = {
    "normal": None,
    "protanopia": ((0.152286, 1.052583, -0.204868), (0.114503, 0.786281, 0.099216),
                  (-0.003882, -0.048116, 1.051998)),
    "deuteranopia": ((0.367322, 0.860646, -0.227968), (0.280085, 0.672501, 0.047413),
                    (-0.011820, 0.042940, 0.968881)),
    "tritanopia": ((1.255528, -0.076749, -0.178779), (-0.078411, 0.930809, 0.147602),
                  (0.004733, 0.691367, 0.303900)),
}


def dot(row, rgb):
    return sum(a * b for a, b in zip(row, rgb))


def oklab(rgb):
    l, m, s = (
        dot(row, rgb) ** (1 / 3)
        for row in ((0.4122214708, 0.5363325363, 0.0514459929),
                    (0.2119034982, 0.6806995451, 0.1073969566),
                    (0.0883024619, 0.2817188376, 0.6299787005))
    )
    return tuple(dot(row, (l, m, s)) for row in (
        (0.2104542553, 0.7936177850, -0.0040720468),
        (1.9779984951, -2.4285922050, 0.4505937099),
        (0.0259040371, 0.7827717662, -0.8086757660),
    ))


def simulate(matrix, rgb):
    if matrix is None:
        return rgb
    return tuple(min(1, max(0, dot(row, rgb))) for row in matrix)


def main():
    generator = run_path(str(Path(__file__).with_name("generate-palette.py")))
    for name, bg in (("light", 240), ("dark", 24)):
        linear = generator["linear"]
        colors = [tuple(linear(value / 255) for value in color)
                  for color in generator["generate"](bg)]
        lightness, a, b = zip(*(oklab(color) for color in colors))
        chromas = [hypot(*coords) for coords in zip(a, b)]
        print(f"{name}: L={min(lightness):.3f}–{max(lightness):.3f}, "
              f"C={min(chromas):.3f}–{max(chromas):.3f}")
        for vision, matrix in VISION.items():
            background = simulate(matrix, (linear(bg / 255),) * 3)
            simulated = [simulate(matrix, color) for color in colors]
            contrasts = []
            for color in simulated:
                low, high = sorted(map(generator["luminance"], (color, background)))
                contrasts.append((high + 0.05) / (low + 0.05))
            if min(contrasts) < 3:
                raise ValueError(f"{name}/{vision}: simulated contrast fell below 3:1")
            distances = [dist(a, b) for a, b in combinations(map(oklab, simulated), 2)]
            print(f"  {vision}: ΔE OK min={min(distances):.4f}, "
                  f"median={median(distances):.4f}; contrast {min(contrasts):.2f}–{max(contrasts):.2f}")


if __name__ == "__main__":
    main()

"""Pixel icons for the website: python3 site/art/icons.py site/public/assets/icons

Each icon is a 16x16 grid; one character per pixel, '.' is transparent.
"""
import os
import sys

PAL = {
    "k": "#0a0c16", "w": "#eef1ff", "W": "#fff9ec", "b": "#40200f", "o": "#5ce1c3",
    "O": "#2a9d8f", "y": "#b8fff0", "s": "#a3acd3", "c": "#b9c4cc", "C": "#dfe8ed",
    "d": "#6e7c86", "r": "#ef476f", "g": "#8ce99a", "l": "#6aa9ff", "L": "#9fd3f5",
    "a": "#ffd166", "m": "#252c48", "n": "#3a4470", "e": "#c47a32",
}

ICONS = {
    "logo": [
        "................",
        "....s...s.......",
        ".....s...s......",
        "....s...s.......",
        ".....s...s......",
        "..kkkkkkkkkk....",
        "..keeeeeeeeek...",
        "..kwwwwwwwwkkkk.",
        "..kwwwwwwwwk..k.",
        "..kwwwwwwwwk..k.",
        "..kwwwwwwwwkkkk.",
        "...kwwwwwwk.....",
        "....kkkkkk......",
        ".kkkkkkkkkkkkk..",
        "..kccccccccck...",
        "...kkkkkkkkk....",
    ],
    "overview": [
        "................",
        ".kkkkkkkkkkkkkk.",
        ".kCCCCCCCCCCCCk.",
        ".kcckkkkkkkccck.",
        ".kcckWWrWWkccck.",
        ".kcckkkkkkkccck.",
        ".kcaccccccccdck.",
        ".kccdddddddcdck.",
        ".kcckkkkkkkcdck.",
        ".kccccckkcccdck.",
        ".kcccccbbccccck.",
        ".kcccckwwkcccck.",
        ".kcccckwwkcccck.",
        ".kddddkkkkddddk.",
        ".kkkkkkkkkkkkkk.",
        "................",
    ],
    "disclaimer": [
        ".......kk.......",
        "......kaak......",
        "......kaak......",
        ".....kaaaak.....",
        ".....kakkak.....",
        "....kaakkaak....",
        "....kaakkaak....",
        "...kaaakkaaak...",
        "...kaaakkaaak...",
        "..kaaaakkaaaak..",
        "..kaaaaaaaaaak..",
        ".kaaaaakkaaaaak.",
        ".kaaaaakkaaaaak.",
        "kaaaaaaaaaaaaaak",
        "kkkkkkkkkkkkkkkk",
        "................",
    ],
    "architecture": [
        "................",
        "....kkkkkkkk....",
        "....kyyyyyyk....",
        "....kooooook....",
        "....kkkkkkkk....",
        ".......kk.......",
        "..kkkkkkkkkkkk..",
        "..kCCCCCCCCCCk..",
        "..kcccccccccck..",
        "..kkkkkkkkkkkk..",
        "...kk......kk...",
        "kkkkkkk..kkkkkkk",
        "kLLLLLk..kgggggk",
        "klllllk..kgggggk",
        "kkkkkkk..kkkkkkk",
        "................",
    ],
    "hardware": [
        "................",
        "...k.k.k.k.k....",
        "...k.k.k.k.k....",
        ".kkkkkkkkkkkkk..",
        ".kmmmmmmmmmmmk..",
        "kkmnnnnnnnnnmkk.",
        ".kmnmmmmmmmnmk..",
        "kkmnmyyyyymnmkk.",
        ".kmnmyooooymnmk.",
        "kkmnmyyyyymnmkk.",
        ".kmnnnnnnnnnmk..",
        ".kmmmmmmmmmmmk..",
        ".kkkkkkkkkkkkk..",
        "...k.k.k.k.k....",
        "...k.k.k.k.k....",
        "................",
    ],
    "bill-of-materials": [
        "....kkkkkkk.....",
        ".kkkkdddddkkkk..",
        ".kwwkkkkkkkwwk..",
        ".kwwwwwwwwwwwk..",
        ".kwgwwkkkkkwwk..",
        ".kgggwwwwwwwwk..",
        ".kwgwwkkkkkkwk..",
        ".kwwwwwwwwwwwk..",
        ".kwgwwkkkkwwwk..",
        ".kgggwwwwwwwwk..",
        ".kwgwwkkkkkkwk..",
        ".kwwwwwwwwwwwk..",
        ".kwkwwkkkkwwwk..",
        ".kwwwwwwwwwwwk..",
        ".kkkkkkkkkkkkk..",
        "................",
    ],
    "pump-control": [
        "........kkkkk...",
        ".......kaaaak...",
        "......kaaaak....",
        ".....kaaaak.....",
        "....kaaaak......",
        "...kaaaakkkkk...",
        "..kaaaaaaaaak...",
        "..kkkkkaaaak....",
        "......kaaak.....",
        ".....kaaak......",
        "....kaaak.......",
        "...kaak.........",
        "..kaak..........",
        "..kak...........",
        "..kk............",
        "................",
    ],
    "profiles": [
        "k...............",
        "k.......kk......",
        "k......kook.....",
        "k.....ko..ok....",
        "k....ko....ok...",
        "k....ko.....ok..",
        "k...ko.......ok.",
        "k...ko........o.",
        "k..ko...........",
        "k..ko...........",
        "k.ko............",
        "kko.............",
        "ko..............",
        "k...............",
        "kkkkkkkkkkkkkkkk",
        "................",
    ],
    "ble-protocol": [
        "......kk........",
        "......kLk.......",
        "......klLk......",
        "..kk..kl.Lk.....",
        "...kk.kl..Lk....",
        "....kkkl.Lk.....",
        ".....kklLk......",
        "......kLk.......",
        ".....kklLk......",
        "....kkkl.Lk.....",
        "...kk.kl..Lk....",
        "..kk..kl.Lk.....",
        "......klLk......",
        "......kLk.......",
        "......kk........",
        "................",
    ],
    "simulator": [
        "................",
        "................",
        "...kkkkkkkkkk...",
        "..kmmmmmmmmmmk..",
        ".kmmmmmmmmmmmmk.",
        ".kmmkmmmmmmrmmk.",
        "kmmkkkmmmmrmgmmk",
        "kmmmkmmmmmmlmmmk",
        "kmmmmmmkkmmmmmmk",
        "kmmmmmmmmmmmmmmk",
        "kmmmmkkkkkkmmmmk",
        ".kmmk......kmmk.",
        "..kk........kk..",
        "................",
        "................",
        "................",
    ],
    "development": [
        "..........kkk...",
        ".........kcck...",
        "........kcck..k.",
        "........kcckkkck",
        "........kcccccck",
        ".......kcccccck.",
        "......kccckkkk..",
        ".....kccck......",
        "....kccck.......",
        "...kccck........",
        "..kccck.........",
        ".kccck..........",
        "kccck...........",
        "kcck............",
        ".kk.............",
        "................",
    ],
}


def svg(grid):
    rects = []
    for y, row in enumerate(grid):
        x = 0
        while x < 16:
            ch = row[x]
            if ch == ".":
                x += 1
                continue
            run = 1
            while x + run < 16 and row[x + run] == ch:
                run += 1
            rects.append(f'<rect x="{x}" y="{y}" width="{run}" height="1" fill="{PAL[ch]}"/>')
            x += run
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="16" height="16" '
            'shape-rendering="crispEdges">' + "".join(rects) + "</svg>\n")


def main(out):
    os.makedirs(out, exist_ok=True)
    for name, grid in ICONS.items():
        assert len(grid) == 16, (name, len(grid))
        for i, row in enumerate(grid):
            assert len(row) == 16, (name, i, len(row), row)
            for ch in row:
                assert ch == "." or ch in PAL, (name, i, ch)
        with open(os.path.join(out, name + ".svg"), "w") as f:
            f.write(svg(grid))
    print(f"{len(ICONS)} icons -> {out}")


if __name__ == "__main__":
    main(sys.argv[1])

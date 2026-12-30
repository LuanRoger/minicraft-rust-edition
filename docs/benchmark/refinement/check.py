"""Compare seed-42 construction captures. Run from repository root with Pillow."""
import sys
from pathlib import Path

from PIL import Image, ImageChops


def check(folder):
    ground, objects, removed = [
        Image.open(folder / f"{name}.png").convert("RGB")
        for name in ("ground", "objects", "removed")
    ]
    assert ground.size == (1280, 720)
    assert not ImageChops.difference(ground, removed).getbbox()
    different = ImageChops.difference(ground, objects)
    names = [
        "tile/wood_fence", "tile/torch", "entity/gold_lantern",
        "entity/red_bed", "entity/blue_bed", "entity/chest",
        "entity/workbench", "entity/furnace", "entity/anvil", "entity/oven",
        "entity/loom", "entity/dyevat", "tile/wood_door_opened",
    ]
    errors = [0, 0]
    for i, name in enumerate(names):
        image = Image.open(f"resources/assets/textures/{name}.png").convert("RGBA")
        transparent = []
        for x in range(16):
            for y in range(16):
                if i == 12:
                    # Open arch: the original sheet paints the entire passage.
                    inset = min(3, max(0, 7 - y))
                    hole = y >= 3 and 2 + inset <= x < 14 - inset
                else:
                    hole = image.getpixel((x, y))[3] == 0
                if hole:
                    transparent.append((x, y))
        for row, top in enumerate((280, 408)):
            delta = sum(
                different.getpixel((432 + i * 32 + 2 * x + dx, top + 2 * y + dy)) != (0, 0, 0)
                for x, y in transparent for dx in range(2) for dy in range(2)
            )
            errors[row] += delta
        print(name, len(transparent), "transparent texels")
    print(folder, "changed transparent display pixels (ground, floor):", errors)
    return errors


if __name__ == "__main__":
    assert check(Path(sys.argv[1])) == [0, 0]

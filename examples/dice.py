#!/usr/bin/env python3
"""Engrave a font glyph into a cuboid die face and export a watertight STL."""

import argparse
import math
import sys

import jef_scad as js


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--font", required=True)
    parser.add_argument("--char", default="A")
    parser.add_argument("--out", required=True)
    parser.add_argument("--size", type=float, default=20.0)
    parser.add_argument("--depth", type=float, default=1.0)
    parser.add_argument("--margin", type=float, default=0.15)
    parser.add_argument("--poke-through", action="store_true")
    parser.add_argument("--linear-deflection", type=float, default=0.05)
    parser.add_argument(
        "--angular-deflection",
        type=float,
        default=math.pi / 12.0,
        help="max angular deflection in radians",
    )
    args = parser.parse_args(argv)

    path = js.font_glyph(args.font, args.char, target_size=args.size, margin=args.margin)
    area = path.area()
    top = args.size
    if args.poke_through:
        engraving = js.extrude(path, args.depth + 2.0).translate(
            args.size / 2, args.size / 2, top - args.depth
        )
    else:
        engraving = js.extrude(path, args.depth).translate(
            args.size / 2, args.size / 2, top - args.depth
        )

    die = js.difference(js.cuboid(args.size, args.size, args.size), engraving)
    mesh = die.mesh(
        linear_deflection=args.linear_deflection,
        angular_deflection=args.angular_deflection,
    )
    if not mesh.is_watertight() or not mesh.is_manifold():
        print("error: result mesh is not watertight/manifold", file=sys.stderr)
        return 1

    measured = mesh.volume()
    expected = args.size**3 - area * args.depth
    mesh.export_stl(args.out, binary=True)

    print(f"glyph: {args.char!r} from {args.font}")
    print(f"contours: {len(path.contours())}")
    print(f"glyph area: {area:.4f} mm^2")
    print(
        f"die: {args.size:g} x {args.size:g} x {args.size:g} mm, "
        f"engraving depth {args.depth:g} mm"
    )
    print(f"volume: {measured:.4f} mm^3 (expected {expected:.4f})")
    print("watertight: yes")
    print(f"wrote: {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

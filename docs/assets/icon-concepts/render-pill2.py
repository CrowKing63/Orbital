"""Render ToastBar icon concept 3b (pill-as-canvas): full-bleed-ish capsule with glowing dot inside.

Master 1024px; downscale to 512/32/16.
"""
from PIL import Image, ImageDraw, ImageFilter
import os

S = 1024
OUT_DIR = "docs/assets/icon-concepts"
os.makedirs(OUT_DIR, exist_ok=True)

LAV = (196, 181, 253)
LAV_LIGHT = (236, 228, 255)
LAV_DEEP = (167, 139, 250)
WHITE = (255, 255, 255)


def vertical_gradient_rect(w, h, radius, stops):
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    mask = Image.new("L", (w, h), 0)
    md = ImageDraw.Draw(mask)
    md.rounded_rectangle([0, 0, w - 1, h - 1], radius=radius, fill=255)
    grad = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(grad)
    for i in range(h):
        t = i / max(1, h - 1)
        c0, t0 = stops[0]
        c1, t1 = stops[-1]
        for j in range(len(stops) - 1):
            tc, cc = stops[j]
            tn, cn = stops[j + 1]
            if tc <= t <= tn:
                c0, t0 = cc, tc
                c1, t1 = cn, tn
                break
        f = (t - t0) / (t1 - t0) if t1 > t0 else 0
        f = max(0.0, min(1.0, f))
        r = int(c0[0] + (c1[0] - c0[0]) * f)
        g = int(c0[1] + (c1[1] - c0[1]) * f)
        b = int(c0[2] + (c1[2] - c0[2]) * f)
        gd.line([(0, i), (w - 1, i)], fill=(r, g, b, 255), width=1)
    grad.putalpha(mask)
    img.paste(grad, (0, 0), mask)
    return img


def radial_glow_b(cx, cy, radius, color, max_alpha):
    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    for i in range(radius, 0, -1):
        a = int(max_alpha * (1 - i / radius) ** 2)
        gd.ellipse([cx - i, cy - i, cx + i, cy + i], fill=(color[0], color[1], color[2], a))
    return glow


def icon_master():
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))

    # Capsule geometry (full-bleed width, vertically centered)
    cap_w = S
    cap_h = 700
    cap_r = cap_h // 2
    cap_x0 = 0
    cap_y0 = (S - cap_h) // 2

    # outer glow
    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.rounded_rectangle([cap_x0, cap_y0, cap_x0 + cap_w - 1, cap_y0 + cap_h - 1],
                        radius=cap_r, fill=(LAV[0], LAV[1], LAV[2], 55))
    glow = glow.filter(ImageFilter.GaussianBlur(40))
    img = Image.alpha_composite(img, glow)

    # capsule
    capsule = vertical_gradient_rect(
        cap_w, cap_h, cap_r,
        [(0.0, LAV_LIGHT), (0.4, LAV), (1.0, LAV_DEEP)],
    )
    img.paste(capsule, (cap_x0, cap_y0), capsule)

    # subtle inner top highlight
    hl = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    hd = ImageDraw.Draw(hl)
    hd.rounded_rectangle([60, cap_y0 + 48, S - 60, cap_y0 + 110], radius=32, fill=(255, 255, 255, 45))
    hl = hl.filter(ImageFilter.GaussianBlur(22))
    img = Image.alpha_composite(img, hl)

    # two horizontal mini-pills inside capsule, horizontally centered
    mini_w = 236
    mini_h = 112
    mini_r = mini_h // 2
    dot_cy = cap_y0 + cap_h // 2
    gap = 54
    centers = [S // 2 - (mini_w + gap) // 2, S // 2 + (mini_w + gap) // 2]
    draw = ImageDraw.Draw(img, "RGBA")
    for cx in centers:
        dot_glow = radial_glow_b(cx, dot_cy, 90, LAV_LIGHT, 45)
        img = Image.alpha_composite(img, dot_glow)
        x0 = int(cx - mini_w / 2)
        y0 = int(dot_cy - mini_h / 2)
        draw = ImageDraw.Draw(img, "RGBA")
        draw.rounded_rectangle([x0, y0, x0 + mini_w - 1, y0 + mini_h - 1],
                               radius=mini_r, fill=(255, 255, 255, 255))
    img = img.filter(ImageFilter.GaussianBlur(1.2))

    return img


def downscale(img, target):
    return img.resize((target, target), Image.Resampling.LANCZOS)


master = icon_master()
master.save(f"{OUT_DIR}/icon3c-2-1024.png")
icon_512 = downscale(master, 512)
icon_512.save(f"{OUT_DIR}/icon3c-2-512.png")
icon_256 = downscale(master, 256)
icon_256.save(f"{OUT_DIR}/icon3c-2-256.png")
icon_32 = downscale(master, 32)
icon_32.save(f"{OUT_DIR}/icon3c-2-32.png")
icon_16 = downscale(master, 16)
icon_16.save(f"{OUT_DIR}/icon3c-2-16.png")

# Board
BOARD_W = 980
BOARD_H = 560
light_bg = Image.new("RGBA", (BOARD_W // 2, BOARD_H), (244, 244, 248, 255))
dark_bg = Image.new("RGBA", (BOARD_W // 2, BOARD_H), (18, 18, 28, 255))
board = Image.new("RGBA", (BOARD_W, BOARD_H), (0, 0, 0, 0))
board.paste(light_bg, (0, 0))
board.paste(dark_bg, (BOARD_W // 2, 0))

prev = downscale(master, 160)
draw = ImageDraw.Draw(board, "RGBA")
for side in range(2):
    x = side * (BOARD_W // 2) + (BOARD_W // 2 - 160) // 2
    y = 52
    board.paste(prev, (x, y), prev)

for side in range(2):
    x_base = side * (BOARD_W // 2)
    col = (120, 120, 140, 255) if side == 0 else (200, 200, 220, 255)
    x = x_base + 95
    for icon, label in [(icon_32, "32px"), (icon_16, "16px")]:
        board.paste(icon, (x, 330), icon)
        draw.text((x, 372), label, fill=col)
        x += 130

board.save(f"{OUT_DIR}/board3c-2.png")
print("done")

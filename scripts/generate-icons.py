"""Generate all desktop icons from the same text mark (requires Pillow)."""
from pathlib import Path
import sys
from PIL import Image, ImageDraw, ImageFont

font_path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("C:/Windows/Fonts/msyhbd.ttc")
icons = Path(__file__).resolve().parents[1] / "src-tauri" / "icons"
image = Image.new("RGBA", (1024, 1024), (0, 0, 0, 0))
draw = ImageDraw.Draw(image)
draw.rounded_rectangle((24, 24, 1000, 1000), radius=224, fill="#286f58")
font = ImageFont.truetype(str(font_path), 670)
bounds = draw.textbbox((0, 0), "提", font=font)
draw.text(((1024 - bounds[2] - bounds[0]) / 2, (1024 - bounds[3] - bounds[1]) / 2), "提", font=font, fill="white")
image.resize((256, 256), Image.Resampling.LANCZOS).save(icons / "icon.png")
image.save(icons / "icon.ico", sizes=[(s, s) for s in (16, 32, 48, 64, 128, 256)])
image.save(icons / "icon.icns")

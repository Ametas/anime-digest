"""Проверка совместимости SVG-слоёв и локальный лист для просмотра художником."""

import argparse
import base64
import html
from pathlib import Path
import re
import xml.etree.ElementTree as ET

ART = Path(__file__).resolve().parents[2] / "api/src/services/diary/achievements"
TIERS = ("common", "uncommon", "rare", "epic", "legendary", "mythic")
TAGS = set("svg defs radialGradient linearGradient stop path clipPath circle g use ellipse rect polygon polyline line".split())
HEADER = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 160">'


def validate(svg):
    """Проверяем соглашения локальных исходников. Пользовательские загрузки не поддерживаются."""
    root = ET.fromstring(svg)
    ids = set()
    refs = set()
    for node in root.iter():
        tag = node.tag.removeprefix("{http://www.w3.org/2000/svg}")
        if tag not in TAGS or (tag == "svg" and node is not root):
            raise ValueError(f"Недопустимый элемент {tag}")
        for key, value in node.items():
            if key == "id":
                if value in ids:
                    raise ValueError(f"Повторный id {value}")
                ids.add(value)
            if key.startswith("on") or key == "style":
                raise ValueError(f"Недопустимый атрибут {key}")
            if key.endswith("href") or "url(" in value.lower():
                pattern = r"#([\w.-]+)" if key.endswith("href") else r"url\(#([\w.-]+)\)"
                match = re.fullmatch(pattern, value)
                if not match:
                    raise ValueError(f"Ожидалась локальная ссылка в {key}")
                refs.add(match[1])
    if refs - ids:
        raise ValueError(f"Не найдены элементы {sorted(refs - ids)}")


def gallery():
    frames = ART / "frames"
    base = (frames / "base.svg").read_text(encoding="utf-8")
    icons = sorted((ART / "icons").glob("*.svg"))
    if not icons or {f.stem for f in frames.glob("*.svg")} != {*TIERS, "base"}:
        raise ValueError("Проверьте набор рамок и наличие иллюстраций")
    yield """<!doctype html><html lang="ru"><meta charset="utf-8">
<title>Anime Hub · Проверка слоёв</title>
<style>body{background:#0b0910;color:#f4f2f8;font:14px monospace}table{margin:auto}
th{padding:10px;position:sticky;top:0;background:#0b0910}td{padding:6px}
img{display:block;width:clamp(96px,12vw,180px)}tr:hover{background:#211b31}</style>
<h1>Совместимость слоёв</h1><p>Все комбинации для проверки графики. Назначение редкостей задаёт art.rs.</p>
<table><tr><th>Слой</th>"""
    for tier in TIERS:
        yield f"<th>{tier}</th>"
    yield "</tr>"
    for icon in [None, *icons]:
        name = icon.stem if icon else "Без центра"
        inner = icon.read_text(encoding="utf-8") if icon else ""
        yield f"<tr><td>{html.escape(name)}</td>"
        for tier in TIERS:
            rim = (frames / f"{tier}.svg").read_text(encoding="utf-8")
            svg = HEADER + base + inner + rim + "</svg>"
            try:
                validate(svg)
            except (ValueError, ET.ParseError) as error:
                raise ValueError(f"{name} / {tier} — {error}") from error
            data = base64.b64encode(svg.encode()).decode()
            yield f'<td><img alt="" src="data:image/svg+xml;base64,{data}"></td>'
        yield "</tr>"
    yield "</table></html>"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--html", type=Path, help="Сохранить локальную таблицу сочетаний в новый файл")
    args = parser.parse_args()
    try:
        page = "\n".join(gallery())
        if args.html:
            with args.html.open("x", encoding="utf-8") as output:
                output.write(page)
    except (OSError, ValueError) as exc:
        parser.error(str(exc))
    print(f"Проверено сочетаний рамок и иллюстраций — {page.count('<img ')}")

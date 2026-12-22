package digestcover

import (
	"bytes"
	"golang.org/x/image/draw"
	"golang.org/x/image/font"
	"golang.org/x/image/font/opentype"
	_ "golang.org/x/image/webp"
	"image"
	"image/color"
	_ "image/png"
	"strings"
)

const PosterLimit = 5 << 20

type label struct {
	text string
	size float64
	x, y int
	ink  color.Color
}

// Некорректный или слишком большой постер не мешает выпуску с маскотом.
func Binge(author, title string, data []byte) ([]byte, error) {
	var poster image.Image
	if len(data) > 0 && len(data) <= PosterLimit {
		cfg, _, err := image.DecodeConfig(bytes.NewReader(data))
		if err == nil && cfg.Width > 0 && cfg.Height > 0 && cfg.Width <= 4096 && cfg.Height <= 4096 && cfg.Width*cfg.Height <= 8_000_000 {
			img, _, err := image.Decode(bytes.NewReader(data))
			if err == nil {
				poster = img
			}
		}
	}
	return render(author, "", title, poster)
}

func bingeLabels(dst *image.RGBA, face *opentype.Font, a color.Color, title string, poster image.Image) ([]label, error) {
	lines := []label{{"Теперь можно", 72, 76, 210, color.White}, {"смотреть залпом", 72, 76, 289, a}}
	x := 76
	if poster != nil {
		src := poster.Bounds()
		w, h := src.Dx(), src.Dy()
		if w*3 > h*2 {
			w = h * 2 / 3
		} else {
			h = w * 3 / 2
		}
		if w > 0 && h > 0 {
			left, top := (src.Dx()-w)/2, (src.Dy()-h)/2
			draw.CatmullRom.Scale(dst, image.Rect(x, 334, x+156, 568), poster, image.Rect(left, top, left+w, top+h).Add(src.Min), draw.Over, nil)
			x += 184
		}
	}
	f, err := opentype.NewFace(face, &opentype.FaceOptions{Size: 36, DPI: 72})
	if err != nil {
		return nil, err
	}
	defer f.Close()
	rows := wrap(f, strings.Join(strings.Fields(title), " "), 686-x)
	y := 461 - 22*(len(rows)-1)
	for _, line := range rows {
		lines = append(lines, label{line, 36, x, y, color.White})
		y += 44
	}
	return lines, nil
}

// Переносим по словам, длинные слова по рунам. Резервируем место для многоточия.
func wrap(f font.Face, text string, width int) []string {
	var rows []string
	for text != "" && len(rows) < 5 {
		last := len(rows) == 4
		if font.MeasureString(f, text).Ceil() <= width {
			return append(rows, text)
		}
		n, space := 0, 0
		for i, r := range text {
			end := i + len(string(r))
			s := text[:end]
			if last {
				s += "…"
			}
			if font.MeasureString(f, s).Ceil() > width {
				break
			}
			if r == ' ' {
				space = i
			}
			n = end
		}
		if space > 0 {
			n = space
		}
		if n == 0 {
			break
		}
		line := text[:n]
		if last {
			line += "…"
		}
		rows = append(rows, line)
		text = strings.TrimSpace(text[n:])
	}
	return rows
}

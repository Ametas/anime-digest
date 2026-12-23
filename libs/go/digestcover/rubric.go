package digestcover

import (
	"bytes"
	"encoding/binary"
	"golang.org/x/image/draw"
	"golang.org/x/image/font"
	"golang.org/x/image/font/opentype"
	_ "golang.org/x/image/webp"
	"image"
	_ "image/png"
	"io"
	"math"
	"strings"
)

const (
	// PosterLimit — предел размера одной картинки.
	PosterLimit = 5 << 20
	// PosterCount — больше постеров в ряд не помещается.
	PosterCount = 5

	posterTop    = 334
	posterGap    = 16
	posterRadius = 12
)

// ReadPosters разбирает кадры «длина (4 байта, big-endian) и картинка». Обрыв или слишком длинный кадр завершает чтение.
func ReadPosters(r io.Reader) [][]byte {
	var posters [][]byte
	for len(posters) < PosterCount {
		var n uint32
		if binary.Read(r, binary.BigEndian, &n) != nil || n == 0 || n > PosterLimit {
			break
		}
		data := make([]byte, n)
		if _, err := io.ReadFull(r, data); err != nil {
			break
		}
		posters = append(posters, data)
	}
	return posters
}

// Некорректная или слишком большая картинка пропускается: выпуск выходит с остальными или только с маскотом.
func decodePoster(data []byte) image.Image {
	if len(data) == 0 || len(data) > PosterLimit {
		return nil
	}
	cfg, _, err := image.DecodeConfig(bytes.NewReader(data))
	if err != nil || cfg.Width <= 0 || cfg.Height <= 0 || cfg.Width > 4096 || cfg.Height > 4096 || cfg.Width*cfg.Height > 8_000_000 {
		return nil
	}
	img, _, err := image.Decode(bytes.NewReader(data))
	if err != nil {
		return nil
	}
	return img
}

func decodePosters(data [][]byte) []image.Image {
	var posters []image.Image
	for _, d := range data {
		if img := decodePoster(d); img != nil && len(posters) < PosterCount {
			posters = append(posters, img)
		}
	}
	return posters
}

// Размер заголовка, при котором обе строки помещаются до маскота.
func fit(face *opentype.Font, lines []string) (float64, error) {
	size := float64(titleMax)
	for ; size > titleMin; size -= 4 {
		f, err := opentype.NewFace(face, &opentype.FaceOptions{Size: size, DPI: 72})
		if err != nil {
			return 0, err
		}
		widest := 0
		for _, line := range lines {
			widest = max(widest, font.MeasureString(f, line).Ceil())
		}
		f.Close()
		if widest <= textWidth {
			break
		}
	}
	return size, nil
}

// Постер 2:3 с обрезкой по центру и скруглёнными углами.
func drawPoster(dst *image.RGBA, poster image.Image, x, width int) {
	src := poster.Bounds()
	w, h := src.Dx(), src.Dy()
	if w*3 > h*2 {
		w = h * 2 / 3
	} else {
		h = w * 3 / 2
	}
	if w <= 0 || h <= 0 {
		return
	}
	dx, dy := (src.Dx()-w)/2, (src.Dy()-h)/2
	card := image.NewRGBA(image.Rect(0, 0, width, width*3/2))
	draw.CatmullRom.Scale(card, card.Rect, poster, image.Rect(dx, dy, dx+w, dy+h).Add(src.Min), draw.Src, nil)
	draw.DrawMask(dst, card.Rect.Add(image.Pt(x, posterTop)), card, image.Point{}, rounded(card.Rect.Dx(), card.Rect.Dy()), image.Point{}, draw.Over)
}

// rounded — маска прямоугольника со сглаженными углами радиуса posterRadius.
func rounded(w, h int) *image.Alpha {
	mask := image.NewAlpha(image.Rect(0, 0, w, h))
	for y := range h {
		for x := range w {
			px, py := float64(x)+0.5, float64(y)+0.5
			dx := max(posterRadius-px, px-float64(w-posterRadius), 0)
			dy := max(posterRadius-py, py-float64(h-posterRadius), 0)
			mask.Pix[y*mask.Stride+x] = uint8(255 * clamp01(posterRadius+0.5-math.Hypot(dx, dy)))
		}
	}
	return mask
}

// Переносим по словам, длинные слова по рунам. Резервируем место для многоточия.
func wrap(f font.Face, text string, width, limit int) []string {
	var rows []string
	for text != "" && len(rows) < limit {
		last := len(rows) == limit-1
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

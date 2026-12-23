package digestcover

import (
	"bytes"
	"encoding/binary"
	"golang.org/x/image/draw"
	"golang.org/x/image/font"
	"golang.org/x/image/font/opentype"
	_ "golang.org/x/image/webp"
	"image"
	"image/color"
	_ "image/png"
	"io"
	"strings"
)

const (
	// PosterLimit — предел размера одной картинки.
	PosterLimit = 5 << 20
	// PosterCount — больше постеров в ряд не помещается.
	PosterCount = 5

	left, right = 76, 686 // поля текста: справа стоит маскот
	posterTop   = 334
)

type label struct {
	text string
	size float64
	x, y int
	ink  color.Color
}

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

// Rubric рисует обложку рубрики: заголовок в две строки, постеры и подпись. Один постер стоит слева от подписи, несколько — в ряд над ней.
func Rubric(author string, headline [2]string, caption string, data [][]byte) ([]byte, error) {
	var posters []image.Image
	for _, d := range data {
		if img := decodePoster(d); img != nil && len(posters) < PosterCount {
			posters = append(posters, img)
		}
	}
	return render(author, 218, func(dst *image.RGBA, face *opentype.Font, accent color.Color) ([]label, error) {
		size, err := fit(face, headline[:], 72)
		if err != nil {
			return nil, err
		}
		lines := []label{{headline[0], size, left, 210, color.White}, {headline[1], size, left, 289, accent}}
		x, center, maxRows := left, 461, 5
		switch n := len(posters); {
		case n == 1:
			drawPoster(dst, posters[0], x, 156)
			x += 156 + 28
		case n > 1:
			const gap = 12
			w := min(132, (right-left-gap*(n-1))/n)
			for i, p := range posters {
				drawPoster(dst, p, left+i*(w+gap), w)
			}
			center, maxRows = posterTop+w*3/2+48, 1
		}
		f, err := opentype.NewFace(face, &opentype.FaceOptions{Size: 36, DPI: 72})
		if err != nil {
			return nil, err
		}
		defer f.Close()
		rows := wrap(f, strings.Join(strings.Fields(caption), " "), right-x, maxRows)
		y := center - 22*(len(rows)-1)
		for _, line := range rows {
			lines = append(lines, label{line, 36, x, y, color.White})
			y += 44
		}
		return lines, nil
	})
}

// Размер заголовка, при котором обе строки помещаются до маскота.
func fit(face *opentype.Font, lines []string, size float64) (float64, error) {
	for ; size > 40; size -= 4 {
		f, err := opentype.NewFace(face, &opentype.FaceOptions{Size: size, DPI: 72})
		if err != nil {
			return 0, err
		}
		widest := 0
		for _, line := range lines {
			widest = max(widest, font.MeasureString(f, line).Ceil())
		}
		f.Close()
		if widest <= right-left+10 {
			break
		}
	}
	return size, nil
}

// Постер 2:3 с обрезкой по центру.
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
	draw.CatmullRom.Scale(dst, image.Rect(x, posterTop, x+width, posterTop+width*3/2), poster, image.Rect(dx, dy, dx+w, dy+h).Add(src.Min), draw.Over, nil)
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

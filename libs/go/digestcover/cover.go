package digestcover

import (
	"bytes"
	"fmt"
	"image"
	"image/color"
	"image/draw"
	"image/jpeg"
	"math"

	"github.com/ametas/anime-digest/libs/go/mascots"

	"golang.org/x/image/font"
	"golang.org/x/image/font/gofont/gobold"
	"golang.org/x/image/font/opentype"
	"golang.org/x/image/math/fixed"
)

var portraits = map[string]struct {
	file   string
	accent color.RGBA
}{
	"Ая":  {"aya", color.RGBA{182, 137, 255, 255}},
	"Рэй": {"rei", color.RGBA{255, 113, 139, 255}},
	"Кай": {"kai", color.RGBA{79, 213, 243, 255}},
	"Юки": {"yuki", color.RGBA{144, 176, 255, 255}},
}

// Маска задаёт только альфу (общая библиотека контуров `libs/go/mascots`, её же берёт сайт). Цвет линий и фона зависит от автора.
func Render(author, date string) ([]byte, error) {
	return render(author, 90, func(_ *image.RGBA, _ *opentype.Font, accent color.Color) ([]label, error) {
		return []label{{"Утренний", 108, 76, 306, color.White}, {"дайджест", 108, 76, 414, accent}, {date, 38, 76, 507, color.White}}, nil
	})
}

// render рисует общую основу: фон, логотип, контур маскота (линии гаснут левее fadeStart) и имя. Остальное добавляет content.
func render(author string, fadeStart int, content func(*image.RGBA, *opentype.Font, color.Color) ([]label, error)) ([]byte, error) {
	p, ok := portraits[author]
	if !ok {
		return nil, fmt.Errorf("unknown digest author %q", author)
	}
	mask, err := mascots.Mask(p.file)
	if err != nil {
		return nil, err
	}
	canvas := image.NewRGBA(image.Rect(0, 0, 1280, 720))
	a := p.accent
	for y := 0; y < 720; y++ {
		for x := 0; x < 1280; x++ {
			f := 0.39 * math.Max(0, 1-math.Hypot(float64(x-978), float64(y-330))/815)
			canvas.SetRGBA(x, y, color.RGBA{14 + uint8(f*float64(a.R)), 13 + uint8(f*float64(a.G)), 24 + uint8(f*float64(a.B)), 255})
		}
	}
	// Плавно гасим линии рядом с заголовком.
	fade := image.NewAlpha(image.Rect(0, 0, 814, 720))
	for y := 0; y < 720; y++ {
		for x := 0; x < 814; x++ {
			_, _, _, alpha := mask.At(x, y).RGBA()
			fade.SetAlpha(x, y, color.Alpha{uint8(float64(alpha>>8) * min(1, max(0, float64(x-fadeStart)/220)))})
		}
	}
	for y := -16; y <= 16; y++ {
		for x := -16; x <= 16; x++ {
			if math.Sqrt(math.Abs(float64(x)))+math.Sqrt(math.Abs(float64(y))) <= 4 {
				canvas.SetRGBA(91+x, 81+y, a)
			}
		}
	}
	draw.DrawMask(canvas, image.Rect(466, 0, 1280, 720), image.NewUniform(color.RGBA{242, 237, 255, 255}), image.Point{}, fade, image.Point{}, draw.Over)
	face, err := opentype.Parse(gobold.TTF)
	if err != nil {
		return nil, err
	}
	lines := []label{{"     Anime Digest", 32, 76, 93, a}, {author, 30, 76, 646, a}}
	extra, err := content(canvas, face, a)
	if err != nil {
		return nil, err
	}
	lines = append(lines, extra...)
	for _, line := range lines {
		f, err := opentype.NewFace(face, &opentype.FaceOptions{Size: line.size, DPI: 72})
		if err != nil {
			return nil, err
		}
		d := font.Drawer{Dst: canvas, Src: image.NewUniform(line.ink), Face: f, Dot: fixed.P(line.x, line.y)}
		d.DrawString(line.text)
		f.Close()
	}
	var out bytes.Buffer
	err = jpeg.Encode(&out, canvas, &jpeg.Options{Quality: 93})
	return out.Bytes(), err
}

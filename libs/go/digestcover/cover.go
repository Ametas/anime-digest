// Package digestcover рисует обложки публикаций канала по утверждённому макету (docs/editorial-covers.md): слева заголовок в две строки,
// постеры и подпись, справа контур маскота на свету его цвета.
package digestcover

import (
	"bytes"
	_ "embed"
	"fmt"
	"image"
	"image/color"
	"image/jpeg"
	"strings"

	"golang.org/x/image/font"
	"golang.org/x/image/font/opentype"
	"golang.org/x/image/math/fixed"
)

// Manrope (OFL, лицензия рядом), начертания 600 и 800: только латиница, кириллица и типографские знаки.
var (
	//go:embed fonts/Manrope-600.ttf
	manrope600 []byte
	//go:embed fonts/Manrope-800.ttf
	manrope800 []byte
)

const (
	left      = 76
	textWidth = 576 // правее начинается маскот

	titleTop           = 206
	titleMax, titleMin = 92, 40
	captionSize        = 36
	captionStep        = 44
	captionGap         = 62 // от заголовка до первой строки подписи, не меньше
)

// Cover — содержимое обложки.
type Cover struct {
	Author string
	// Pose — код позы автора; пустой или незнакомый — исходная поза.
	Pose     string
	Headline [2]string
	Caption  string
	Posters  [][]byte
}

// Digest — обложка утреннего дайджеста с датой вместо подписи.
func Digest(author, date, pose string) Cover {
	return Cover{Author: author, Pose: pose, Headline: [2]string{"Утренний", "дайджест"}, Caption: date}
}

// Render рисует обложку 1280 × 720 в JPEG. Порядок: фон, декор, маскот, постеры и текст.
func Render(c Cover) ([]byte, error) {
	p, ok := portraits[c.Author]
	if !ok {
		return nil, fmt.Errorf("unknown digest author %q", c.Author)
	}
	bold, err := opentype.Parse(manrope800)
	if err != nil {
		return nil, err
	}
	medium, err := opentype.Parse(manrope600)
	if err != nil {
		return nil, err
	}
	canvas := backdrop(p.accent)
	if err := drawPose(canvas, p, c.Pose); err != nil {
		return nil, err
	}
	star(canvas, 91, 75, 18, p.accent)
	for y := 648; y < 651; y++ {
		for x := left; x < left+58; x++ {
			canvas.SetRGBA(x, y, p.accent)
		}
	}
	size, err := fit(bold, c.Headline[:])
	if err != nil {
		return nil, err
	}
	white := color.RGBA{255, 255, 255, 255}
	second := titleTop + int(1.07*size)
	for _, l := range []struct {
		text string
		size float64
		x, y int
		ink  color.RGBA
	}{
		{"Anime Digest", 32, 123, 86, white},
		{c.Headline[0], size, left, titleTop, white},
		{c.Headline[1], size, left, second, p.accent},
		{c.Author, 32, 152, 660, p.accent},
	} {
		if err := write(canvas, bold, l.text, l.size, l.x, l.y, l.ink); err != nil {
			return nil, err
		}
	}
	if err := drawCaption(canvas, medium, c, second+captionGap, white); err != nil {
		return nil, err
	}
	var out bytes.Buffer
	err = jpeg.Encode(&out, canvas, &jpeg.Options{Quality: 93})
	return out.Bytes(), err
}

// drawCaption рисует постеры и подпись (первая строка не выше top): один постер стоит слева от неё, несколько — в ряд над ней, без постеров подпись занимает их место.
func drawCaption(canvas *image.RGBA, face *opentype.Font, c Cover, top int, ink color.RGBA) error {
	posters := decodePosters(c.Posters)
	n := len(posters)
	x, center, limit := left, 421, 5
	switch {
	case n == 1:
		drawPoster(canvas, posters[0], image.Pt(x, posterTop), 156)
		x, center = x+156+28, 438
	case n > 1:
		w := min(135, (textWidth-posterGap*(n-1))/n)
		for i, p := range posters {
			drawPoster(canvas, p, image.Pt(left+i*(w+posterGap), posterTop), w)
		}
		center, limit = posterTop+w*3/2+50, 1
	}
	f, err := opentype.NewFace(face, &opentype.FaceOptions{Size: captionSize, DPI: 72})
	if err != nil {
		return err
	}
	defer f.Close()
	rows := wrap(f, strings.Join(strings.Fields(c.Caption), " "), left+textWidth-x, limit)
	first := max(top, center-captionStep/2*(len(rows)-1))
	for i, row := range rows {
		if err := write(canvas, face, row, captionSize, x, first+captionStep*i, ink); err != nil {
			return err
		}
	}
	return nil
}

func write(dst *image.RGBA, face *opentype.Font, text string, size float64, x, y int, ink color.Color) error {
	f, err := opentype.NewFace(face, &opentype.FaceOptions{Size: size, DPI: 72})
	if err != nil {
		return err
	}
	defer f.Close()
	d := font.Drawer{Dst: dst, Src: image.NewUniform(ink), Face: f, Dot: fixed.P(x, y)}
	d.DrawString(text)
	return nil
}

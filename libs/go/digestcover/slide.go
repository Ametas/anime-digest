package digestcover

import (
	"bytes"
	"errors"
	"image"
	"image/color"
	"image/jpeg"

	"golang.org/x/image/draw"
	"golang.org/x/image/font"
	"golang.org/x/image/font/opentype"
)

// Slide — слайд карусели: один тайтл на весь холст. Размер тот же, что у обложки: высота у слайдов общая, и чужой размер Telegram обрезал бы.
type Slide struct {
	// Author — чей цвет у оценки.
	Author string
	Title  string
	// Label (год или событие с датой) и Score — уже готовые подписи; пустая не рисуется.
	Label, Score string
	// Picture — кадр 16:9 или, если Poster, вертикальный постер.
	Picture []byte
	Poster  bool
}

const (
	slideMargin           = 64
	slideTitleMax         = 72
	slideTitleMin         = 44
	slideMetaSize         = 36
	slidePosterW          = 384
	slidePosterX          = 96
	slideShadeTop         = 250 // выше кадр остаётся нетронутым
	slideMaxShade float64 = 0.9
)

var errPicture = errors.New("slide picture cannot be read")

// RenderSlide рисует слайд 1280 × 720 в JPEG.
func RenderSlide(s Slide) ([]byte, error) {
	p, ok := portraits[s.Author]
	if !ok {
		return nil, errors.New("unknown slide author")
	}
	pic := decodePoster(s.Picture)
	if pic == nil {
		return nil, errPicture
	}
	bold, err := opentype.Parse(manrope800)
	if err != nil {
		return nil, err
	}
	medium, err := opentype.Parse(manrope600)
	if err != nil {
		return nil, err
	}
	var canvas *image.RGBA
	x, room := slideMargin, width-2*slideMargin
	if s.Poster {
		canvas = backdrop(p.accent)
		drawPoster(canvas, pic, image.Pt(slidePosterX, (height-slidePosterW*3/2)/2), slidePosterW)
		x = slidePosterX + slidePosterW + 64
		room = width - x - slideMargin
	} else {
		canvas = image.NewRGBA(image.Rect(0, 0, width, height))
		draw.CatmullRom.Scale(canvas, canvas.Rect, pic, centered(pic.Bounds(), width, height), draw.Src, nil)
		shade(canvas)
	}
	size, rows, err := slideTitle(bold, s.Title, room)
	if err != nil {
		return nil, err
	}
	step := int(1.12 * size)
	// последняя строка — подпись и оценка, название стоит над ней; у постера всё это по центру
	meta := height - slideMargin
	if s.Poster {
		meta = height/2 + (step*len(rows)+slideMetaSize)/2
	}
	white := color.RGBA{255, 255, 255, 255}
	for i, row := range rows {
		if err := write(canvas, bold, row, size, x, meta-64-step*(len(rows)-1-i), white); err != nil {
			return nil, err
		}
	}
	if err := slideMeta(canvas, medium, s, image.Pt(x, meta), room, p.accent, white); err != nil {
		return nil, err
	}
	var out bytes.Buffer
	err = jpeg.Encode(&out, canvas, &jpeg.Options{Quality: 90})
	return out.Bytes(), err
}

// centered — середина картинки с пропорциями w:h.
func centered(b image.Rectangle, w, h int) image.Rectangle {
	cw, ch := b.Dx(), b.Dy()
	if cw*h > ch*w {
		cw = ch * w / h
	} else {
		ch = cw * h / w
	}
	return image.Rect(0, 0, cw, ch).Add(b.Min).Add(image.Pt((b.Dx()-cw)/2, (b.Dy()-ch)/2))
}

// shade затемняет низ кадра: белый текст читается и на снегу.
func shade(dst *image.RGBA) {
	black := color.RGBA{6, 6, 12, 255}
	for y := slideShadeTop; y < height; y++ {
		t := float64(y-slideShadeTop) / float64(height-slideShadeTop)
		alpha := slideMaxShade * t * (2 - t)
		for x := range width {
			blend(dst, x, y, black, alpha)
		}
	}
}

// slideTitle подбирает размер, при котором название помещается в две строки; самое длинное остаётся мелким и с многоточием.
func slideTitle(face *opentype.Font, title string, room int) (float64, []string, error) {
	for size := float64(slideTitleMax); ; size -= 4 {
		f, err := opentype.NewFace(face, &opentype.FaceOptions{Size: size, DPI: 72})
		if err != nil {
			return 0, nil, err
		}
		whole := wrap(f, title, room, 3)
		rows := wrap(f, title, room, 2)
		f.Close()
		if len(whole) <= 2 || size <= slideTitleMin {
			return size, rows, nil
		}
	}
}

// labelSize — размер подписи: длинная («Премьера в воскресенье, 28 сентября») рядом с постером уменьшается, чтобы не выйти за край.
func labelSize(face *opentype.Font, label string, room int) (size float64, wide int, err error) {
	f, err := opentype.NewFace(face, &opentype.FaceOptions{Size: slideMetaSize, DPI: 72})
	if err != nil {
		return 0, 0, err
	}
	defer f.Close()
	wide = font.MeasureString(f, label).Ceil()
	if wide <= room {
		return slideMetaSize, wide, nil
	}
	return slideMetaSize * float64(room) / float64(wide), room, nil
}

// slideMeta — строка «подпись, звезда, оценка». Звезду рисуем: в урезанном шрифте её нет.
func slideMeta(dst *image.RGBA, face *opentype.Font, s Slide, at image.Point, room int, accent, ink color.RGBA) error {
	x, y := at.X, at.Y
	if s.Label != "" {
		size, wide, err := labelSize(face, s.Label, room)
		if err != nil {
			return err
		}
		if err := write(dst, face, s.Label, size, x, y, ink); err != nil {
			return err
		}
		x += wide + 32
	}
	if s.Score == "" {
		return nil
	}
	star(dst, float64(x+14), float64(y-13), 16, accent)
	return write(dst, face, s.Score, slideMetaSize, x+40, y, accent)
}

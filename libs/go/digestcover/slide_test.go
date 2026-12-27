package digestcover

import (
	"bytes"
	"image"
	"image/color"
	"image/jpeg"
	"strings"
	"testing"

	"golang.org/x/image/font/opentype"
)

func picture(t *testing.T, w, h int) []byte {
	t.Helper()
	img := image.NewRGBA(image.Rect(0, 0, w, h))
	for i := range img.Pix {
		img.Pix[i] = 255
	}
	var out bytes.Buffer
	if err := jpeg.Encode(&out, img, nil); err != nil {
		t.Fatal(err)
	}
	return out.Bytes()
}

func TestSlideKeepsTheFrameAndDarkensOnlyTheBottom(t *testing.T) {
	data, err := RenderSlide(Slide{Author: "Ая", Title: "Врата Штейна", Label: "2011", Score: "9.1", Picture: picture(t, 1920, 1080)})
	if err != nil {
		t.Fatal(err)
	}
	img, err := jpeg.Decode(bytes.NewReader(data))
	if err != nil || img.Bounds().Dx() != width || img.Bounds().Dy() != height {
		t.Fatal(err, img)
	}
	gray := func(y int) uint8 { return color.GrayModel.Convert(img.At(1270, y)).(color.Gray).Y }
	if gray(100) < 250 || gray(715) > 60 {
		t.Fatalf("верх %d, низ %d", gray(100), gray(715))
	}
}

func TestSlideWithAPosterAndBadPictures(t *testing.T) {
	if _, err := RenderSlide(Slide{Author: "Кай", Title: "Т", Poster: true, Picture: picture(t, 400, 600)}); err != nil {
		t.Fatal(err)
	}
	for name, s := range map[string]Slide{"битая картинка": {Author: "Кай", Picture: []byte("x")}, "без картинки": {Author: "Кай"}, "чужой автор": {Author: "?", Picture: picture(t, 16, 9)}} {
		if _, err := RenderSlide(s); err == nil {
			t.Error(name)
		}
	}
}

func TestSlideTitleFitsTwoLines(t *testing.T) {
	face := parsed(t, manrope800)
	size, rows, err := slideTitle(face, "Кланнад", 1152)
	if err != nil || size != slideTitleMax || len(rows) != 1 {
		t.Fatal(size, rows, err)
	}
	size, rows, err = slideTitle(face, strings.Repeat("Очень длинное название ", 12), 640)
	if err != nil || size != slideTitleMin || len(rows) != 2 || !strings.HasSuffix(rows[1], "…") {
		t.Fatal(size, rows, err)
	}
}

func TestLongLabelShrinksToTheRoom(t *testing.T) {
	face := parsed(t, manrope600)
	if size, wide, err := labelSize(face, "2011", 672); err != nil || size != slideMetaSize || wide > 200 {
		t.Fatal(size, wide, err)
	}
	size, wide, err := labelSize(face, "Премьера в воскресенье, 28 сентября", 400)
	if err != nil || size >= slideMetaSize || wide != 400 {
		t.Fatal(size, wide, err)
	}
}

func parsed(t *testing.T, data []byte) *opentype.Font {
	t.Helper()
	face, err := opentype.Parse(data)
	if err != nil {
		t.Fatal(err)
	}
	return face
}

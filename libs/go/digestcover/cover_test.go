package digestcover

import (
	"bytes"
	"image"
	"image/jpeg"
	"os"
	"strings"
	"testing"
)

func TestCovers(t *testing.T) {
	for name, p := range portraits {
		b, err := Render(name, "21.12.2026")
		if err != nil {
			t.Fatal(err)
		}
		c, err := jpeg.DecodeConfig(bytes.NewReader(b))
		if err != nil || c.Width != 1280 || c.Height != 720 {
			t.Fatal(c, err)
		}
		if dir := os.Getenv("DIGEST_SAMPLES"); dir != "" {
			if err = os.WriteFile(dir+"/"+p.file+".jpg", b, 0600); err != nil {
				t.Fatal(err)
			}
		}
	}
}

func TestBinge(t *testing.T) {
	title := strings.Repeat("Тайтл без пробелов ", 20)
	fallback, err := Binge("Ая", title, nil)
	if err != nil {
		t.Fatal(err)
	}
	for _, data := range [][]byte{[]byte("broken"), make([]byte, PosterLimit+1)} {
		got, err := Binge("Ая", title, data)
		if err != nil || !bytes.Equal(got, fallback) {
			t.Fatal("должен использоваться вариант без постера", err)
		}
	}
	var buf bytes.Buffer
	if err := jpeg.Encode(&buf, image.NewRGBA(image.Rect(0, 0, 320, 120)), nil); err != nil {
		t.Fatal(err)
	}
	for author := range portraits {
		got, err := Binge(author, title, buf.Bytes())
		if err != nil || bytes.Equal(got, fallback) {
			t.Fatal(author, err)
		}
		cfg, err := jpeg.DecodeConfig(bytes.NewReader(got))
		if err != nil || cfg.Width != 1280 || cfg.Height != 720 {
			t.Fatal(author, cfg, err)
		}
	}
	if _, err := Binge("?", title, nil); err == nil {
		t.Error("нужен известный автор")
	}
}

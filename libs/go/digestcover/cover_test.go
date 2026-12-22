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

func TestRubric(t *testing.T) {
	headline := [2]string{"Теперь можно", "смотреть залпом"}
	caption := strings.Repeat("Тайтл без пробелов ", 20)
	fallback, err := Rubric("Ая", headline, caption, nil)
	if err != nil {
		t.Fatal(err)
	}
	broken, err := Rubric("Ая", headline, caption, [][]byte{[]byte("broken"), make([]byte, PosterLimit+1)})
	if err != nil || !bytes.Equal(broken, fallback) {
		t.Fatal("должен использоваться вариант без постера", err)
	}
	var buf bytes.Buffer
	if err := jpeg.Encode(&buf, image.NewRGBA(image.Rect(0, 0, 320, 120)), nil); err != nil {
		t.Fatal(err)
	}
	previous := fallback
	for n := 1; n <= PosterCount+1; n++ {
		posters := [][]byte{[]byte("broken")}
		for range n {
			posters = append(posters, buf.Bytes())
		}
		got, err := Rubric("Ая", headline, caption, posters)
		if err != nil {
			t.Fatal(n, err)
		}
		if same := bytes.Equal(got, previous); same != (n > PosterCount) {
			t.Errorf("%d постеров: совпадение с предыдущей обложкой %v", n, same)
		}
		cfg, err := jpeg.DecodeConfig(bytes.NewReader(got))
		if err != nil || cfg.Width != 1280 || cfg.Height != 720 {
			t.Fatal(n, cfg, err)
		}
		previous = got
	}
	if _, err := Rubric("?", headline, caption, nil); err == nil {
		t.Error("нужен известный автор")
	}
}

func TestReadPosters(t *testing.T) {
	frame := func(data string) string {
		return string([]byte{0, 0, 0, byte(len(data))}) + data
	}
	got := ReadPosters(strings.NewReader(frame("one") + frame("two") + "\x00\x00\x00\x09обр"))
	if len(got) != 2 || string(got[0]) != "one" || string(got[1]) != "two" {
		t.Errorf("прочитано %q", got)
	}
	if n := len(ReadPosters(strings.NewReader(strings.Repeat(frame("x"), 9)))); n != PosterCount {
		t.Errorf("постеров %d", n)
	}
	if n := len(ReadPosters(strings.NewReader("\xff\xff\xff\xffx"))); n != 0 {
		t.Error("слишком длинный кадр")
	}
}

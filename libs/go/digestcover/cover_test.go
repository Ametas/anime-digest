package digestcover

import (
	"bytes"
	"image"
	"image/jpeg"
	"os"
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/mascots"
)

func render(t *testing.T, c Cover) []byte {
	t.Helper()
	data, err := Render(c)
	if err != nil {
		t.Fatal(c.Author, c.Pose, err)
	}
	cfg, err := jpeg.DecodeConfig(bytes.NewReader(data))
	if err != nil || cfg.Width != width || cfg.Height != height {
		t.Fatal(c.Author, c.Pose, cfg, err)
	}
	return data
}

// У каждой позы есть спрайт и размещение, и обложка с ней отличается от остальных. DIGEST_SAMPLES=каталог сохраняет картинки.
func TestEveryPose(t *testing.T) {
	for name, p := range portraits {
		t.Run(p.id, func(t *testing.T) {
			t.Parallel()
			everyPose(t, name, p)
		})
	}
	if _, err := Render(Digest("?", "21.12.2026", "")); err == nil {
		t.Error("нужен известный автор")
	}
}

func everyPose(t *testing.T, name string, p portrait) {
	files := mascots.Poses(p.id)
	if len(files) != len(p.poses)-1 {
		t.Errorf("спрайты %v, размещений %d", files, len(p.poses)-1)
	}
	seen := map[string]string{}
	for _, pose := range append([]string{""}, files...) {
		if _, ok := p.poses[pose]; !ok {
			t.Errorf("нет размещения для %q", pose)
		}
		data := render(t, Digest(name, "21.12.2026", pose))
		if other, ok := seen[string(data)]; ok {
			t.Errorf("%q и %q неотличимы", pose, other)
		}
		seen[string(data)] = pose
		if dir := os.Getenv("DIGEST_SAMPLES"); dir != "" {
			if err := os.WriteFile(dir+"/"+p.id+"_"+pose+".jpg", data, 0600); err != nil {
				t.Fatal(err)
			}
		}
	}
	if _, ok := seen[string(render(t, Digest(name, "21.12.2026", "unknown")))]; !ok {
		t.Error("незнакомая поза должна заменяться исходной")
	}
}

func TestRubric(t *testing.T) {
	t.Parallel()
	cover := func(posters [][]byte) []byte {
		return render(t, Cover{Author: "Ая", Headline: [2]string{"Теперь можно", "смотреть залпом"}, Caption: strings.Repeat("Тайтл без пробелов ", 20), Posters: posters})
	}
	fallback := cover(nil)
	if broken := cover([][]byte{[]byte("broken"), make([]byte, PosterLimit+1)}); !bytes.Equal(broken, fallback) {
		t.Fatal("должен использоваться вариант без постера")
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
		got := cover(posters)
		if same := bytes.Equal(got, previous); same != (n > PosterCount) {
			t.Errorf("%d постеров: совпадение с предыдущей обложкой %v", n, same)
		}
		previous = got
	}
}

// Длинная подпись не наезжает на самый крупный заголовок: между ними остаётся полоса без белого текста.
func TestLongCaptionStaysBelowTheHeadline(t *testing.T) {
	t.Parallel()
	img, err := jpeg.Decode(bytes.NewReader(render(t, Cover{Author: "Юки", Headline: [2]string{"Мысли", "вслух"}, Caption: strings.Repeat("слово ", 60)})))
	if err != nil {
		t.Fatal(err)
	}
	for y := 318; y < 334; y++ {
		for x := left; x < left+400; x++ {
			if r, _, _, _ := img.At(x, y).RGBA(); r>>8 > 215 {
				t.Fatalf("белый текст в точке %d,%d", x, y)
			}
		}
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

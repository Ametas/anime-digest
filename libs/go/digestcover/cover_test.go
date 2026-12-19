package digestcover

import (
	"bytes"
	"image/jpeg"
	"os"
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

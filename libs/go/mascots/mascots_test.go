package mascots

import "testing"

// Каждый контур читается и одного размера: сайт и обложки дайджеста полагаются на общие координаты.
func TestEveryMaskDecodesAtCommonSize(t *testing.T) {
	ids := IDs()
	if len(ids) == 0 {
		t.Fatal("no mascots embedded")
	}
	for _, id := range ids {
		img, err := Mask(id)
		if err != nil {
			t.Fatalf("%s: %v", id, err)
		}
		if b := img.Bounds(); b.Dx() != Width || b.Dy() != Height {
			t.Fatalf("%s: size %v", id, b)
		}
		lines := 0
		for y := 0; y < Height; y += 8 {
			for x := 0; x < Width; x += 8 {
				if _, _, _, a := img.At(x, y).RGBA(); a > 0x8000 {
					lines++
				}
			}
		}
		// контур — тонкие линии: заметная доля точек, но не сплошная заливка
		if total := (Width / 8) * (Height / 8); lines < total/200 || lines > total/2 {
			t.Fatalf("%s: %d of %d samples are opaque", id, lines, total)
		}
	}
	if _, err := Mask("nobody"); err == nil {
		t.Fatal("unknown mascot must fail")
	}
}

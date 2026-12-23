package mascots

import (
	"encoding/json"
	"os"
	"testing"
)

// Каждый контур читается и одного размера: сайт и обложки дайджеста полагаются на общие координаты.
func TestEveryMaskDecodesAtCommonSize(t *testing.T) {
	ids := IDs()
	if len(ids) == 0 {
		t.Fatal("no mascots embedded")
	}
	poses := map[string][2]string{}
	for _, id := range ids {
		poses[id] = [2]string{id, ""}
		for _, pose := range Poses(id) {
			poses[id+"_"+pose] = [2]string{id, pose}
		}
	}
	if len(poses) != len(ids)+12 {
		t.Errorf("поз %d при %d маскотах", len(poses)-len(ids), len(ids))
	}
	for id, pose := range poses {
		img, err := Pose(pose[0], pose[1])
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

// Разметка глаз (eyes.json, её читает сайт) ссылается только на существующие контуры и лежит в их координатах.
func TestEyeMarkupMatchesContours(t *testing.T) {
	data, err := os.ReadFile("eyes.json")
	if err != nil {
		t.Fatal(err)
	}
	var marks map[string]struct {
		Color string       `json:"color"`
		Pupil string       `json:"pupil"`
		Eyes  [][5]float64 `json:"eyes"`
		// Глаза в других позах: в профиль один, закрыты — пустой список.
		Poses map[string][][5]float64 `json:"poses"`
	}
	if err := json.Unmarshal(data, &marks); err != nil {
		t.Fatal(err)
	}
	known := map[string]bool{}
	for _, id := range IDs() {
		known[id] = true
		if _, ok := marks[id]; !ok {
			t.Errorf("eyes.json: missing mascot %q", id)
		}
	}
	for id, m := range marks {
		if !known[id] {
			t.Fatalf("eyes.json: unknown mascot %q", id)
		}
		if len(m.Color) != 7 || m.Color[0] != '#' || (m.Pupil != "slit" && m.Pupil != "round") || len(m.Eyes) != 2 {
			t.Fatalf("eyes.json: bad entry %q: %+v", id, m)
		}
		eyes := m.Eyes
		if len(m.Poses) != len(Poses(id)) {
			t.Errorf("eyes.json: %q has markup for %d poses of %d", id, len(m.Poses), len(Poses(id)))
		}
		for _, pose := range Poses(id) {
			marked, ok := m.Poses[pose]
			if !ok || len(marked) > 2 {
				t.Errorf("eyes.json: bad pose %q of %q: %v", pose, id, marked)
			}
			eyes = append(eyes, marked...)
		}
		for _, e := range eyes {
			if e[0] <= 0 || e[0] >= Width || e[1] <= 0 || e[1] >= Height || e[3] <= 0 || e[4] <= 0 {
				t.Fatalf("eyes.json: %q eye out of bounds: %v", id, e)
			}
		}
	}
}

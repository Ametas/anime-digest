package digestcover

import (
	"image"
	"image/color"
	"math"

	"golang.org/x/image/draw"

	"github.com/ametas/anime-digest/libs/go/mascots"
)

// placement — где стоит полный спрайт 1024 × 1536 на холсте: левый верхний угол и масштаб. Прозрачные поля спрайта учтены, поэтому
// отрицательный отступ — не ошибка (docs/editorial-covers.md).
type placement struct {
	x, y  int
	scale float64
}

type portrait struct {
	id     string
	accent color.RGBA
	// Линии гаснут к тексту: от fadeX на протяжении fade пикселей.
	fadeX, fade float64
	// Исходная поза — под пустым именем.
	poses map[string]placement
}

var portraits = map[string]portrait{
	"Ая": {"aya", color.RGBA{182, 137, 255, 255}, 565, 160, map[string]placement{
		"":         {469, 40, 0.81},
		"shoulder": {470, 40, 0.93},
		"toast":    {465, 39, 0.915},
		"chair":    {568, 55, 0.77},
	}},
	"Рэй": {"rei", color.RGBA{255, 113, 139, 255}, 565, 160, map[string]placement{
		"":         {448, 40, 1.05},
		"glasses":  {385, 25, 1.04},
		"espresso": {470, 27, 0.92},
		"notebook": {444, 23, 0.92},
	}},
	"Юки": {"yuki", color.RGBA{144, 176, 255, 255}, 625, 95, map[string]placement{
		"":          {429, 12, 0.86},
		"book":      {557, -36, 0.79},
		"hourglass": {681, -42, 0.86},
		"lily":      {410, 14, 0.97},
	}},
	"Кай": {"kai", color.RGBA{79, 213, 243, 255}, 565, 160, map[string]placement{
		"":             {532, 36, 0.87},
		"point":        {569, 25, 0.99},
		"clapperboard": {507, 27, 0.88},
		"popcorn":      {588, 28, 0.94},
	}},
}

// haze — непрозрачность, ниже которой точка спрайта считается пустой: у новых поз между линиями лежит почти невидимая дымка.
const haze = 10

// drawPose рисует контур персонажа. Из спрайта берём только альфу, цвет линий общий для всех.
func drawPose(dst *image.RGBA, p portrait, pose string) error {
	place, ok := p.poses[pose]
	if !ok {
		// неизвестная поза не повод оставить выпуск без обложки
		pose, place = "", p.poses[""]
	}
	sprite, err := mascots.Pose(p.id, pose)
	if err != nil {
		return err
	}
	b := sprite.Bounds()
	src := image.NewAlpha(image.Rect(0, 0, b.Dx(), b.Dy()))
	for y := range b.Dy() {
		for x := range b.Dx() {
			_, _, _, a := sprite.At(b.Min.X+x, b.Min.Y+y).RGBA()
			src.Pix[y*src.Stride+x] = uint8(max(0, int(a>>8)-haze) * 255 / (255 - haze))
		}
	}
	mask := image.NewAlpha(dst.Rect)
	size := func(n int) int { return int(math.Round(float64(n) * place.scale)) }
	at := image.Rect(place.x, place.y, place.x+size(b.Dx()), place.y+size(b.Dy()))
	draw.CatmullRom.Scale(mask, at, src, src.Rect, draw.Src, nil)
	line := color.RGBA{255, 249, 255, 255}
	for y := range height {
		bottom := clamp01(float64(770-y) / 220)
		for x := range width {
			if a := mask.Pix[y*mask.Stride+x]; a > 0 {
				blend(dst, x, y, line, float64(a)/255*bottom*clamp01((float64(x)-p.fadeX)/p.fade))
			}
		}
	}
	return nil
}

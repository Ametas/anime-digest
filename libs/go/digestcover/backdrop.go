package digestcover

import (
	"image"
	"image/color"
	"math"
)

const (
	width, height = 1280, 720

	// Центр орбит за персонажем и их радиусы.
	orbitX, orbitY = 957, 310
	orbitInner     = 269
	orbitOuter     = 307
)

// Звёзды вокруг персонажа: центр и радиус.
var stars = [][3]float64{{729, 117, 12}, {1184, 103, 17}, {1207, 81, 7}, {704, 483, 8}, {1214, 566, 9}, {705, 596, 5}}

func clamp01(v float64) float64 { return min(1, max(0, v)) }

// light — доля цвета автора в точке: мягкий свет за персонажем и слабый отсвет снизу. Числа сняты с утверждённого макета
// (docs/editorial-covers.md): медиана по его шестнадцати кадрам, погрешность меньше одного процента.
func light(x, y float64) float64 {
	dx, dy := (x-1025)/445, (y-193)/407
	f := 0.367*math.Exp(-dx*dx-dy*dy) + 0.056*clamp01((y-140)/415)
	// внутренний круг слегка высветлен, край сглажен
	return f + 0.044*clamp01(orbitInner+0.5-math.Hypot(x-orbitX, y-orbitY))
}

// blend накладывает цвет с заданной непрозрачностью 0…1.
func blend(dst *image.RGBA, x, y int, c color.RGBA, alpha float64) {
	if alpha <= 0 || !(image.Point{X: x, Y: y}).In(dst.Rect) {
		return
	}
	alpha = min(1, alpha)
	i := dst.PixOffset(x, y)
	for n, v := range [3]uint8{c.R, c.G, c.B} {
		old := float64(dst.Pix[i+n])
		dst.Pix[i+n] = uint8(math.Round(old + (float64(v)-old)*alpha))
	}
}

// backdrop — фон обложки: свет в цвете автора, орбиты, сетка точек и звёзды.
func backdrop(accent color.RGBA) *image.RGBA {
	canvas := image.NewRGBA(image.Rect(0, 0, width, height))
	for y := range height {
		for x := range width {
			f := light(float64(x), float64(y))
			mix := func(base, c uint8) uint8 { return uint8(math.Round(float64(base) + f*float64(c))) }
			canvas.SetRGBA(x, y, color.RGBA{mix(12, accent.R), mix(12, accent.G), mix(24, accent.B), 255})
			d := math.Hypot(float64(x)-orbitX, float64(y)-orbitY)
			for _, r := range [2]float64{orbitInner, orbitOuter} {
				blend(canvas, x, y, accent, 0.32*clamp01(1.25-math.Abs(d-r)))
			}
		}
	}
	for x := 518; x < width; x += 26 {
		alpha := 0.13 * clamp01(float64(x-518)/220)
		for y := 10; y < height; y += 26 {
			for i := range 4 {
				blend(canvas, x+i%2, y+i/2, accent, alpha)
			}
		}
	}
	for _, s := range stars {
		star(canvas, s[0], s[1], s[2], accent)
	}
	return canvas
}

// star — четырёхлучевая звезда. Край сглажен: каждый пиксель проверяем в шестнадцати точках.
func star(dst *image.RGBA, cx, cy, r float64, c color.RGBA) {
	for y := int(cy - r); y <= int(cy+r)+1; y++ {
		for x := int(cx - r); x <= int(cx+r)+1; x++ {
			inside := 0
			for i := range 16 {
				dx := math.Abs(float64(x) + (float64(i%4)+0.5)/4 - 0.5 - cx)
				dy := math.Abs(float64(y) + (float64(i/4)+0.5)/4 - 0.5 - cy)
				if math.Sqrt(dx)+math.Sqrt(dy) <= math.Sqrt(r) {
					inside++
				}
			}
			blend(dst, x, y, c, float64(inside)/16)
		}
	}
}
